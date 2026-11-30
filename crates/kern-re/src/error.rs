//! Error type for the Kern reverse-engineering engine.

use std::io;

#[derive(Debug, thiserror::Error)]
pub enum ReError {
    #[error("target not found: {0}")]
    NotFound(String),

    #[error("blocked by Clean Room mode: {0} inspects internal implementation details; switch to Deep mode to allow it")]
    CleanRoomBlocked(String),

    #[error("invalid argument: {0}")]
    InvalidInput(String),

    #[error("security policy rejected path or URL: {0}")]
    Security(String),

    #[error("unknown conflict: {0}")]
    Conflict(String),

    #[error("operation cancelled")]
    Cancelled,

    #[error("format error: {0}")]
    Format(#[from] craft_anything_formats::FormatError),

    #[error("disassembly error: {0}")]
    Disasm(#[from] craft_anything_disasm::DisasmError),

    #[error("evidence error: {0}")]
    Evidence(#[from] craft_anything_evidence::ToolError),

    #[error("io error: {0}")]
    Io(#[from] io::Error),
}

pub type ReResult<T> = Result<T, ReError>;
