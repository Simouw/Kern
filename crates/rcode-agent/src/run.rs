use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use futures::StreamExt;
use rcode_core::{AgentRegistry, EventBus, PermissionEngine};
use rcode_provider::{LanguageModel, ProviderError};
use rcode_schema::llm::{
    FinishReason, LlmContent, LlmEvent, LlmMessage, LlmRequest, ProviderError as LlmError,
};
use rcode_schema::{
    EventPayload, Message, MessageId, Part, PartData, PartId, Session, SessionId, Tokens,
    ToolStatus,
};
use rcode_storage::Store;
use rcode_tools::{SubagentRunner, ToolContext, ToolRegistry};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::history::build_history;
use crate::prompt::system_prompt;

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("storage: {0}")]
    Storage(#[from] rcode_storage::Error),
    #[error("provider: {0}")]
    Provider(#[from] ProviderError),
    #[error("session not found: {0}")]
    SessionNotFound(String),
    #[error("session is read-only; adopt it in R-Code before running it")]
    ReadOnly,
    #[error("no model configured: {0}")]
    NoModel(String),
    #[error("unknown agent: {0}")]
    UnknownAgent(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("cancelled")]
    Cancelled,
}

/// Resolves a model reference into an authenticated provider adapter.
pub trait ModelFactory: Send + Sync {
    fn build(
        &self,
        model: &rcode_schema::session::ModelRef,
    ) -> Result<Arc<dyn LanguageModel>, ProviderError>;
}

#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    pub id: String,
    pub session_id: SessionId,
    pub permission: String,
    pub pattern: String,
    pub title: String,
    pub metadata: Value,
}

#[async_trait]
pub trait Approver: Send + Sync {
    async fn ask(&self, request: &ApprovalRequest) -> bool;
}

/// Safe default: anything that requires approval is refused.
pub struct DenyAll;

#[async_trait]
impl Approver for DenyAll {
    async fn ask(&self, _request: &ApprovalRequest) -> bool {
        false
    }
}

/// For explicit non-interactive runs (`rcode run --yes`) and tests.
pub struct AllowAll;

#[async_trait]
impl Approver for AllowAll {
    async fn ask(&self, _request: &ApprovalRequest) -> bool {
        true
    }
}

#[derive(Clone)]
pub struct RunOptions {
    pub session_id: SessionId,
    pub agent: Option<String>,
    pub model: Option<rcode_schema::session::ModelRef>,
    pub cancel: CancellationToken,
    pub approver: Arc<dyn Approver>,
    pub max_steps: Option<u32>,
    pub instructions: Option<String>,
    /// Overrides the session directory (used by Studio to run in an isolated copy).
    pub workspace: Option<std::path::PathBuf>,
    /// Allow tools whose policy is `Ask` without a prompt. `Deny` still wins.
    pub never_ask: bool,
    /// Runner used by the `task` tool for child sessions.
    pub subagent: Option<Arc<dyn SubagentRunner>>,
    /// Zero for the primary agent; incremented for each child.
    pub depth: u32,
}

impl RunOptions {
    pub fn new(session_id: SessionId) -> Self {
        Self {
            session_id,
            agent: None,
            model: None,
            cancel: CancellationToken::new(),
            approver: Arc::new(DenyAll),
            max_steps: None,
            instructions: None,
            workspace: None,
            never_ask: false,
            subagent: None,
            depth: 0,
        }
    }

    pub fn with_approver(mut self, approver: Arc<dyn Approver>) -> Self {
        self.approver = approver;
        self
    }

    pub fn with_model(mut self, model: rcode_schema::session::ModelRef) -> Self {
        self.model = Some(model);
        self
    }

    pub fn with_agent(mut self, agent: impl Into<String>) -> Self {
        self.agent = Some(agent.into());
        self
    }
}

#[derive(Clone, Debug, Default)]
pub struct RunOutcome {
    pub steps: u32,
    pub tokens: Tokens,
    pub cost: f64,
    pub interrupted: bool,
    pub final_text: String,
}

pub struct AgentEngine {
    pub store: Arc<Store>,
    pub bus: EventBus,
    pub factory: Arc<dyn ModelFactory>,
    pub tools: ToolRegistry,
    pub agents: AgentRegistry,
    pub config: rcode_schema::Config,
}

impl AgentEngine {
    pub fn new(
        store: Arc<Store>,
        factory: Arc<dyn ModelFactory>,
        tools: ToolRegistry,
        agents: AgentRegistry,
        config: rcode_schema::Config,
    ) -> Self {
        let bus = EventBus::new(store.clone());
        Self {
            store,
            bus,
            factory,
            tools,
            agents,
            config,
        }
    }

