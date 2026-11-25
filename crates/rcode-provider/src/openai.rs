use async_trait::async_trait;
use eventsource_stream::Eventsource;
use futures::StreamExt;
use rcode_schema::llm::{
    FinishReason, LlmContent, LlmEvent, LlmMessage, LlmRequest, LlmRole, ProviderError,
};
use rcode_schema::{ModelInfo, Protocol, Tokens};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::{map_status, usage_from_openai, ClientConfig, LanguageModel, LlmStream};

pub struct OpenAiModel {
    client: reqwest::Client,
    provider_id: String,
    info: ModelInfo,
    base_url: String,
    config: ClientConfig,
}

impl OpenAiModel {
    pub fn new(
        client: reqwest::Client,
        provider_id: String,
        info: ModelInfo,
        base_url: String,
        config: ClientConfig,
    ) -> Self {
        Self {
            client,
            provider_id,
            info,
            base_url,
            config,
        }
    }

    fn token_field(&self) -> &'static str {
        // Newer OpenAI reasoning models reject `max_tokens`.
        if self.provider_id == "openai"
            && (self.info.id.starts_with("gpt-5")
                || self.info.id.starts_with("gpt-6")
                || self.info.id.starts_with('o'))
        {
            "max_completion_tokens"
        } else {
            "max_tokens"
        }
    }
}

pub fn chat_body(request: &LlmRequest, info: &ModelInfo, token_field: &str) -> Value {
    let mut messages = Vec::new();
    if let Some(system) = &request.system {
        messages.push(json!({"role": "system", "content": system}));
    }
    for message in &request.messages {
        messages.extend(convert_message(message));
    }
    let model = info
        .api
        .as_ref()
        .map(|api| api.id.clone())
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| request.model_id.clone());
    let mut body = json!({
        "model": model,
        "messages": messages,
        "stream": true,
        "stream_options": {"include_usage": true},
    });
    if !request.tools.is_empty() {
        body["tools"] = Value::Array(
            request
                .tools
                .iter()
                .map(|tool| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": tool.name,
                            "description": tool.description,
                            "parameters": tool.parameters,
                        }
                    })
                })
                .collect(),
        );
        body["tool_choice"] = json!("auto");
    }
    if let Some(temperature) = request.temperature {
        body["temperature"] = json!(temperature);
    }
    if let Some(max_tokens) = request.max_tokens {
        body[token_field] = json!(max_tokens);
    }
    if let Some(variant) = &request.variant {
        if info.reasoning {
            body["reasoning_effort"] = json!(variant);
        }
    }
    body
}

fn convert_message(message: &LlmMessage) -> Vec<Value> {
    let text = message.text();
    match message.role {
        LlmRole::System => vec![json!({"role": "system", "content": text})],
        LlmRole::User => {
            let images = message
                .content
                .iter()
                .filter_map(|content| match content {
                    LlmContent::Image { mime, data } => Some(json!({
                        "type": "image_url",
                        "image_url": {"url": format!("data:{mime};base64,{data}")}
                    })),
                    _ => None,
                })
                .collect::<Vec<_>>();
            if images.is_empty() {
                vec![json!({"role": "user", "content": text})]
            } else {
                let mut blocks = Vec::new();
                if !text.is_empty() {
                    blocks.push(json!({"type": "text", "text": text}));
                }
                blocks.extend(images);
                vec![json!({"role": "user", "content": blocks})]
            }
        }
        LlmRole::Tool => message
            .content
            .iter()
            .filter_map(|content| match content {
                LlmContent::ToolResult {
                    call_id,
                    content,
                    is_error,
                    ..
                } => Some(json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "content": if *is_error { format!("ERROR: {content}") } else { content.clone() },
                })),
                _ => None,
            })
            .collect(),
        LlmRole::Assistant => {
            let mut value = json!({"role": "assistant", "content": if text.is_empty() { Value::Null } else { json!(text) }});
            let calls: Vec<Value> = message
                .content
                .iter()
                .filter_map(|content| match content {
                    LlmContent::ToolCall {
                        id,
                        name,
                        arguments,
                    } => Some(json!({
                        "id": id,
                        "type": "function",
                        "function": {"name": name, "arguments": arguments.to_string()}
                    })),
                    _ => None,
                })
                .collect();
            if !calls.is_empty() {
                value["tool_calls"] = Value::Array(calls);
            }
            vec![value]
        }
    }
}

