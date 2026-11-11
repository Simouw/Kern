use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use argon2::Argon2;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rcode_storage::{CredentialMeta, Store};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::console::{ConsoleClient, ConsoleError};

const MAGIC: &[u8; 6] = b"RCODE1";
const SALT: usize = 16;
const NONCE: usize = 24;
const KEY: usize = 32;

#[derive(Debug, thiserror::Error)]
pub enum CredentialError {
    #[error("credential storage: {0}")]
    Storage(#[from] rcode_storage::Error),
    #[error("credential io: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid credential bundle: {0}")]
    Invalid(String),
    #[error("vault is locked; set RCODE_VAULT_PASSPHRASE or unlock it first")]
    Locked,
    #[error("could not decrypt the vault (wrong passphrase or corrupted file)")]
    Decrypt,
    #[error("keyring error: {0}")]
    Keyring(String),
    #[error("credential not found: {0}")]
    NotFound(String),
    #[error("console: {0}")]
    Console(#[from] ConsoleError),
}

pub type Result<T> = std::result::Result<T, CredentialError>;

/// The secret half of a credential. Never serialized to SQLite and never logged.
#[derive(Clone, Serialize, Deserialize)]
pub struct Secret {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub org_id: Option<String>,
    #[serde(default)]
    pub org_name: Option<String>,
    #[serde(default)]
    pub server: Option<String>,
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Secret")
            .field("access_token", &"<redacted>")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "<redacted>"),
            )
            .field("expires_at", &self.expires_at)
            .field("org_id", &self.org_id)
            .field("server", &self.server)
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct CredentialRecord {
    pub id: String,
    pub integration_id: String,
    pub label: String,
    pub method_id: Option<String>,
    pub active: bool,
    pub secret: Secret,
}

#[derive(Clone, Debug)]
pub struct StoredCredential {
    pub meta: CredentialMeta,
    pub secret: Secret,
}

pub trait SecretBackend: Send + Sync {
    fn set(&self, key: &str, value: &str) -> Result<()>;
    fn get(&self, key: &str) -> Result<Option<String>>;
    fn delete(&self, key: &str) -> Result<()>;
}

/// In-memory backend for tests and ephemeral sessions.
#[derive(Default)]
pub struct MemoryBackend {
    values: RwLock<BTreeMap<String, String>>,
}

impl SecretBackend for MemoryBackend {
    fn set(&self, key: &str, value: &str) -> Result<()> {
        self.values
            .write()
            .map_err(|_| CredentialError::Invalid("lock poisoned".into()))?
            .insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .values
            .read()
            .map_err(|_| CredentialError::Invalid("lock poisoned".into()))?
            .get(key)
            .cloned())
    }

    fn delete(&self, key: &str) -> Result<()> {
        self.values
            .write()
            .map_err(|_| CredentialError::Invalid("lock poisoned".into()))?
            .remove(key);
        Ok(())
    }
}

/// OS keyring backend (Secret Service, Keychain, Credential Manager).
pub struct KeyringBackend {
    service: String,
}

impl KeyringBackend {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, key: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, key)
            .map_err(|error| CredentialError::Keyring(error.to_string()))
    }
}

impl Default for KeyringBackend {
    fn default() -> Self {
        Self::new("rcode")
    }
}

impl SecretBackend for KeyringBackend {
    fn set(&self, key: &str, value: &str) -> Result<()> {
        self.entry(key)?
            .set_password(value)
            .map_err(|error| CredentialError::Keyring(error.to_string()))
    }

    fn get(&self, key: &str) -> Result<Option<String>> {
        match self.entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(CredentialError::Keyring(error.to_string())),
        }
    }

    fn delete(&self, key: &str) -> Result<()> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(CredentialError::Keyring(error.to_string())),
        }
    }
}

/// Encrypted fallback vault.
///
/// File layout: `RCODE1` | salt(16) | nonce(24) | XChaCha20-Poly1305 ciphertext.
/// The key is derived with Argon2id from a passphrase that is never written to
/// disk. The file is always created with `0600` permissions.
pub struct FileVault {
    path: PathBuf,
    values: Mutex<BTreeMap<String, String>>,
    key: Zeroizing<[u8; KEY]>,
    salt: [u8; SALT],
}