    /// Runs the agent until it stops, is cancelled, or reaches its step limit.
    /// Events are persisted before they are broadcast.
    pub async fn run(&self, options: RunOptions) -> Result<RunOutcome, AgentError> {
        let mut session = self
            .store
            .get_session(&options.session_id)?
            .ok_or_else(|| AgentError::SessionNotFound(options.session_id.to_string()))?;
        if session.read_only {
            return Err(AgentError::ReadOnly);
        }
        let workspace = options
            .workspace
            .clone()
            .unwrap_or_else(|| PathBuf::from(&session.directory))
            .canonicalize()
            .map_err(|_| {
                AgentError::Io(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("workspace {} does not exist", session.directory),
                ))
            })?;

        let agent_name = options
            .agent
            .clone()
            .or_else(|| session.agent.clone())
            .or_else(|| self.config.default_agent.clone())
            .unwrap_or_else(|| "build".into());
        let agent = self
            .agents
            .get(&agent_name)
            .cloned()
            .ok_or_else(|| AgentError::UnknownAgent(agent_name.clone()))?;

        let model_ref = options
            .model
            .clone()
            .or_else(|| session.model.clone())
            .or_else(|| {
                self.config
                    .model
                    .as_deref()
                    .and_then(rcode_schema::Config::parse_model_ref)
            })
            .ok_or_else(|| {
                AgentError::NoModel(
                    "set a model in the session, `rcode.json`, or pass provider/model".into(),
                )
            })?;
        let model = self.factory.build(&model_ref)?;
        let info = model.info().clone();

        let mut rules = self.config.permissions.clone();
        rules.merge(&self.config.policies);
        let permissions = PermissionEngine::new(rules, workspace.clone());
        let mut tools = if agent_name == "plan" {
            ToolRegistry::read_only()
        } else {
            self.tools.clone()
        };
        if let Some(allow) = &agent.tools {
            tools.retain_allowlist(allow);
        }

        let messages = self.store.list_messages(&session.id)?;
        let parts = self.store.list_session_parts(&session.id)?;
        let mut history = build_history(&messages, &parts);
        if history.is_empty()
            || history.last().map(|m| m.role) != Some(rcode_schema::llm::LlmRole::User)
        {
            return Err(AgentError::NoModel(
                "the session has no pending user message".into(),
            ));
        }

        let system = system_prompt(
            &workspace.to_string_lossy(),
            Some(&agent_name),
            options.instructions.as_deref().or(agent.prompt.as_deref()),
        );
        let max_steps = options.max_steps.unwrap_or(agent.steps.max(1));
        let mut outcome = RunOutcome::default();

        self.bus.publish(
            session.id.as_str(),
            EventPayload::SessionStatus {
                session_id: session.id.clone(),
                status: "busy".into(),
            },
        )?;

        'steps: for step in 0..max_steps {
            if options.cancel.is_cancelled() {
                outcome.interrupted = true;
                break;
            }
            let now = rcode_schema::now_ms();
            let assistant = Message {
                id: MessageId::new(),
                session_id: session.id.clone(),
                role: rcode_schema::Role::Assistant,
                seq: self.store.next_seq(&session.id)?,
                time_created: now,
                time_updated: now,
                model: Some(format!("{}/{}", model_ref.provider_id, model_ref.model_id)),
                agent: Some(agent_name.clone()),
            };
            self.store.add_message(&assistant)?;
            self.bus.publish(
                session.id.as_str(),
                EventPayload::MessageCreated {
                    message: assistant.clone(),
                },
            )?;

            let mut next_ordinal = 0u32;
            let step_start = self.new_part(&assistant, next_ordinal, PartData::StepStart);
            next_ordinal += 1;
            self.save_part(&step_start, true)?;

            let request = LlmRequest {
                provider_id: model_ref.provider_id.clone(),
                model_id: model_ref.model_id.clone(),
                variant: model_ref.variant.clone(),
                system: Some(system.clone()),
                messages: history.clone(),
                tools: tools.definitions(),
                temperature: None,
                max_tokens: Some(info.limit.output.clamp(1024, 32_000)),
                reasoning: info.reasoning,
                session_id: Some(session.id.to_string()),
                project_id: Some(session.project_id.to_string()),
            };