fn finish(reason: Option<&str>, had_tool_calls: bool) -> FinishReason {
    if had_tool_calls {
        return FinishReason::ToolCalls;
    }
    match reason {
        Some("length") => FinishReason::Length,
        Some("content_filter") => FinishReason::ContentFilter,
        _ => FinishReason::Stop,
    }
}

#[async_trait]
impl LanguageModel for OpenAiModel {
    async fn stream(
        &self,
        request: LlmRequest,
        cancel: CancellationToken,
    ) -> Result<LlmStream, ProviderError> {
        let body = chat_body(&request, &self.info, self.token_field());
        let url = format!("{}/chat/completions", self.base_url);
        let mut builder = self
            .client
            .post(&url)
            .header("user-agent", self.config.user_agent())
            .header("accept", "text/event-stream")
            .json(&body);
        if let Some(key) = &self.config.api_key {
            builder = builder.bearer_auth(key);
        }
        for (name, value) in self.config.inference_headers(&self.base_url) {
            builder = builder.header(name, value);
        }
        builder = builder.header("x-opencode-client", "rcode");
        if let Some(session) = &request.session_id {
            builder = builder
                .header("x-opencode-session", session)
                .header("x-opencode-session-id", session)
                .header("x-session-affinity", session)
                .header("X-Session-Id", session);
        }
        if let Some(project) = &request.project_id {
            builder = builder.header("x-opencode-project", project);
        }
        let response = builder
            .send()
            .await
            .map_err(|error| ProviderError::Transport(error.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(map_status(status.as_u16(), body));
        }

        let mut events = response.bytes_stream().eventsource();
        Ok(Box::pin(async_stream::stream! {
            let mut calls: Vec<(String, String, String)> = Vec::new();
            let mut finish_reason: Option<String> = None;
            let mut usage_sent = false;
            loop {
                let next = tokio::select! {
                    _ = cancel.cancelled() => {
                        yield Err(ProviderError::Cancelled);
                        return;
                    }
                    next = events.next() => next,
                };
                let event = match next {
                    None => break,
                    Some(Err(error)) => {
                        yield Err(ProviderError::Transport(error.to_string()));
                        return;
                    }
                    Some(Ok(event)) => event,
                };
                if event.data.trim() == "[DONE]" {
                    break;
                }
                let Ok(value) = serde_json::from_str::<Value>(&event.data) else {
                    continue;
                };
                if let Some(error) = value.get("error").filter(|error| !error.is_null()) {
                    let message = error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("provider error")
                        .to_string();
                    yield Err(ProviderError::InvalidRequest(message));
                    return;
                }
                if let Some(usage) = value.get("usage").filter(|usage| !usage.is_null()) {
                    usage_sent = true;
                    yield Ok(LlmEvent::Usage { tokens: usage_from_openai(usage) });
                }
                let Some(choice) = value.get("choices").and_then(|choices| choices.get(0)) else {
                    continue;
                };
                if let Some(delta) = choice.get("delta") {
                    if let Some(text) = delta.get("content").and_then(Value::as_str) {
                        if !text.is_empty() {
                            yield Ok(LlmEvent::TextDelta { text: text.to_string() });
                        }
                    }
                    let reasoning = delta
                        .get("reasoning_content")
                        .or_else(|| delta.get("reasoning"))
                        .and_then(Value::as_str);
                    if let Some(text) = reasoning {
                        if !text.is_empty() {
                            yield Ok(LlmEvent::ReasoningDelta { text: text.to_string() });
                        }
                    }
                    if let Some(tool_calls) = delta.get("tool_calls").and_then(Value::as_array) {
                        for call in tool_calls {
                            let index = call.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                            while calls.len() <= index {
                                calls.push((String::new(), String::new(), String::new()));
                            }
                            let entry = &mut calls[index];
                            if let Some(id) = call.get("id").and_then(Value::as_str) {
                                if !id.is_empty() {
                                    entry.0 = id.to_string();
                                }
                            }
                            if let Some(function) = call.get("function") {
                                if let Some(name) = function.get("name").and_then(Value::as_str) {
                                    if !name.is_empty() {
                                        entry.1 = name.to_string();
                                    }
                                }
                                if let Some(arguments) = function.get("arguments").and_then(Value::as_str) {
                                    entry.2.push_str(arguments);
                                }
                            }
                        }
                    }
                }
                if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
                    finish_reason = Some(reason.to_string());
                }
            }
            let had_calls = !calls.is_empty();
            for (index, (id, name, arguments)) in calls.into_iter().enumerate() {
                if name.is_empty() {
                    continue;
                }
                let parsed = serde_json::from_str::<Value>(&arguments).unwrap_or(Value::Null);
                yield Ok(LlmEvent::ToolCall {
                    id: if id.is_empty() { format!("call_{index}") } else { id },
                    name,
                    arguments: parsed,
                });
            }
            if !usage_sent {
                yield Ok(LlmEvent::Usage { tokens: Tokens::default() });
            }
            yield Ok(LlmEvent::Finish {
                reason: finish(finish_reason.as_deref(), had_calls),
            });
        }))
    }

