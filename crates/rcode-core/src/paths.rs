use std::path::PathBuf;

/// Resolved local directories. Honors XDG variables and never writes outside them.
#[derive(Clone, Debug)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl Paths {
    pub fn discover() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let config_root = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        let data_root = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        let cache_root = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"));
        Self {
            config: config_root.join("rcode"),
            data: data_root.join("rcode"),
            cache: cache_root.join("rcode"),
        }
    }

    pub fn database(&self) -> PathBuf {
        self.data.join("rcode.db")
    }

    pub fn vault(&self) -> PathBuf {
        self.config.join("vault.bin")
    }

    pub fn workspaces(&self) -> PathBuf {
        self.cache.join("workspaces")
    }

    pub fn global_config(&self) -> PathBuf {
        self.config.join("config.json")
    }

    /// Creates the directories R-Code owns. Permissions are tightened to 0700.
    pub fn ensure(&self) -> std::io::Result<()> {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;
        for directory in [&self.config, &self.data, &self.cache] {
            std::fs::create_dir_all(directory)?;
            #[cfg(unix)]
            {
                let mut permissions = std::fs::metadata(directory)?.permissions();
                permissions.set_mode(0o700);
                std::fs::set_permissions(directory, permissions)?;
            }
        }
        Ok(())
    }
}