            // Retry only failures that happen before a stream is established, so a
            // retry can never duplicate already-persisted text or tool parts.
            let mut attempt = 0u32;
            let mut stream = loop {
                match model.stream(request.clone(), options.cancel.clone()).await {
                    Ok(stream) => break stream,
                    Err(error) if error.is_retryable() && attempt < 2 => {
                        attempt += 1;
                        let delay = std::time::Duration::from_millis(300 * u64::from(attempt));
                        tracing::warn!(
                            attempt,
                            %error,
                            "retrying provider request after transient failure"
                        );
                        tokio::select! {
                            _ = tokio::time::sleep(delay) => {}
                            _ = options.cancel.cancelled() => {
                                outcome.interrupted = true;
                                break 'steps;
                            }
                        }
                    }
                    Err(error) => {
                        self.fail_part(&assistant, next_ordinal, &error)?;
                        self.finish_run(&session, &outcome)?;
                        return Err(error.into());
                    }
                }
            };
            let mut text_ordinal: Option<u32> = None;
            let mut reasoning_ordinal: Option<u32> = None;
            let mut calls: Vec<(String, String, Value)> = Vec::new();
            let mut step_tokens = Tokens::default();
            let mut finish = FinishReason::Stop;
            let mut interrupted = false;

            loop {
                let next = tokio::select! {
                    _ = options.cancel.cancelled() => {
                        interrupted = true;
                        None
                    }
                    item = stream.next() => item,
                };
                let Some(item) = next else { break };
                match item {
                    Err(error) => {
                        self.fail_part(&assistant, next_ordinal, &error)?;
                        self.finish_run(&session, &outcome)?;
                        return Err(error.into());
                    }
                    Ok(LlmEvent::TextDelta { text }) => {
                        let ordinal = match text_ordinal {
                            Some(ordinal) => ordinal,
                            None => {
                                let ordinal = next_ordinal;
                                next_ordinal += 1;
                                let part = self.new_part(
                                    &assistant,
                                    ordinal,
                                    PartData::Text {
                                        text: String::new(),
                                    },
                                );
                                self.save_part(&part, true)?;
                                text_ordinal = Some(ordinal);
                                ordinal
                            }
                        };
                        if let Some(part) = self.append_text(&assistant, ordinal, "text", &text)? {
                            self.save_part(&part, false)?;
                        }
                        outcome.final_text.push_str(&text);
                    }
                    Ok(LlmEvent::ReasoningDelta { text }) => {
                        let ordinal = match reasoning_ordinal {
                            Some(ordinal) => ordinal,
                            None => {
                                let ordinal = next_ordinal;
                                next_ordinal += 1;
                                let part = self.new_part(
                                    &assistant,
                                    ordinal,
                                    PartData::Reasoning {
                                        text: String::new(),
                                    },
                                );
                                self.save_part(&part, true)?;
                                reasoning_ordinal = Some(ordinal);
                                ordinal
                            }
                        };
                        if let Some(part) =
                            self.append_text(&assistant, ordinal, "reasoning", &text)?
                        {
                            self.save_part(&part, false)?;
                        }
                    }
                    Ok(LlmEvent::ToolCall {
                        id,
                        name,
                        arguments,
                    }) => {
                        let ordinal = next_ordinal;
                        next_ordinal += 1;
                        let now = rcode_schema::now_ms();
                        let part = Part {
                            id: PartId(format!(
                                "prt_{}_{}",
                                assistant.id.as_str().trim_start_matches("msg_"),
                                ordinal
                            )),
                            message_id: assistant.id.clone(),
                            session_id: session.id.clone(),
                            ordinal,
                            data: PartData::Tool {
                                call_id: id.clone(),
                                tool: name.clone(),
                                status: ToolStatus::Pending,
                                input: arguments.clone(),
                                output: None,
                                title: None,
                                error: None,
                                time_start: None,
                                time_end: None,
                            },
                            time_created: now,
                            time_updated: now,
                        };
                        self.save_part(&part, true)?;
                        calls.push((id, name, arguments));
                    }
                    Ok(LlmEvent::Usage { tokens }) => {
                        step_tokens.add(&tokens);
                    }
                    Ok(LlmEvent::Finish { reason }) => {
                        finish = reason;
                    }
                }
            }

            let cost = rcode_schema::model::cost_for(&info, &step_tokens);
            let finish_part = Part {
                id: PartId(format!(
                    "prt_{}_{}",
                    assistant.id.as_str().trim_start_matches("msg_"),
                    next_ordinal
                )),
                message_id: assistant.id.clone(),
                session_id: session.id.clone(),
                ordinal: next_ordinal,
                data: PartData::StepFinish {
                    reason: format!("{finish:?}").to_lowercase(),
                    cost,
                    tokens: step_tokens,
                },
                time_created: rcode_schema::now_ms(),
                time_updated: rcode_schema::now_ms(),
            };
            self.save_part(&finish_part, true)?;

