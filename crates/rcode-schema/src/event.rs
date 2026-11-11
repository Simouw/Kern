use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{EventId, Message, Part, PermissionAction, Session, SessionId};

/// Durable event envelope. `seq` is monotonic per aggregate (session).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: EventId,
    pub aggregate_id: String,
    pub seq: u64,
    #[serde(default)]
    pub created: i64,
    #[serde(flatten)]
    pub payload: EventPayload,
}

/// Events broadcast to clients and persisted for replay.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum EventPayload {
    #[serde(rename = "server.connected")]
    ServerConnected { version: String },
    #[serde(rename = "session.created")]
    SessionCreated { session: Session },
    #[serde(rename = "session.updated")]
    SessionUpdated { session: Session },
    #[serde(rename = "session.deleted")]
    SessionDeleted {
        #[serde(rename = "sessionID")]
        session_id: SessionId,
    },
    #[serde(rename = "session.status")]
    SessionStatus {
        #[serde(rename = "sessionID")]
        session_id: SessionId,
        status: String,
    },
    #[serde(rename = "session.error")]
    SessionError {
        #[serde(rename = "sessionID")]
        session_id: SessionId,
        name: String,
        message: String,
    },
    #[serde(rename = "message.created")]
    MessageCreated { message: Message },
    #[serde(rename = "message.updated")]
    MessageUpdated { message: Message },
    #[serde(rename = "part.created")]
    PartCreated { part: Part },
    #[serde(rename = "part.updated")]
    PartUpdated { part: Part },
    #[serde(rename = "permission.asked")]
    PermissionAsked {
        id: String,
        #[serde(rename = "sessionID")]
        session_id: SessionId,
        permission: String,
        pattern: String,
        title: String,
        #[serde(default)]
        metadata: Value,
    },
    #[serde(rename = "permission.replied")]
    PermissionReplied {
        id: String,
        #[serde(rename = "sessionID")]
        session_id: SessionId,
        reply: PermissionAction,
    },
    #[serde(rename = "session.idle")]
    SessionIdle {
        #[serde(rename = "sessionID")]
        session_id: SessionId,
    },
}

impl EventPayload {
    pub fn kind(&self) -> &'static str {
        match self {
            EventPayload::ServerConnected { .. } => "server.connected",
            EventPayload::SessionCreated { .. } => "session.created",
            EventPayload::SessionUpdated { .. } => "session.updated",
            EventPayload::SessionDeleted { .. } => "session.deleted",
            EventPayload::SessionStatus { .. } => "session.status",
            EventPayload::SessionError { .. } => "session.error",
            EventPayload::MessageCreated { .. } => "message.created",
            EventPayload::MessageUpdated { .. } => "message.updated",
            EventPayload::PartCreated { .. } => "part.created",
            EventPayload::PartUpdated { .. } => "part.updated",
            EventPayload::PermissionAsked { .. } => "permission.asked",
            EventPayload::PermissionReplied { .. } => "permission.replied",
            EventPayload::SessionIdle { .. } => "session.idle",
        }
    }

    pub fn session_id(&self) -> Option<&SessionId> {
        match self {
            EventPayload::SessionCreated { session } | EventPayload::SessionUpdated { session } => {
                Some(&session.id)
            }
            EventPayload::SessionDeleted { session_id }
            | EventPayload::SessionStatus { session_id, .. }
            | EventPayload::SessionError { session_id, .. }
            | EventPayload::PermissionAsked { session_id, .. }
            | EventPayload::PermissionReplied { session_id, .. }
            | EventPayload::SessionIdle { session_id } => Some(session_id),
            EventPayload::MessageCreated { message } | EventPayload::MessageUpdated { message } => {
                Some(&message.session_id)
            }
            EventPayload::PartCreated { part } | EventPayload::PartUpdated { part } => {
                Some(&part.session_id)
            }
            EventPayload::ServerConnected { .. } => None,
        }
    }

    /// Wire shape used by `/api/event`: `{ "type": "...", "properties": {...} }`.
    pub fn to_wire(&self) -> serde_json::Value {
        let mut value = serde_json::to_value(self).unwrap_or(serde_json::Value::Null);
        if let Some(object) = value.as_object_mut() {
            let kind = object.remove("type").unwrap_or(Value::Null);
            let mut out = serde_json::Map::new();
            out.insert("type".into(), kind);
            out.insert("properties".into(), Value::Object(object.clone()));
            return Value::Object(out);
        }
        value
    }
}
