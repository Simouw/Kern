use std::collections::HashMap;

use rcode_schema::llm::{LlmContent, LlmMessage};
use rcode_schema::{Message, Part, PartData, Role};

/// Converts stored messages and parts into a provider-neutral conversation.
///
/// Assistant tool calls become `ToolCall` content; completed tool parts are
/// emitted as separate `tool` messages so every adapter can map them correctly.
/// The compiled system prompt is never part of this history.
pub fn build_history(messages: &[Message], parts: &[Part]) -> Vec<LlmMessage> {
    let mut by_message: HashMap<&str, Vec<&Part>> = HashMap::new();
    for part in parts {
        by_message
            .entry(part.message_id.as_str())
            .or_default()
            .push(part);
    }
    let mut history = Vec::new();
    for message in messages {
        let mut message_parts = by_message.remove(message.id.as_str()).unwrap_or_default();
        message_parts.sort_by_key(|part| part.ordinal);
        match message.role {
            Role::User => {
                let mut content = Vec::new();
                for part in &message_parts {
                    match &part.data {
                        PartData::Text { text } if !text.trim().is_empty() => {
                            content.push(LlmContent::Text { text: text.clone() });
                        }
                        PartData::File {
                            mime: Some(mime),
                            url: Some(url),
                            ..
                        } if mime.starts_with("image/") => {
                            if let Some(data) = url
                                .strip_prefix("data:")
                                .and_then(|value| value.split_once(','))
                            {
                                content.push(LlmContent::Image {
                                    mime: mime.clone(),
                                    data: data.1.to_string(),
                                });
                            }
                        }
                        _ => {}
                    }
                }
                if !content.is_empty() {
                    history.push(LlmMessage {
                        role: rcode_schema::llm::LlmRole::User,
                        content,
                    });
                }
            }
            Role::Assistant => {
                let mut content = Vec::new();
                let mut results = Vec::new();
                for part in &message_parts {
                    match &part.data {
                        PartData::Text { text } if !text.is_empty() => {
                            content.push(LlmContent::Text { text: text.clone() });
                        }
                        PartData::Reasoning { text } if !text.is_empty() => {
                            content.push(LlmContent::Reasoning { text: text.clone() });
                        }
                        PartData::Tool {
                            call_id,
                            tool,
                            status,
                            input,
                            output,
                            error,
                            ..
                        } => {
                            content.push(LlmContent::ToolCall {
                                id: call_id.clone(),
                                name: tool.clone(),
                                arguments: input.clone(),
                            });
                            if matches!(
                                status,
                                rcode_schema::ToolStatus::Completed
                                    | rcode_schema::ToolStatus::Error
                            ) {
                                results.push(LlmContent::ToolResult {
                                    call_id: call_id.clone(),
                                    name: tool.clone(),
                                    content: output
                                        .clone()
                                        .or_else(|| error.clone())
                                        .unwrap_or_default(),
                                    is_error: *status == rcode_schema::ToolStatus::Error,
                                });
                            }
                        }
                        _ => {}
                    }
                }
                if !content.is_empty() {
                    history.push(LlmMessage {
                        role: rcode_schema::llm::LlmRole::Assistant,
                        content,
                    });
                }
                if !results.is_empty() {
                    history.push(LlmMessage {
                        role: rcode_schema::llm::LlmRole::Tool,
                        content: results,
                    });
                }
            }
            Role::System => {
                // System content is compiled/controlled by the harness, never replayed.
            }
        }
    }
    history
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcode_schema::{MessageId, PartId, SessionId, ToolStatus};
    use serde_json::json;

    fn message(role: Role, seq: u64) -> Message {
        Message {
            id: MessageId::new(),
            session_id: SessionId::new(),
            role,
            seq,
            time_created: 0,
            time_updated: 0,
            model: None,
            agent: None,
        }
    }

    fn part(message: &Message, ordinal: u32, data: PartData) -> Part {
        Part {
            id: PartId::new(),
            message_id: message.id.clone(),
            session_id: message.session_id.clone(),
            ordinal,
            data,
            time_created: 0,
            time_updated: 0,
        }
    }

    #[test]
    fn user_text_and_assistant_tool_calls_are_converted() {
        let user = message(Role::User, 1);
        let assistant = message(Role::Assistant, 2);
        let parts = vec![
            part(
                &user,
                0,
                PartData::Text {
                    text: "do it".into(),
                },
            ),
            part(
                &assistant,
                0,
                PartData::Text {
                    text: "working".into(),
                },
            ),
            part(
                &assistant,
                1,
                PartData::Tool {
                    call_id: "call_1".into(),
                    tool: "read".into(),
                    status: ToolStatus::Completed,
                    input: json!({"path": "a.txt"}),
                    output: Some("data".into()),
                    title: None,
                    error: None,
                    time_start: None,
                    time_end: None,
                },
            ),
        ];
        let history = build_history(&[user, assistant], &parts);
        assert_eq!(history.len(), 3);
        assert_eq!(history[0].role, rcode_schema::llm::LlmRole::User);
        assert_eq!(history[1].content.len(), 2);
        assert_eq!(history[2].role, rcode_schema::llm::LlmRole::Tool);
        assert_eq!(history[2].content.len(), 1);
    }

    #[test]
    fn user_image_parts_become_image_content() {
        let user = message(Role::User, 1);
        let parts = vec![part(
            &user,
            0,
            PartData::File {
                path: "shot.png".into(),
                mime: Some("image/png".into()),
                url: Some("data:image/png;base64,aGVsbG8=".into()),
            },
        )];
        let history = build_history(&[user], &parts);
        assert_eq!(history.len(), 1);
        assert!(history[0].content.iter().any(|content| matches!(
            content,
            LlmContent::Image { mime, data } if mime == "image/png" && data == "aGVsbG8="
        )));
    }

    #[test]
    fn empty_messages_are_skipped() {
        let user = message(Role::User, 1);
        let parts = vec![part(&user, 0, PartData::Text { text: "  ".into() })];
        assert!(build_history(&[user], &parts).is_empty());
    }
}