            outcome.tokens.add(&step_tokens);
            outcome.cost += cost;
            outcome.steps = step + 1;

            if interrupted {
                outcome.interrupted = true;
                break;
            }

            let mut results: Vec<LlmContent> = Vec::new();
            for (call_id, name, arguments) in &calls {
                let part = self.find_tool_part(&assistant, call_id)?;
                let Some(tool) = tools.get(name).cloned() else {
                    let message = format!("unknown tool `{name}`");
                    self.set_tool_outcome(&part, ToolStatus::Error, None, Some(message.clone()))?;
                    results.push(LlmContent::ToolResult {
                        call_id: call_id.clone(),
                        name: name.clone(),
                        content: message,
                        is_error: true,
                    });
                    continue;
                };
                let resource = resource_for(arguments);
                let decision = permissions.evaluate(name, &resource);
                let allowed = match decision {
                    rcode_core::Decision::Allow => true,
                    rcode_core::Decision::Deny => {
                        let message = format!(
                            "permission denied for {name} ({resource}); the path may escape the workspace or be sensitive"
                        );
                        self.set_tool_outcome(
                            &part,
                            ToolStatus::Error,
                            None,
                            Some(message.clone()),
                        )?;
                        results.push(LlmContent::ToolResult {
                            call_id: call_id.clone(),
                            name: name.clone(),
                            content: message,
                            is_error: true,
                        });
                        continue;
                    }
                    rcode_core::Decision::Ask if options.never_ask => true,
                    rcode_core::Decision::Ask => {
                        let request = ApprovalRequest {
                            id: ulid::Ulid::new().to_string(),
                            session_id: session.id.clone(),
                            permission: name.clone(),
                            pattern: resource.clone(),
                            title: format!("{name} · {resource}"),
                            metadata: json!({"input": arguments}),
                        };
                        self.bus.publish(
                            session.id.as_str(),
                            EventPayload::PermissionAsked {
                                id: request.id.clone(),
                                session_id: session.id.clone(),
                                permission: request.permission.clone(),
                                pattern: request.pattern.clone(),
                                title: request.title.clone(),
                                metadata: request.metadata.clone(),
                            },
                        )?;
                        let reply = options.approver.ask(&request).await;
                        self.bus.publish(
                            session.id.as_str(),
                            EventPayload::PermissionReplied {
                                id: request.id.clone(),
                                session_id: session.id.clone(),
                                reply: if reply {
                                    rcode_schema::PermissionAction::Allow
                                } else {
                                    rcode_schema::PermissionAction::Deny
                                },
                            },
                        )?;
                        reply
                    }
                };
                if !allowed {
                    let message = format!("permission denied by the user for {name}");
                    self.set_tool_outcome(&part, ToolStatus::Error, None, Some(message.clone()))?;
                    results.push(LlmContent::ToolResult {
                        call_id: call_id.clone(),
                        name: name.clone(),
                        content: message,
                        is_error: true,
                    });
                    continue;
                }

                let running = self.set_tool_outcome(&part, ToolStatus::Running, None, None)?;
                let _ = running;
                let ctx = ToolContext {
                    workspace: workspace.clone(),
                    permissions: permissions.clone(),
                    cancel: options.cancel.child_token(),
                    session_id: Some(session.id.to_string()),
                    subagent: options.subagent.clone(),
                    depth: options.depth,
                };
                let execution = tokio::select! {
                    _ = options.cancel.cancelled() => Err(rcode_tools::ToolError::Cancelled),
                    result = tool.execute(&ctx, arguments.clone()) => result,
                };
                match execution {
                    Ok(output) => {
                        self.set_tool_outcome(
                            &part,
                            ToolStatus::Completed,
                            Some(output.output.clone()),
                            None,
                        )?;
                        results.push(LlmContent::ToolResult {
                            call_id: call_id.clone(),
                            name: name.clone(),
                            content: truncate(&output.output, 24_000),
                            is_error: false,
                        });
                    }
                    Err(error) => {
                        let message = error.to_string();
                        self.set_tool_outcome(
                            &part,
                            ToolStatus::Error,
                            None,
                            Some(message.clone()),
                        )?;
                        results.push(LlmContent::ToolResult {
                            call_id: call_id.clone(),
                            name: name.clone(),
                            content: truncate(&message, 24_000),
                            is_error: true,
                        });
                    }
                }
            }

