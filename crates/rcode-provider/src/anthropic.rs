use async_trait::async_trait;
use eventsource_stream::Eventsource;
use futures::StreamExt;
use rcode_schema::llm::{
    FinishReason, LlmContent, LlmEvent, LlmMessage, LlmRequest, LlmRole, ProviderError,
};
use rcode_schema::{ModelInfo, Protocol, Tokens};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::{map_status, ClientConfig, LanguageModel, LlmStream};

pub struct AnthropicModel {
    client: reqwest::Client,
    info: ModelInfo,
    base_url: String,
    config: ClientConfig,
}

impl AnthropicModel {
    pub fn new(
        client: reqwest::Client,
        _provider_id: String,
        info: ModelInfo,
        base_url: String,
        config: ClientConfig,
    ) -> Self {
        Self {
            client,
            info,
            base_url,
            config,
        }
    }
}

/// Anthropic requires alternating roles; consecutive blocks of the same role are
/// merged into a single message.
pub fn messages_body(request: &LlmRequest, info: &ModelInfo) -> Value {
    let mut messages: Vec<Value> = Vec::new();
    let mut system = request.system.clone().unwrap_or_default();
    for message in &request.messages {
        match message.role {
            LlmRole::System => {
                if !system.is_empty() {
                    system.push_str("\n\n");
                }
                system.push_str(&message.text());
            }
            LlmRole::User | LlmRole::Tool | LlmRole::Assistant => {
                let blocks = content_blocks(message);
                if blocks.is_empty() {
                    continue;
                }
                let role = if message.role == LlmRole::Assistant {
                    "assistant"
                } else {
                    "user"
                };
                if let Some(last) = messages.last_mut() {
                    if last.get("role").and_then(Value::as_str) == Some(role) {
                        if let Some(array) = last.get_mut("content").and_then(Value::as_array_mut) {
                            array.extend(blocks);
                            continue;
                        }
                    }
                }
                messages.push(json!({"role": role, "content": blocks}));
            }
        }
    }
    let model = if info.id.is_empty() {
        request.model_id.clone()
    } else {
        info.id.clone()
    };
    let mut body = json!({
        "model": model,
        "max_tokens": request.max_tokens.unwrap_or(8192),
        "messages": messages,
        "stream": true,
    });
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    if let Some(temperature) = request.temperature {
        body["temperature"] = json!(temperature);
    }
    if !request.tools.is_empty() {
        body["tools"] = Value::Array(
            request
                .tools
                .iter()
                .map(|tool| {
                    json!({
                        "name": tool.name,
                        "description": tool.description,
                        "input_schema": tool.parameters,
                    })
                })
                .collect(),
        );
    }
    if info.reasoning && request.reasoning {
        body["thinking"] = json!({"type": "enabled", "budget_tokens": 2048});
        // Anthropic requires temperature=1 when thinking is enabled.
        body["temperature"] = json!(1.0);
    }
    body
}

fn content_blocks(message: &LlmMessage) -> Vec<Value> {
    let mut blocks = Vec::new();
    for content in &message.content {
        match content {
            LlmContent::Text { text } if !text.is_empty() => {
                blocks.push(json!({"type": "text", "text": text}));
            }
            LlmContent::Reasoning { .. } => {}
            LlmContent::Image { mime, data } => {
                blocks.push(json!({
                    "type": "image",
                    "source": {"type": "base64", "media_type": mime, "data": data},
                }));
            }
            LlmContent::ToolCall {
                id,
                name,
                arguments,
            } => {
                blocks.push(json!({
                    "type": "tool_use",
                    "id": id,
                    "name": name,
                    "input": arguments,
                }));
            }
            LlmContent::ToolResult {
                call_id,
                content,
                is_error,
                ..
            } => {
                blocks.push(json!({
                    "type": "tool_result",
                    "tool_use_id": call_id,
                    "content": content,
                    "is_error": is_error,
                }));
            }
            LlmContent::Text { .. } => {}
        }
    }
    blocks
}

fn stop_reason(reason: Option<&str>, had_tool_calls: bool) -> FinishReason {
    if had_tool_calls {
        return FinishReason::ToolCalls;
    }
    match reason {
        Some("max_tokens") => FinishReason::Length,
        Some("refusal") => FinishReason::ContentFilter,
        _ => FinishReason::Stop,
    }
}

