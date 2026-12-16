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
    #[serde(skip)]
    pub presence_type: Option<u32>,
    #[serde(skip)]
    pub last_location: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used: Option<DateTime<Utc>>,
    #[serde(default)]
    pub assigned_place_id: Option<String>,
    #[serde(default)]
    pub assigned_job_id: Option<String>,
    #[serde(default)]
    pub assigned_private_server_link: Option<String>,
    #[serde(default)]
    pub finished: bool,
    #[serde(default)]
    pub is_banned: bool,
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
    #[serde(skip)]
    pub presence_type: Option<u32>,
    #[serde(skip)]
    pub last_location: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used: Option<DateTime<Utc>>,
    #[serde(default)]
    pub assigned_place_id: Option<String>,
    #[serde(default)]
    pub assigned_job_id: Option<String>,
    #[serde(default)]
    pub assigned_private_server_link: Option<String>,
    #[serde(default)]
    pub finished: bool,
    #[serde(default)]
    pub is_banned: bool,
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
            assigned_place_id: a.assigned_place_id.clone(),
            assigned_job_id: a.assigned_job_id.clone(),
            assigned_private_server_link: a.assigned_private_server_link.clone(),
            finished: a.finished,
            is_banned: a.is_banned,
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
#[serde(rename_all = "camelCase")]
pub struct RecentPlace {
    pub place_id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub last_job_id: Option<String>,
    pub last_private_server_link: Option<String>,
    pub pinned: bool,
    pub launch_count: u32,
    pub last_used: DateTime<Utc>,
}

fn default_true() -> bool {
    true
}

fn default_max_concurrent_accounts() -> usize {
    4
}

fn default_auto_minimize_delay_secs() -> u64 {
    60
}

fn default_ram_cleanup_interval_mins() -> u64 {
    10
}

fn default_window_width() -> i32 {
    800
}

fn default_window_height() -> i32 {
    450
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub multi_roblox_enabled: bool,
    pub auto_close_singleton_handles: bool,
    pub auto_tag_window_title: bool,
    pub auto_rejoin_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_rejoin_on_disconnect: bool,
    #[serde(default = "default_true")]
    pub auto_arrange_after_rejoin: bool,
    #[serde(default = "default_true")]
    pub rejoin_fallback_public: bool,
    pub minimize_to_tray: bool,
    pub global_hotkeys_enabled: bool,
    pub preferred_monitor_index: usize,
    pub launch_delay_ms: u64,
    pub last_place_id: String,
    pub last_job_id: String,
    pub last_private_server_link: String,
    #[serde(default = "default_max_concurrent_accounts")]
    pub max_concurrent_accounts: usize,
    #[serde(default)]
    pub auto_minimize_enabled: bool,
    #[serde(default = "default_auto_minimize_delay_secs")]
    pub auto_minimize_delay_secs: u64,
    #[serde(default = "default_true")]
    pub ram_cleanup_enabled: bool,
    #[serde(default = "default_ram_cleanup_interval_mins")]
    pub ram_cleanup_interval_mins: u64,
    #[serde(default)]
    pub ram_limit_mb: u32,
    #[serde(default)]
    pub auto_resize_enabled: bool,
    #[serde(default = "default_window_width")]
    pub window_width: i32,
    #[serde(default = "default_window_height")]
    pub window_height: i32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            multi_roblox_enabled: true,
            auto_close_singleton_handles: true,
            auto_tag_window_title: true,
            auto_rejoin_enabled: false,
            auto_rejoin_on_disconnect: true,
            auto_arrange_after_rejoin: true,
            rejoin_fallback_public: true,
            minimize_to_tray: true,
            global_hotkeys_enabled: true,
            preferred_monitor_index: 0,
            launch_delay_ms: 4000,
            last_place_id: String::new(),
            last_job_id: String::new(),
            last_private_server_link: String::new(),
            max_concurrent_accounts: 4,
            auto_minimize_enabled: false,
            auto_minimize_delay_secs: 60,
            ram_cleanup_enabled: true,
            ram_cleanup_interval_mins: 10,
            ram_limit_mb: 0,
            auto_resize_enabled: false,
            window_width: 800,
            window_height: 450,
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
    #[serde(default)]
    pub recent_places: Vec<RecentPlace>,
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
            assigned_place_id: None,
            assigned_job_id: None,
            assigned_private_server_link: None,
            finished: false,
            is_banned: false,
        };
        let pub_acc = AccountPublic::from(&new_acc);
        self.accounts.push(new_acc);
        (pub_acc, false)
    }

    pub fn sort_recent_places(&mut self) {
        self.recent_places
            .sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.last_used.cmp(&a.last_used)));
    }

    pub fn record_recent_place(
        &mut self,
        place_id: &str,
        name: Option<String>,
        icon_url: Option<String>,
        job_id: Option<String>,
        private_server_link: Option<String>,
        increment_launch: bool,
    ) {
        let pid = place_id.trim();
        if pid.is_empty() {
            return;
        }

        let clean_name = name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let clean_icon = roblox_api::sanitize_asset_url(icon_url);
        let clean_job_id = job_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let clean_priv = private_server_link
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let now = Utc::now();

        if let Some(existing) = self.recent_places.iter_mut().find(|r| r.place_id == pid) {
            if let Some(n) = clean_name {
                existing.name = n;
            }
            if let Some(icon) = clean_icon {
                existing.icon_url = Some(icon);
            }
            if increment_launch {
                existing.last_job_id = clean_job_id;
                existing.last_private_server_link = clean_priv;
                existing.launch_count = existing.launch_count.saturating_add(1);
            } else {
                if clean_job_id.is_some() {
                    existing.last_job_id = clean_job_id;
                }
                if clean_priv.is_some() {
                    existing.last_private_server_link = clean_priv;
                }
            }
            existing.last_used = now;
        } else {
            self.recent_places.push(RecentPlace {
                place_id: pid.to_string(),
                name: clean_name.unwrap_or_else(|| format!("Place {}", pid)),
                icon_url: clean_icon,
                last_job_id: clean_job_id,
                last_private_server_link: clean_priv,
                pinned: false,
                launch_count: if increment_launch { 1 } else { 0 },
                last_used: now,
            });
        }

        self.sort_recent_places();

        let mut non_pinned_seen = 0usize;
        self.recent_places.retain(|entry| {
            if entry.pinned {
                true
            } else {
                non_pinned_seen += 1;
                non_pinned_seen <= 30
            }
        });
    }

    /// Resets in-memory `InGame` presence (`Some(2)`) back to `Offline` (`Some(0)`)
    /// for a specific account when its tracked Roblox client exits or is closed.
    /// Returns `true` if the account's presence was modified.
    pub fn clear_ingame_presence(&mut self, account_id: &str) -> bool {
        if let Some(acc) = self.accounts.iter_mut().find(|a| a.id == account_id) {
            if acc.presence_type == Some(2) {
                acc.presence_type = Some(0);
                acc.last_location = None;
                return true;
            }
        }
        false
    }

    /// Resets in-memory `InGame` presence (`Some(2)`) back to `Offline` (`Some(0)`)
    /// across all accounts when all Roblox clients are terminated.
    /// Returns `true` if any account's presence was modified.
    pub fn clear_all_ingame_presence(&mut self) -> bool {
        let mut changed = false;
        for acc in &mut self.accounts {
            if acc.presence_type == Some(2) {
                acc.presence_type = Some(0);
                acc.last_location = None;
                changed = true;
            }
        }
        changed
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
