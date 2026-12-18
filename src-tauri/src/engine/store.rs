//! Local persistence: the bot token in the OS keychain (Windows Credential
//! Manager), everything else as JSON files in the app data folder.

use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};

const SERVICE: &str = "com.wzxlabs.discordpilot";
const ACCOUNT: &str = "discord-bot-token";

pub fn token_get() -> Option<String> {
    keyring::Entry::new(SERVICE, ACCOUNT).ok()?.get_password().ok()
}

pub fn token_set(token: &str) -> Result<(), String> {
    keyring::Entry::new(SERVICE, ACCOUNT)
        .and_then(|e| e.set_password(token))
        .map_err(|e| format!("Could not save the token in the Windows vault: {e}"))
}

pub fn token_clear() {
    if let Ok(e) = keyring::Entry::new(SERVICE, ACCOUNT) {
        let _ = e.delete_credential();
    }
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save<T: Serialize>(path: &Path, value: &T) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    if let Ok(bytes) = serde_json::to_vec(value) {
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

#[derive(Clone)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn config(&self) -> PathBuf {
        self.root.join("config.json")
    }
    pub fn guild_dir(&self, guild: u64) -> PathBuf {
        self.root.join("guilds").join(guild.to_string())
    }
    pub fn stats(&self, guild: u64) -> PathBuf {
        self.guild_dir(guild).join("stats.json")
    }
    pub fn plans(&self, guild: u64) -> PathBuf {
        self.guild_dir(guild).join("plans.json")
    }
    pub fn log(&self, guild: u64) -> PathBuf {
        self.guild_dir(guild).join("log.json")
    }
    pub fn progress(&self, guild: u64) -> PathBuf {
        self.guild_dir(guild).join("progress.json")
    }
    pub fn guard(&self, guild: u64) -> PathBuf {
        self.guild_dir(guild).join("guard.json")
    }
    pub fn snapshots(&self, guild: u64) -> PathBuf {
        self.guild_dir(guild).join("snapshots")
    }
}

#[derive(Serialize, serde::Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub guild_id: Option<u64>,
    pub connected_at: Option<String>,
    pub mcp_token: Option<String>,
}