impl FileVault {
    pub fn open(path: impl AsRef<Path>, passphrase: &str) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if !path.exists() {
            let mut salt = [0u8; SALT];
            rand::thread_rng().fill_bytes(&mut salt);
            let key = Zeroizing::new(derive_key(passphrase, &salt)?);
            return Ok(Self {
                path,
                values: Mutex::new(BTreeMap::new()),
                key,
                salt,
            });
        }
        let bytes = std::fs::read(&path)?;
        if bytes.len() < MAGIC.len() + SALT + NONCE || &bytes[..MAGIC.len()] != MAGIC {
            return Err(CredentialError::Invalid("vault header is invalid".into()));
        }
        let mut salt = [0u8; SALT];
        salt.copy_from_slice(&bytes[MAGIC.len()..MAGIC.len() + SALT]);
        let nonce = &bytes[MAGIC.len() + SALT..MAGIC.len() + SALT + NONCE];
        let ciphertext = &bytes[MAGIC.len() + SALT + NONCE..];
        let key = Zeroizing::new(derive_key(passphrase, &salt)?);
        let cipher = XChaCha20Poly1305::new(Key::from_slice(&key[..]));
        let plaintext = cipher
            .decrypt(XNonce::from_slice(nonce), ciphertext)
            .map_err(|_| CredentialError::Decrypt)?;
        let values: BTreeMap<String, String> = serde_json::from_slice(&plaintext)
            .map_err(|error| CredentialError::Invalid(error.to_string()))?;
        Ok(Self {
            path,
            values: Mutex::new(values),
            key,
            salt,
        })
    }

    fn flush(&self) -> Result<()> {
        let values = self
            .values
            .lock()
            .map_err(|_| CredentialError::Invalid("lock poisoned".into()))?;
        let plaintext = Zeroizing::new(
            serde_json::to_vec(&*values)
                .map_err(|error| CredentialError::Invalid(error.to_string()))?,
        );
        // Reuse the salt that the in-memory key was derived from.
        let salt = self.salt;
        let mut nonce_bytes = [0u8; NONCE];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let cipher = XChaCha20Poly1305::new(Key::from_slice(&self.key[..]));
        let ciphertext = cipher
            .encrypt(XNonce::from_slice(&nonce_bytes), plaintext.as_slice())
            .map_err(|_| CredentialError::Invalid("encryption failed".into()))?;
        let mut out = Vec::with_capacity(MAGIC.len() + SALT + NONCE + ciphertext.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&salt);
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);

        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, &out)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = std::fs::metadata(&tmp)?.permissions();
            permissions.set_mode(0o600);
            std::fs::set_permissions(&tmp, permissions)?;
        }
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<[u8; KEY]> {
    let mut key = [0u8; KEY];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|error| CredentialError::Invalid(format!("argon2: {error}")))?;
    Ok(key)
}

impl SecretBackend for FileVault {
    fn set(&self, key: &str, value: &str) -> Result<()> {
        self.values
            .lock()
            .map_err(|_| CredentialError::Invalid("lock poisoned".into()))?
            .insert(key.to_string(), value.to_string());
        self.flush()
    }

    fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .values
            .lock()
            .map_err(|_| CredentialError::Invalid("lock poisoned".into()))?
            .get(key)
            .cloned())
    }

    fn delete(&self, key: &str) -> Result<()> {
        self.values
            .lock()
            .map_err(|_| CredentialError::Invalid("lock poisoned".into()))?
            .remove(key);
        self.flush()
    }
}

/// Ties metadata (SQLite) to secrets (keyring or vault).
pub struct CredentialManager {
    store: Arc<Store>,
    backend: Arc<dyn SecretBackend>,
}

