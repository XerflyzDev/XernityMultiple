use crate::roblox_api::{self, AuthenticatedUser};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAccount {
    pub id: String,
    pub user_id: u64,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub group: String,
    pub notes: String,
    pub cookie_encrypted: String,
    pub is_valid: bool,
    pub presence_type: Option<u32>,
    pub last_location: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountPublic {
    pub id: String,
    pub user_id: u64,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub group: String,
    pub notes: String,
    pub is_valid: bool,
    pub presence_type: Option<u32>,
    pub last_location: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used: Option<DateTime<Utc>>,
}

impl From<&StoredAccount> for AccountPublic {
    fn from(a: &StoredAccount) -> Self {
        Self {
            id: a.id.clone(),
            user_id: a.user_id,
            username: a.username.clone(),
            display_name: a.display_name.clone(),
            avatar_url: a.avatar_url.clone(),
            group: a.group.clone(),
            notes: a.notes.clone(),
            is_valid: a.is_valid,
            presence_type: a.presence_type,
            last_location: a.last_location.clone(),
            created_at: a.created_at,
            last_used: a.last_used,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePreset {
    pub id: String,
    pub name: String,
    pub place_id: String,
    pub job_id: Option<String>,
    pub private_server_link: Option<String>,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub multi_roblox_enabled: bool,
    pub auto_close_singleton_handles: bool,
    pub auto_tag_window_title: bool,
    pub auto_rejoin_enabled: bool,
    pub minimize_to_tray: bool,
    pub global_hotkeys_enabled: bool,
    pub preferred_monitor_index: usize,
    pub launch_delay_ms: u64,
    pub last_place_id: String,
    pub last_job_id: String,
    pub last_private_server_link: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            multi_roblox_enabled: true,
            auto_close_singleton_handles: true,
            auto_tag_window_title: true,
            auto_rejoin_enabled: false,
            minimize_to_tray: true,
            global_hotkeys_enabled: true,
            preferred_monitor_index: 0,
            launch_delay_ms: 4000,
            last_place_id: String::new(),
            last_job_id: String::new(),
            last_private_server_link: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppLockConfig {
    pub enabled: bool,
    pub salt: Option<String>,
    pub hash: Option<String>,
    pub iterations: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppDataStore {
    pub accounts: Vec<StoredAccount>,
    pub presets: Vec<GamePreset>,
    pub settings: AppSettings,
    pub app_lock: AppLockConfig,
}

impl AppDataStore {
    /// Inserts or updates a Roblox account by `user.id`.
    /// Returns `(AccountPublic, was_updated)`.
    pub fn upsert_account(
        &mut self,
        user: &AuthenticatedUser,
        encrypted_cookie: String,
        group: Option<&str>,
        notes: Option<&str>,
    ) -> (AccountPublic, bool) {
        let clean_avatar = roblox_api::sanitize_asset_url(user.avatar_url.clone());
        let clean_group = group
            .map(str::trim)
            .filter(|g| !g.is_empty())
            .map(str::to_string);
        let clean_notes = notes
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string);

        if let Some(existing) = self.accounts.iter_mut().find(|a| a.user_id == user.id) {
            existing.username = user.name.clone();
            existing.display_name = user.display_name.clone();
            existing.avatar_url = clean_avatar;
            existing.cookie_encrypted = encrypted_cookie;
            existing.is_valid = true;
            if let Some(g) = clean_group {
                existing.group = g;
            }
            if let Some(n) = clean_notes {
                existing.notes = n;
            }
            return (AccountPublic::from(&*existing), true);
        }

        let new_acc = StoredAccount {
            id: Uuid::new_v4().to_string(),
            user_id: user.id,
            username: user.name.clone(),
            display_name: user.display_name.clone(),
            avatar_url: clean_avatar,
            group: clean_group.unwrap_or_else(|| "Default".to_string()),
            notes: clean_notes.unwrap_or_default(),
            cookie_encrypted: encrypted_cookie,
            is_valid: true,
            presence_type: None,
            last_location: None,
            created_at: Utc::now(),
            last_used: None,
        };
        let pub_acc = AccountPublic::from(&new_acc);
        self.accounts.push(new_acc);
        (pub_acc, false)
    }
}

pub fn data_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("XernityMultiple");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn store_path() -> PathBuf {
    data_dir().join("store.json")
}

pub fn load_store() -> AppDataStore {
    let path = store_path();
    let bak_path = data_dir().join("store.json.bak");

    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            match serde_json::from_str::<AppDataStore>(&content) {
                Ok(parsed) => return parsed,
                Err(_) => {
                    // Preserve corrupt store file so user data is never silently overwritten
                    let ts = Utc::now().timestamp();
                    let corrupt_path = data_dir().join(format!("store.corrupt.{}.json", ts));
                    let _ = fs::copy(&path, &corrupt_path);
                }
            }
        }
    }

    // Fallback to last known good backup if available
    if bak_path.exists() {
        if let Ok(content) = fs::read_to_string(&bak_path) {
            if let Ok(parsed) = serde_json::from_str::<AppDataStore>(&content) {
                return parsed;
            }
        }
    }

    AppDataStore::default()
}

pub fn save_store(store: &AppDataStore) -> Result<(), String> {
    let dir = data_dir();
    let path = dir.join("store.json");
    let tmp_path = dir.join("store.json.tmp");
    let bak_path = dir.join("store.json.bak");

    let json = serde_json::to_string_pretty(store)
        .map_err(|e| format!("Failed to serialize store: {}", e))?;

    fs::write(&tmp_path, json).map_err(|e| format!("Failed to write temp store: {}", e))?;

    if path.exists() {
        let _ = fs::copy(&path, &bak_path);
    }

    fs::rename(&tmp_path, &path).map_err(|e| format!("Failed to replace store atomically: {}", e))
}
