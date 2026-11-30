//! Agent loop, system prompt, history conversion, compaction and approvals.

pub mod compaction;
pub mod history;
pub mod prompt;
pub mod run;

pub use compaction::compact_history;
pub use history::build_history;
pub use prompt::system_prompt;
pub use run::{
    AgentEngine, AgentError, AllowAll, ApprovalRequest, Approver, DenyAll, ModelFactory,
    RunOptions, RunOutcome,
};
