use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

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
    pub default_grid_cols: u32,
    pub randomize_browser_tracker: bool,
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
            default_grid_cols: 0,
            randomize_browser_tracker: true,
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
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppDataStore {
    pub accounts: Vec<StoredAccount>,
    pub presets: Vec<GamePreset>,
    pub settings: AppSettings,
    pub app_lock: AppLockConfig,
    pub discord_rpc: crate::discord_rpc::DiscordRpcConfig,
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
    if !path.exists() {
        return AppDataStore::default();
    }
    let mut store: AppDataStore = match fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => AppDataStore::default(),
    };
    if store.discord_rpc.client_id.trim().is_empty() {
        store.discord_rpc.client_id = crate::discord_rpc::DEFAULT_DISCORD_CLIENT_ID.to_string();
    }
    store
}

pub fn save_store(store: &AppDataStore) -> Result<(), String> {
    let path = store_path();
    let json = serde_json::to_string_pretty(store)
        .map_err(|e| format!("Failed to serialize store: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write store: {}", e))
}
