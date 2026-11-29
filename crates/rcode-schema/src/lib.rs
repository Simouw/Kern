//! Serializable domain types shared by every R-Code crate.
//!
//! Contracts are ported from OpenCode v2 (`packages/schema`, `packages/protocol`)
//! but re-expressed idiomatically: snake_case in storage, camelCase on the wire.

pub mod config;
pub mod event;
pub mod llm;
pub mod message;
pub mod model;
pub mod permission;
pub mod project;
pub mod session;

pub use config::{Config, McpConfig, McpServerConfig, McpTimeout, PluginConfig};
pub use event::{Event, EventPayload};
pub use llm::{FinishReason, LlmEvent, LlmRequest, ProviderError};
pub use message::{Message, Part, PartData, Role, Tokens, ToolStatus, Usage};
pub use model::{
    ModelCatalog, ModelInfo, ModelLimit, ModelModalities, ModelVariant, Protocol, ProviderInfo,
};
pub use permission::{PermissionAction, PermissionRule, PermissionRules};
pub use project::{Project, StickyNote};
pub use session::{ModelRef, Session, SessionState};

/// Generates an opaque prefixed identifier (`ses_01H...`).
#[macro_export]
macro_rules! id_type {
    ($name:ident, $prefix:literal) => {
        #[derive(
            Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            #[doc = "Creates a new monotonically sortable identifier."]
            pub fn new() -> Self {
                Self(format!("{}{}", $prefix, ulid::Ulid::new()))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Validates and wraps an existing identifier (used by importers).
            pub fn parse(value: impl Into<String>) -> Option<Self> {
                let value = value.into();
                value.starts_with($prefix).then_some(Self(value))
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::IdError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::parse(value).ok_or_else(|| $crate::IdError(value.to_string()))
            }
        }
    };
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid identifier: {0}")]
pub struct IdError(pub String);

id_type!(SessionId, "ses_");
id_type!(MessageId, "msg_");
id_type!(PartId, "prt_");
id_type!(ProjectId, "prj_");
id_type!(EventId, "evt_");
id_type!(WorkspaceId, "wrk_");
id_type!(MissionId, "mis_");

/// Milliseconds since the Unix epoch, matching OpenCode's storage timestamps.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Current schema/protocol version written on new sessions.
pub const PROTOCOL_VERSION: &str = "2.2.7";
/// Version string announced by the HTTP API and used by the desktop shell.
pub const RCODE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_prefixed_and_sortable() {
        let a = SessionId::new();
        let b = SessionId::new();
        assert!(a.as_str().starts_with("ses_"));
        assert_eq!(a.as_str().len(), b.as_str().len());
        assert_eq!(a.as_str().parse::<SessionId>().expect("round trip"), a);
        assert!("bad".parse::<SessionId>().is_err());
    }
}