#[async_trait]
impl LanguageModel for AnthropicModel {
    async fn stream(
        &self,
        request: LlmRequest,
        cancel: CancellationToken,
    ) -> Result<LlmStream, ProviderError> {
        let body = messages_body(&request, &self.info);
        let url = format!("{}/messages", self.base_url);
        let mut builder = self
            .client
            .post(&url)
            .header("user-agent", self.config.user_agent())
            .header("accept", "text/event-stream")
            .header("anthropic-version", "2023-06-01")
            .json(&body);
        if let Some(key) = &self.config.api_key {
            if self.base_url.contains("opencode.ai") {
                builder = builder.bearer_auth(key);
            } else {
                builder = builder.header("x-api-key", key);
            }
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
            let mut input_tokens = 0u64;
            let mut output_tokens = 0u64;
            let mut cache_read = 0u64;
            let mut cache_write = 0u64;
            let mut stop: Option<String> = None;
            let mut current: Option<(String, String, String)> = None;
            let mut calls = 0usize;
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
                let Ok(value) = serde_json::from_str::<Value>(&event.data) else {
                    continue;
                };
                match value.get("type").and_then(Value::as_str).unwrap_or_default() {
                    "message_start" => {
                        let usage = value
                            .get("message")
                            .and_then(|message| message.get("usage"))
                            .cloned()
                            .unwrap_or(Value::Null);
                        input_tokens = usage.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                        cache_read = usage.get("cache_read_input_tokens").and_then(Value::as_u64).unwrap_or(0);
                        cache_write = usage.get("cache_creation_input_tokens").and_then(Value::as_u64).unwrap_or(0);
                    }
                    "content_block_start" => {
                        if let Some(block) = value.get("content_block") {
                            if block.get("type").and_then(Value::as_str) == Some("tool_use") {
                                current = Some((
                                    block.get("id").and_then(Value::as_str).unwrap_or("call").to_string(),
                                    block.get("name").and_then(Value::as_str).unwrap_or("unknown").to_string(),
                                    String::new(),
                                ));
                            }
                        }
                    }
                    "content_block_delta" => {
                        if let Some(delta) = value.get("delta") {
                            match delta.get("type").and_then(Value::as_str).unwrap_or_default() {
                                "text_delta" => {
                                    if let Some(text) = delta.get("text").and_then(Value::as_str) {
                                        yield Ok(LlmEvent::TextDelta { text: text.to_string() });
                                    }
                                }
                                "thinking_delta" => {
                                    if let Some(text) = delta.get("thinking").and_then(Value::as_str) {
                                        yield Ok(LlmEvent::ReasoningDelta { text: text.to_string() });
                                    }
                                }
                                "input_json_delta" => {
                                    if let (Some(entry), Some(partial)) = (
                                        current.as_mut(),
                                        delta.get("partial_json").and_then(Value::as_str),
                                    ) {
                                        entry.2.push_str(partial);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    "content_block_stop" => {
                        if let Some((id, name, arguments)) = current.take() {
                            calls += 1;
                            let parsed = serde_json::from_str::<Value>(&arguments).unwrap_or(Value::Null);
                            yield Ok(LlmEvent::ToolCall { id, name, arguments: parsed });
                        }
                    }
                    "message_delta" => {
                        if let Some(usage) = value.get("usage") {
                            output_tokens = usage.get("output_tokens").and_then(Value::as_u64).unwrap_or(output_tokens);
                        }
                        if let Some(reason) = value
                            .get("delta")
                            .and_then(|delta| delta.get("stop_reason"))
                            .and_then(Value::as_str)
                        {
                            stop = Some(reason.to_string());
                        }
                    }
                    "error" => {
                        let message = value
                            .get("error")
                            .and_then(|error| error.get("message"))
                            .and_then(Value::as_str)
                            .unwrap_or("provider error")
                            .to_string();
                        yield Err(ProviderError::InvalidRequest(message));
                        return;
                    }
                    "message_stop" => break,
                    _ => {}
                }
            }
            yield Ok(LlmEvent::Usage {
                tokens: Tokens {
                    input: input_tokens,
                    output: output_tokens,
                    reasoning: 0,
                    cache_read,
                    cache_write,
                },
            });
            yield Ok(LlmEvent::Finish {
                reason: stop_reason(stop.as_deref(), calls > 0),
            });
        }))
    }

    fn info(&self) -> &ModelInfo {
        &self.info
    }

    fn protocol(&self) -> Protocol {
        Protocol::Messages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_images_use_the_messages_image_block() {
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
        let blocks = content_blocks(&message);
        assert!(blocks.iter().any(|block| block["type"] == "image"
            && block["source"]["media_type"] == "image/png"
            && block["source"]["data"] == "aGVsbG8="));
    }

    #[test]
    fn messages_merge_same_role_and_encode_tools() {
        let request = LlmRequest {
            provider_id: "opencode-go".into(),
            model_id: "claude-haiku-5-5".into(),
            variant: None,
            system: Some("system".into()),
            messages: vec![
                LlmMessage::user("one"),
                LlmMessage::user("two"),
                LlmMessage {
                    role: LlmRole::Tool,
                    content: vec![LlmContent::ToolResult {
                        call_id: "call_1".into(),
                        name: "read".into(),
                        content: "data".into(),
                        is_error: false,
                    }],
                },
            ],
            tools: vec![],
            temperature: None,
            max_tokens: Some(100),
            reasoning: false,
            session_id: None,
            project_id: None,
        };
        let body = messages_body(&request, &ModelInfo::default());
        assert_eq!(body["system"], "system");
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(body["messages"][0]["content"].as_array().unwrap().len(), 3);
        assert_eq!(body["messages"][0]["content"][2]["type"], "tool_result");
        assert_eq!(body["max_tokens"], 100);
    }
}
