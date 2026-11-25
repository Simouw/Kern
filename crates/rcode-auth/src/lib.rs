//! Provider authentication: credential storage (OS keyring or encrypted vault)
//! and the OpenCode Console device-flow client.
//!
//! Secrets never touch SQLite. Metadata lives in `credential`; the secret bundle
//! is stored in the OS keyring when available, otherwise in an Argon2id +
//! XChaCha20-Poly1305 vault with `0600` permissions.

pub mod console;
pub mod credential;
pub mod oauth;

pub use console::{
    ConsoleClient, ConsoleConfig, ConsoleError, DeviceCode, GoMeter, GoUsage, Org, PollOutcome,
    TokenSet, User,
};
pub use credential::{
    CredentialManager, CredentialRecord, FileVault, KeyringBackend, MemoryBackend, Secret,
    SecretBackend, StoredCredential,
};
