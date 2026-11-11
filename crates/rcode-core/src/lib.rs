//! Configuration, permissions, event bus and agent registry.
//!
//! Nothing here ever reads `~/.config/opencode`; migration is the only code path
//! allowed to look at OpenCode data.

pub mod agents;
pub mod bus;
pub mod config;
pub mod paths;
pub mod permission;

pub use agents::{AgentInfo, AgentRegistry};
pub use bus::EventBus;
pub use config::{load_config, merge_config};
pub use paths::Paths;
pub use permission::{Decision, PermissionEngine};