            let assistant_parts = self.store.list_parts(&assistant.id)?;
            history.extend(build_history(
                std::slice::from_ref(&assistant),
                &assistant_parts,
            ));
            if !results.is_empty() {
                history.push(LlmMessage {
                    role: rcode_schema::llm::LlmRole::Tool,
                    content: results,
                });
            }

            if calls.is_empty() {
                break;
            }

            // Compact only when the catalog says we are close to the window.
            let ratio = crate::compaction::usage_ratio(&history, info.limit.context.max(1));
            if ratio > self.config.compaction.threshold && self.config.compaction.enabled {
                crate::compaction::compact_history(
                    &mut history,
                    self.config.compaction.keep_messages.max(2),
                );
            }
        }

        session.tokens.add(&outcome.tokens);
        session.cost += outcome.cost;
        session.time_updated = rcode_schema::now_ms();
        session.model = Some(model_ref);
        session.agent = Some(agent_name);
        let model_json = session
            .model
            .as_ref()
            .and_then(|model| serde_json::to_string(model).ok());
        self.store.finish_session_run(
            &session.id,
            &session.tokens,
            session.cost,
            model_json.as_deref(),
            session.agent.as_deref(),
            session.time_updated,
        )?;
        // Re-read presentation fields (title/archive) that another UI action
        // may have changed while this run was streaming.
        let published = self
            .store
            .get_session(&session.id)
            .ok()
            .flatten()
            .unwrap_or_else(|| session.clone());
        self.bus.publish(
            session.id.as_str(),
            EventPayload::SessionUpdated { session: published },
        )?;
        self.bus.publish(
            session.id.as_str(),
            EventPayload::SessionIdle {
                session_id: session.id.clone(),
            },
        )?;
        Ok(outcome)
    }

    fn new_part(&self, message: &Message, ordinal: u32, data: PartData) -> Part {
        let now = rcode_schema::now_ms();
        Part {
            id: PartId(format!(
                "prt_{}_{}",
                message.id.as_str().trim_start_matches("msg_"),
                ordinal
            )),
            message_id: message.id.clone(),
            session_id: message.session_id.clone(),
            ordinal,
            data,
            time_created: now,
            time_updated: now,
        }
    }

    fn save_part(&self, part: &Part, created: bool) -> Result<(), AgentError> {
        self.store.put_part(part)?;
        let payload = if created {
            EventPayload::PartCreated { part: part.clone() }
        } else {
            EventPayload::PartUpdated { part: part.clone() }
        };
        self.bus.publish(part.session_id.as_str(), payload)?;
        Ok(())
    }

    fn append_text(
        &self,
        message: &Message,
        ordinal: u32,
        kind: &str,
        delta: &str,
    ) -> Result<Option<Part>, AgentError> {
        let mut parts = self.store.list_parts(&message.id)?;
        let Some(part) = parts.iter_mut().find(|part| part.ordinal == ordinal) else {
            return Ok(None);
        };
        match (&mut part.data, kind) {
            (PartData::Text { text }, "text") => text.push_str(delta),
            (PartData::Reasoning { text }, "reasoning") => text.push_str(delta),
            _ => return Ok(None),
        }
        part.time_updated = rcode_schema::now_ms();
        Ok(Some(part.clone()))
    }

    fn find_tool_part(&self, message: &Message, call_id: &str) -> Result<Part, AgentError> {
        self.store
            .list_parts(&message.id)?
            .into_iter()
            .find(|part| matches!(&part.data, PartData::Tool { call_id: id, .. } if id == call_id))
            .ok_or_else(|| AgentError::NoModel(format!("tool part missing for {call_id}")))
    }

    fn set_tool_outcome(
        &self,
        part: &Part,
        status: ToolStatus,
        output: Option<String>,
        error: Option<String>,
    ) -> Result<Part, AgentError> {
        let mut updated = part.clone();
        if let PartData::Tool {
            status: current,
            output: current_output,
            error: current_error,
            time_start,
            time_end,
            ..
        } = &mut updated.data
        {
            *current = status;
            if output.is_some() {
                *current_output = output;
            }
            if error.is_some() {
                *current_error = error;
            }
            let now = rcode_schema::now_ms();
            if time_start.is_none() {
                *time_start = Some(now);
            }
            if matches!(status, ToolStatus::Completed | ToolStatus::Error) {
                *time_end = Some(now);
            }
        }
        updated.time_updated = rcode_schema::now_ms();
        self.save_part(&updated, false)?;
        Ok(updated)
    }

    fn fail_part(
        &self,
        message: &Message,
        ordinal: u32,
        error: &LlmError,
    ) -> Result<(), AgentError> {
        let part = self.new_part(
            message,
            ordinal,
            PartData::Error {
                name: "ProviderError".into(),
                message: error.user_message(),
            },
        );
        self.save_part(&part, true)?;
        self.bus.publish(
            message.session_id.as_str(),
            EventPayload::SessionError {
                session_id: message.session_id.clone(),
                name: "ProviderError".into(),
                message: error.user_message(),
            },
        )?;
        Ok(())
    }

    fn finish_run(&self, session: &Session, _outcome: &RunOutcome) -> Result<(), AgentError> {
        self.bus.publish(
            session.id.as_str(),
            EventPayload::SessionIdle {
                session_id: session.id.clone(),
            },
        )?;
        Ok(())
    }
}