    fn info(&self) -> &ModelInfo {
        &self.info
    }

    fn protocol(&self) -> Protocol {
        Protocol::ChatCompletions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcode_schema::llm::{LlmRequest, ToolDef};

    fn request() -> LlmRequest {
        LlmRequest {
            provider_id: "opencode-go".into(),
            model_id: "deepseek-v4.1-flash".into(),
            variant: Some("high".into()),
            system: Some("Be precise.".into()),
            messages: vec![
                LlmMessage::user("hello"),
                LlmMessage {
                    role: LlmRole::Assistant,
                    content: vec![LlmContent::ToolCall {
                        id: "call_1".into(),
                        name: "read".into(),
                        arguments: json!({"path": "a.txt"}),
                    }],
                },
                LlmMessage {
                    role: LlmRole::Tool,
                    content: vec![LlmContent::ToolResult {
                        call_id: "call_1".into(),
                        name: "read".into(),
                        content: "file".into(),
                        is_error: false,
                    }],
                },
            ],
            tools: vec![ToolDef {
                name: "read".into(),
                description: "read a file".into(),
                parameters: json!({"type": "object"}),
            }],
            temperature: Some(0.2),
            max_tokens: Some(1000),
            reasoning: true,
            session_id: Some("ses_test".into()),
            project_id: Some("prj_test".into()),
        }
    }

    #[test]
    fn body_includes_tools_reasoning_and_history() {
        let info = ModelInfo {
            id: "deepseek-v4.1-flash".into(),
            reasoning: true,
            ..Default::default()
        };
        let body = chat_body(&request(), &info, "max_tokens");
        assert_eq!(body["stream"], true);
        assert_eq!(body["reasoning_effort"], "high");
        assert_eq!(body["max_tokens"], 1000);
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(
            body["messages"][2]["tool_calls"][0]["function"]["name"],
            "read"
        );
        assert_eq!(body["messages"][3]["role"], "tool");
        assert_eq!(body["tools"][0]["function"]["name"], "read");
    }

    #[test]
    fn user_images_use_the_chat_completions_image_block() {
        let message = LlmMessage {
            role: LlmRole::User,
            content: vec![
                LlmContent::Text {
                    text: "look".into(),
                },
                LlmContent::Image {
                    mime: "image/png".into(),
                    data: "aGVsbG8=".into(),
                },
            ],
        };
        let values = convert_message(&message);
        assert_eq!(values.len(), 1);
        let blocks = values[0]["content"].as_array().expect("blocks");
        assert!(blocks.iter().any(|block| block["type"] == "image_url"
            && block["image_url"]["url"] == "data:image/png;base64,aGVsbG8="));
    }

    #[test]
    fn finish_reason_prefers_tool_calls() {
        assert_eq!(finish(Some("stop"), true), FinishReason::ToolCalls);
        assert_eq!(finish(Some("length"), false), FinishReason::Length);
        assert_eq!(finish(None, false), FinishReason::Stop);
    }
}