impl CredentialManager {
    pub fn new(store: Arc<Store>, backend: Arc<dyn SecretBackend>) -> Self {
        Self { store, backend }
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    pub fn save(&self, record: &CredentialRecord) -> Result<()> {
        let secret = serde_json::to_string(&record.secret)
            .map_err(|error| CredentialError::Invalid(error.to_string()))?;
        self.backend.set(&record.id, &secret)?;
        let metadata = serde_json::json!({
            "orgID": record.secret.org_id,
            "orgName": record.secret.org_name,
            "server": record.secret.server,
            "expiresAt": record.secret.expires_at,
        });
        self.store.put_credential_meta(&CredentialMeta {
            id: record.id.clone(),
            integration_id: record.integration_id.clone(),
            label: record.label.clone(),
            method_id: record.method_id.clone(),
            active: record.active,
            metadata,
        })?;
        Ok(())
    }

    pub fn load(&self, integration_id: &str) -> Result<Option<CredentialRecord>> {
        let metas = self.store.list_credential_meta()?;
        for meta in metas.into_iter().rev() {
            if meta.integration_id != integration_id || !meta.active {
                continue;
            }
            let Some(raw) = self.backend.get(&meta.id)? else {
                continue;
            };
            let secret: Secret = serde_json::from_str(&raw)
                .map_err(|error| CredentialError::Invalid(error.to_string()))?;
            return Ok(Some(CredentialRecord {
                id: meta.id,
                integration_id: meta.integration_id,
                label: meta.label,
                method_id: meta.method_id,
                active: meta.active,
                secret,
            }));
        }
        Ok(None)
    }

    pub fn update_secret(&self, id: &str, secret: Secret) -> Result<()> {
        let meta = self
            .store
            .list_credential_meta()?
            .into_iter()
            .find(|meta| meta.id == id)
            .ok_or_else(|| CredentialError::NotFound(id.to_string()))?;
        let record = CredentialRecord {
            id: meta.id,
            integration_id: meta.integration_id,
            label: meta.label,
            method_id: meta.method_id,
            active: meta.active,
            secret,
        };
        self.save(&record)
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        self.backend.delete(id)?;
        self.store.delete_credential_meta(id)?;
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<CredentialMeta>> {
        Ok(self.store.list_credential_meta()?)
    }

    /// Refreshes an OAuth credential when it is close to expiry. Rotation is
    /// persisted immediately, even if no request follows.
    pub async fn ensure_fresh(
        &self,
        integration_id: &str,
        client: &ConsoleClient,
        skew_ms: i64,
    ) -> Result<Option<CredentialRecord>> {
        let Some(mut record) = self.load(integration_id)? else {
            return Ok(None);
        };
        let expires_at = record.secret.expires_at.unwrap_or(i64::MAX);
        if expires_at - rcode_schema::now_ms() > skew_ms {
            return Ok(Some(record));
        }
        let Some(refresh) = record.secret.refresh_token.clone() else {
            return Ok(Some(record));
        };
        let token = client.refresh(&refresh).await?;
        record.secret.access_token = token.access_token;
        if token.refresh_token.is_some() {
            record.secret.refresh_token = token.refresh_token;
        }
        if token.expires_in > 0 {
            record.secret.expires_at =
                Some(rcode_schema::now_ms() + token.expires_in as i64 * 1000);
        }
        if let Some(org) = token.org_id {
            record.secret.org_id = Some(org);
        }
        self.save(&record)?;
        Ok(Some(record))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret() -> Secret {
        Secret {
            access_token: "tok-secret".into(),
            refresh_token: Some("ref-secret".into()),
            expires_at: None,
            org_id: Some("org_1".into()),
            org_name: Some("Workspace".into()),
            server: Some("https://opencode.ai/console".into()),
        }
    }

    #[test]
    fn manager_round_trips_metadata_and_secret() {
        let store = Arc::new(Store::open_memory().expect("store"));
        let manager = CredentialManager::new(store, Arc::new(MemoryBackend::default()));
        let record = CredentialRecord {
            id: "cred_1".into(),
            integration_id: "opencode".into(),
            label: "me@example.com".into(),
            method_id: Some("device".into()),
            active: true,
            secret: secret(),
        };
        manager.save(&record).expect("save");
        let loaded = manager.load("opencode").expect("load").expect("some");
        assert_eq!(loaded.secret.access_token, "tok-secret");
        assert_eq!(loaded.secret.org_id.as_deref(), Some("org_1"));
        assert_eq!(manager.list().expect("list").len(), 1);
        // Metadata never contains the token.
        let meta = &manager.list().expect("list")[0];
        assert!(!meta.metadata.to_string().contains("access"));
        assert!(!format!("{:?}", loaded.secret).contains("tok-secret"));
        manager.remove("cred_1").expect("remove");
        assert!(manager.load("opencode").expect("load").is_none());
    }

    #[test]
    fn encrypted_vault_round_trips_and_rejects_wrong_passphrase() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("vault.bin");
        {
            let vault = FileVault::open(&path, "correct horse").expect("open");
            vault
                .set("opencode", r#"{"access_token":"a"}"#)
                .expect("set");
            assert_eq!(
                vault.get("opencode").expect("get").as_deref(),
                Some(r#"{"access_token":"a"}"#)
            );
        }
        let bytes = std::fs::read(&path).expect("read");
        assert!(!String::from_utf8_lossy(&bytes).contains("access_token"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).expect("meta").permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(FileVault::open(&path, "wrong").is_err());
        let reopened = FileVault::open(&path, "correct horse").expect("reopen");
        assert_eq!(
            reopened.get("opencode").expect("get").as_deref(),
            Some(r#"{"access_token":"a"}"#)
        );
    }
}