fn resource_for(arguments: &Value) -> String {
    for key in ["path", "command", "url", "pattern", "query"] {
        if let Some(value) = arguments.get(key).and_then(Value::as_str) {
            return value.to_string();
        }
    }
    String::new()
}

fn truncate(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut truncated: String = text.chars().take(max).collect();
    truncated.push_str("\n[truncated]");
    truncated
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcode_schema::{ModelInfo, Role};
    use std::collections::VecDeque;
    use std::sync::Mutex;

    struct ScriptedModel {
        steps: Mutex<VecDeque<Vec<LlmEvent>>>,
        info: ModelInfo,
    }

    #[async_trait]
    impl LanguageModel for ScriptedModel {
        async fn stream(
            &self,
            _request: LlmRequest,
            _cancel: CancellationToken,
        ) -> Result<rcode_provider::LlmStream, ProviderError> {
            let events = self
                .steps
                .lock()
                .expect("scripts")
                .pop_front()
                .unwrap_or_else(|| {
                    vec![LlmEvent::Finish {
                        reason: FinishReason::Stop,
                    }]
                });
            Ok(Box::pin(futures::stream::iter(events.into_iter().map(Ok))))
        }

        fn info(&self) -> &ModelInfo {
            &self.info
        }

        fn protocol(&self) -> rcode_schema::Protocol {
            rcode_schema::Protocol::ChatCompletions
        }
    }

    struct ScriptedFactory {
        model: Arc<ScriptedModel>,
    }

    impl ModelFactory for ScriptedFactory {
        fn build(
            &self,
            _model: &rcode_schema::session::ModelRef,
        ) -> Result<Arc<dyn LanguageModel>, ProviderError> {
            Ok(self.model.clone())
        }
    }

    fn fixture(steps: Vec<Vec<LlmEvent>>) -> (AgentEngine, Session, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("existing.txt"), "old").expect("file");
        let store = Arc::new(Store::open_memory().expect("store"));
        let project = store.project_for_directory(dir.path()).expect("project");
        let session = Session::new(project.id.clone(), dir.path().to_string_lossy());
        store.create_session(&session).expect("session");
        let user = Message {
            id: MessageId::new(),
            session_id: session.id.clone(),
            role: Role::User,
            seq: store.next_seq(&session.id).expect("seq"),
            time_created: 0,
            time_updated: 0,
            model: None,
            agent: None,
        };
        store.add_message(&user).expect("user");
        let part = Part {
            id: PartId::new(),
            message_id: user.id.clone(),
            session_id: session.id.clone(),
            ordinal: 0,
            data: PartData::Text {
                text: "please write the file".into(),
            },
            time_created: 0,
            time_updated: 0,
        };
        store.put_part(&part).expect("part");

        let model = Arc::new(ScriptedModel {
            steps: Mutex::new(steps.into()),
            info: ModelInfo {
                id: "fake".into(),
                limit: rcode_schema::ModelLimit {
                    context: 10_000,
                    output: 4_000,
                },
                ..Default::default()
            },
        });
        let engine = AgentEngine::new(
            store,
            Arc::new(ScriptedFactory { model }),
            ToolRegistry::builtin(),
            AgentRegistry::builtin(),
            rcode_schema::Config::default(),
        );
        (engine, session, dir)
    }

    #[tokio::test]
    async fn runs_tool_call_then_text_and_persists_events() {
        let steps = vec![
            vec![
                LlmEvent::ToolCall {
                    id: "call_1".into(),
                    name: "write".into(),
                    arguments: json!({"path": "created.txt", "content": "hello"}),
                },
                LlmEvent::Usage {
                    tokens: Tokens {
                        input: 10,
                        output: 5,
                        ..Default::default()
                    },
                },
                LlmEvent::Finish {
                    reason: FinishReason::ToolCalls,
                },
            ],
            vec![
                LlmEvent::TextDelta {
                    text: "Done.".into(),
                },
                LlmEvent::Finish {
                    reason: FinishReason::Stop,
                },
            ],
        ];
        let (engine, session, dir) = fixture(steps);
        let outcome = engine
            .run(
                RunOptions::new(session.id.clone())
                    .with_approver(Arc::new(AllowAll))
                    .with_model(rcode_schema::session::ModelRef {
                        provider_id: "fake".into(),
                        model_id: "fake".into(),
                        variant: None,
                    }),
            )
            .await
            .expect("run");
        assert_eq!(outcome.steps, 2);
        assert_eq!(outcome.tokens.input, 10);
        assert_eq!(outcome.final_text, "Done.");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("created.txt")).expect("file"),
            "hello"
        );
        let parts = engine.store.list_session_parts(&session.id).expect("parts");
        assert!(parts.iter().any(|part| matches!(
            &part.data,
            PartData::Tool { status: ToolStatus::Completed, tool, .. } if tool == "write"
        )));
        let events = engine
            .store
            .list_events(session.id.as_str(), 0, 500)
            .expect("events");
        assert!(events
            .iter()
            .any(|event| matches!(&event.payload, EventPayload::PermissionAsked { .. })));
        assert!(events
            .iter()
            .any(|event| matches!(&event.payload, EventPayload::SessionIdle { .. })));
    }

    #[tokio::test]
    async fn never_ask_allows_ask_tools_without_a_prompt() {
        let steps = vec![
            vec![
                LlmEvent::ToolCall {
                    id: "call_1".into(),
                    name: "write".into(),
                    arguments: json!({"path": "no-prompt.txt", "content": "ok"}),
                },
                LlmEvent::Finish {
                    reason: FinishReason::ToolCalls,
                },
            ],
            vec![LlmEvent::Finish {
                reason: FinishReason::Stop,
            }],
        ];
        let (engine, session, dir) = fixture(steps);
        let mut options = RunOptions::new(session.id.clone())
            .with_approver(Arc::new(DenyAll))
            .with_model(rcode_schema::session::ModelRef {
                provider_id: "fake".into(),
                model_id: "fake".into(),
                variant: None,
            });
        options.never_ask = true;
        engine.run(options).await.expect("run");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("no-prompt.txt")).expect("file"),
            "ok"
        );
        let events = engine
            .store
            .list_events(session.id.as_str(), 0, 500)
            .expect("events");
        assert!(!events
            .iter()
            .any(|event| matches!(&event.payload, EventPayload::PermissionAsked { .. })));
    }

    #[tokio::test]
    async fn denial_blocks_the_write_and_reports_an_error() {
        let steps = vec![
            vec![
                LlmEvent::ToolCall {
                    id: "call_1".into(),
                    name: "write".into(),
                    arguments: json!({"path": "blocked.txt", "content": "no"}),
                },
                LlmEvent::Finish {
                    reason: FinishReason::ToolCalls,
                },
            ],
            vec![LlmEvent::Finish {
                reason: FinishReason::Stop,
            }],
        ];
        let (engine, session, dir) = fixture(steps);
        engine
            .run(
                RunOptions::new(session.id.clone())
                    .with_approver(Arc::new(DenyAll))
                    .with_model(rcode_schema::session::ModelRef {
                        provider_id: "fake".into(),
                        model_id: "fake".into(),
                        variant: None,
                    }),
            )
            .await
            .expect("run");
        assert!(!dir.path().join("blocked.txt").exists());
        let parts = engine.store.list_session_parts(&session.id).expect("parts");
        let tool = parts
            .iter()
            .find_map(|part| match &part.data {
                PartData::Tool { status, error, .. } => Some((*status, error.clone())),
                _ => None,
            })
            .expect("tool part");
        assert_eq!(tool.0, ToolStatus::Error);
        assert!(tool.1.unwrap_or_default().contains("permission denied"));
    }

    #[tokio::test]
    async fn workspace_override_keeps_edits_in_the_isolated_copy() {
        let steps = vec![
            vec![
                LlmEvent::ToolCall {
                    id: "call_1".into(),
                    name: "write".into(),
                    arguments: json!({"path": "copy.txt", "content": "isolated"}),
                },
                LlmEvent::Finish {
                    reason: FinishReason::ToolCalls,
                },
            ],
            vec![LlmEvent::Finish {
                reason: FinishReason::Stop,
            }],
        ];
        let (engine, session, source) = fixture(steps);
        let copy = tempfile::tempdir().expect("copy");
        let mut options = RunOptions::new(session.id.clone())
            .with_approver(Arc::new(AllowAll))
            .with_model(rcode_schema::session::ModelRef {
                provider_id: "fake".into(),
                model_id: "fake".into(),
                variant: None,
            });
        options.workspace = Some(copy.path().to_path_buf());
        engine.run(options).await.expect("run");
        assert_eq!(
            std::fs::read_to_string(copy.path().join("copy.txt")).expect("copy file"),
            "isolated"
        );
        assert!(!source.path().join("copy.txt").exists());
    }

    struct FlakyModel {
        info: ModelInfo,
        calls: std::sync::atomic::AtomicU32,
        fail_first: u32,
    }

    #[async_trait]
    impl LanguageModel for FlakyModel {
        async fn stream(
            &self,
            _request: LlmRequest,
            _cancel: CancellationToken,
        ) -> Result<rcode_provider::LlmStream, ProviderError> {
            let call = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if call < self.fail_first {
                return Err(ProviderError::RateLimit("slow down".into()));
            }
            Ok(Box::pin(futures::stream::iter(vec![
                Ok(LlmEvent::TextDelta { text: "ok".into() }),
                Ok(LlmEvent::Finish {
                    reason: FinishReason::Stop,
                }),
            ])))
        }

        fn info(&self) -> &ModelInfo {
            &self.info
        }

        fn protocol(&self) -> rcode_schema::Protocol {
            rcode_schema::Protocol::ChatCompletions
        }
    }

    struct FlakyFactory(Arc<FlakyModel>);

    impl ModelFactory for FlakyFactory {
        fn build(
            &self,
            _model: &rcode_schema::session::ModelRef,
        ) -> Result<Arc<dyn LanguageModel>, ProviderError> {
            Ok(self.0.clone())
        }
    }

    #[tokio::test]
    async fn transient_provider_errors_are_retried_before_streaming() {
        let dir = tempfile::tempdir().expect("tmp");
        let store = Arc::new(Store::open_memory().expect("store"));
        let project = store.project_for_directory(dir.path()).expect("project");
        let session = Session::new(project.id.clone(), dir.path().to_string_lossy());
        store.create_session(&session).expect("session");
        let user = Message {
            id: MessageId::new(),
            session_id: session.id.clone(),
            role: Role::User,
            seq: 1,
            time_created: 0,
            time_updated: 0,
            model: None,
            agent: None,
        };
        store.add_message(&user).expect("user");
        store
            .put_part(&Part {
                id: PartId::new(),
                message_id: user.id.clone(),
                session_id: session.id.clone(),
                ordinal: 0,
                data: PartData::Text {
                    text: "retry".into(),
                },
                time_created: 0,
                time_updated: 0,
            })
            .expect("part");
        let model = Arc::new(FlakyModel {
            info: ModelInfo::default(),
            calls: std::sync::atomic::AtomicU32::new(0),
            fail_first: 2,
        });
        let engine = AgentEngine::new(
            store,
            Arc::new(FlakyFactory(model.clone())),
            ToolRegistry::builtin(),
            AgentRegistry::builtin(),
            rcode_schema::Config::default(),
        );
        let outcome = engine
            .run(
                RunOptions::new(session.id.clone())
                    .with_approver(Arc::new(AllowAll))
                    .with_model(rcode_schema::session::ModelRef {
                        provider_id: "fake".into(),
                        model_id: "fake".into(),
                        variant: None,
                    }),
            )
            .await
            .expect("run");
        assert_eq!(outcome.final_text, "ok");
        assert_eq!(
            model.calls.load(std::sync::atomic::Ordering::SeqCst),
            3,
            "two transient failures then a success"
        );
    }

    #[tokio::test]
    async fn read_only_sessions_refuse_to_run() {
        let (engine, mut session, _dir) = fixture(vec![]);
        session.read_only = true;
        engine.store.update_session(&session).expect("update");
        let error = engine
            .run(RunOptions::new(session.id.clone()))
            .await
            .expect_err("read only");
        assert!(matches!(error, AgentError::ReadOnly));
    }
}
