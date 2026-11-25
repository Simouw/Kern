//! Server implementation of the `task` tool: creates a child session, runs the
//! same engine with the parent's approval policy, and returns the final text.

use std::sync::Arc;

use async_trait::async_trait;
use rcode_agent::{Approver, RunOptions};
use rcode_schema::Session;
use rcode_tools::{SubagentResult, SubagentRunner};
use tokio_util::sync::CancellationToken;

use crate::{api, AppState};

const MAX_DEPTH: u32 = 2;
const MAX_STEPS: u32 = 12;

#[derive(Clone)]
pub struct ServerSubagentRunner {
    state: AppState,
    approver: Arc<dyn Approver>,
}

impl ServerSubagentRunner {
    pub fn new(state: AppState, approver: Arc<dyn Approver>) -> Self {
        Self { state, approver }
    }
}

#[async_trait]
impl SubagentRunner for ServerSubagentRunner {
    async fn run_subagent(
        &self,
        parent_session: Option<String>,
        prompt: String,
        agent: Option<String>,
        depth: u32,
        cancel: CancellationToken,
    ) -> Result<SubagentResult, String> {
        if depth >= MAX_DEPTH {
            return Err(format!("subagent depth limit reached ({MAX_DEPTH})"));
        }
        let parent_id = parent_session
            .as_deref()
            .and_then(rcode_schema::SessionId::parse)
            .ok_or_else(|| "subagent has no parent session".to_string())?;
        let parent = self
            .state
            .store
            .get_session(&parent_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "parent session not found".to_string())?;

        let mut child = Session::new(parent.project_id.clone(), parent.directory.clone());
        child.parent_id = Some(parent.id.clone());
        child.model = parent.model.clone();
        child.agent = agent.or_else(|| parent.agent.clone());
        child.title = Some(format!(
            "Subagent · {}",
            prompt
                .lines()
                .next()
                .unwrap_or("task")
                .chars()
                .take(64)
                .collect::<String>()
        ));
        self.state
            .store
            .create_session(&child)
            .map_err(|error| error.to_string())?;
        self.state
            .store
            .set_session_state(
                &child.id,
                "working",
                "working",
                rcode_schema::now_ms(),
                Some("subagent"),
                None,
                false,
                None,
                rcode_schema::now_ms(),
            )
            .map_err(|error| error.to_string())?;
        let agent_for_prompt = child.agent.clone();
        api::persist_prompt(
            &self.state,
            &mut child,
            std::slice::from_ref(&prompt),
            &[],
            &agent_for_prompt,
        )
        .map_err(|error| error.to_string())?;

        let mut options = RunOptions::new(child.id.clone());
        options.model = child.model.clone();
        options.agent = child.agent.clone();
        options.cancel = cancel;
        options.approver = self.approver.clone();
        options.depth = depth + 1;
        options.max_steps = Some(MAX_STEPS);
        options.subagent = Some(Arc::new(Self::new(
            self.state.clone(),
            self.approver.clone(),
        )));
        options.never_ask = self
            .state
            .config
            .read()
            .map(|config| config.never_ask_permissions)
            .unwrap_or(false);

        self.state
            .runs
            .lock()
            .await
            .insert(child.id.to_string(), options.cancel.clone());
        let result = self.state.engine.run(options).await;
        self.state.runs.lock().await.remove(child.id.as_str());
        match result {
            Ok(outcome) => Ok(SubagentResult {
                session_id: child.id.to_string(),
                text: outcome.final_text,
            }),
            Err(error) => {
                let now = rcode_schema::now_ms();
                let _ = self.state.store.set_session_state(
                    &child.id,
                    "failed",
                    "needs_you",
                    now,
                    Some("subagent failed"),
                    Some(&error.to_string()),
                    true,
                    None,
                    now,
                );
                Err(error.to_string())
            }
        }
    }
}
