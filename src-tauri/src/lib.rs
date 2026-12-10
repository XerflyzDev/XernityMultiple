mod browser_login;
mod discord_rpc;
mod dpapi;
mod hotkeys;
mod multi_roblox;
mod roblox_api;
mod security;
mod storage;
mod watchdog;
mod window_manager;

use chrono::Utc;
use discord_rpc::{DiscordRpcConfig, DiscordRpcManager, DiscordRpcStatus};
use multi_roblox::{MultiRobloxEngine, MultiRobloxStatus};
use roblox_api::{PlaceInfo, ResolvedShareLink, ServerListPage};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use storage::{AccountPublic, AppDataStore, AppSettings, GamePreset, StoredAccount};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use uuid::Uuid;
use watchdog::WatchdogTracker;
use window_manager::{MonitorInfo, RobloxInstanceInfo};

pub struct AppState {
    pub store: Mutex<AppDataStore>,
    pub multi_engine: MultiRobloxEngine,
    pub watchdog: WatchdogTracker,
    pub discord_rpc: DiscordRpcManager,
    pub unlocked: AtomicBool,
}

impl AppState {
    pub fn sync_discord_presence(
        &self,
        active_clients: usize,
        guarded_clients: usize,
        total_accounts: usize,
        multi_roblox_on: bool,
    ) {
        self.discord_rpc.update_counts(
            active_clients,
            guarded_clients,
            total_accounts,
            multi_roblox_on,
        );
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchProgressEvent {
    pub account_id: String,
    pub username: String,
    pub index: usize,
    pub total: usize,
    pub status: String, // "launching" | "launched" | "error"
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub account_ids: Vec<String>,
    pub place_id: String,
    pub job_id: Option<String>,
    pub private_server_link: Option<String>,
    pub delay_ms: Option<u64>,
    pub auto_rejoin: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkImportResult {
    pub added: usize,
    pub updated: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLockStatus {
    pub enabled: bool,
    pub unlocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupAccountEntry {
    user_id: u64,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    group: String,
    notes: String,
    cookie_plain: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupPayload {
    exported_at: String,
    accounts: Vec<BackupAccountEntry>,
    presets: Vec<GamePreset>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupImportSummary {
    pub accounts_imported: usize,
    pub presets_imported: usize,
}

// ─── App Lock Commands ───────────────────────────────────────────────────────

#[tauri::command]
fn get_app_lock_status(state: State<'_, AppState>) -> AppLockStatus {
    let enabled = state.store.lock().unwrap().app_lock.enabled;
    let unlocked = if !enabled {
        true
    } else {
        state.unlocked.load(Ordering::Relaxed)
    };
    AppLockStatus { enabled, unlocked }
}

#[tauri::command]
fn unlock_app(password: String, state: State<'_, AppState>) -> Result<bool, String> {
    let store = state.store.lock().unwrap();
    if !store.app_lock.enabled {
        state.unlocked.store(true, Ordering::Relaxed);
        return Ok(true);
    }
    let (Some(salt), Some(hash)) = (&store.app_lock.salt, &store.app_lock.hash) else {
        state.unlocked.store(true, Ordering::Relaxed);
        return Ok(true);
    };
    if security::verify_password(&password, salt, hash) {
        state.unlocked.store(true, Ordering::Relaxed);
        Ok(true)
    } else {
        Err("Incorrect master password.".to_string())
    }
}

#[tauri::command]
fn lock_app_now(state: State<'_, AppState>) -> Result<(), String> {
    let enabled = state.store.lock().unwrap().app_lock.enabled;
    if !enabled {
        return Err("Set a Master Password in Settings first.".to_string());
    }
    state.unlocked.store(false, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn configure_app_lock(
    enable: bool,
    current_password: Option<String>,
    new_password: Option<String>,
    state: State<'_, AppState>,
) -> Result<AppLockStatus, String> {
    let mut store = state.store.lock().unwrap();

    // If lock is currently enabled, verify current_password before modifying or disabling
    if store.app_lock.enabled {
        let cur = current_password.unwrap_or_default();
        if let (Some(salt), Some(hash)) = (&store.app_lock.salt, &store.app_lock.hash) {
            if !security::verify_password(&cur, salt, hash) {
                return Err("Current master password is incorrect.".to_string());
            }
        }
    }

    if enable {
        let pwd = new_password.unwrap_or_default();
        if pwd.len() < 4 {
            return Err("Master password must be at least 4 characters.".to_string());
        }
        let (salt, hash) = security::hash_password(&pwd);
        store.app_lock.enabled = true;
        store.app_lock.salt = Some(salt);
        store.app_lock.hash = Some(hash);
        state.unlocked.store(true, Ordering::Relaxed);
    } else {
        store.app_lock.enabled = false;
        store.app_lock.salt = None;
        store.app_lock.hash = None;
        state.unlocked.store(true, Ordering::Relaxed);
    }

    storage::save_store(&store)?;
    Ok(AppLockStatus {
        enabled: store.app_lock.enabled,
        unlocked: true,
    })
}

// ─── Multi-Roblox Commands ───────────────────────────────────────────────────

#[tauri::command]
fn get_multi_roblox_status(state: State<'_, AppState>) -> MultiRobloxStatus {
    state.multi_engine.get_status()
}

#[tauri::command]
fn toggle_multi_roblox(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<MultiRobloxStatus, String> {
    let status = state.multi_engine.set_enabled(enabled);
    {
        let mut store = state.store.lock().unwrap();
        store.settings.multi_roblox_enabled = enabled;
        let _ = storage::save_store(&store);
    }
    Ok(status)
}

#[tauri::command]
fn sweep_singleton_handles(state: State<'_, AppState>) -> Result<usize, String> {
    state.multi_engine.sweep_singleton_handles()
}

// ─── Account Commands ────────────────────────────────────────────────────────

#[tauri::command]
fn list_accounts(state: State<'_, AppState>) -> Vec<AccountPublic> {
    let store = state.store.lock().unwrap();
    store.accounts.iter().map(AccountPublic::from).collect()
}

#[tauri::command]
async fn add_account_by_cookie(
    cookie: String,
    group: Option<String>,
    notes: Option<String>,
    state: State<'_, AppState>,
) -> Result<AccountPublic, String> {
    let clean = roblox_api::sanitize_cookie(&cookie);
    let user = roblox_api::validate_cookie(&clean).await?;
    let encrypted = dpapi::encrypt_string(&clean)?;

    let mut store = state.store.lock().unwrap();
    let grp = group
        .map(|g| g.trim().to_string())
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| "Default".to_string());
    let note_str = notes.unwrap_or_default().trim().to_string();

    if let Some(existing) = store.accounts.iter_mut().find(|a| a.user_id == user.id) {
        existing.username = user.name;
        existing.display_name = user.display_name;
        existing.avatar_url = user.avatar_url;
        existing.cookie_encrypted = encrypted;
        existing.is_valid = true;
        if !grp.is_empty() {
            existing.group = grp;
        }
        if !note_str.is_empty() {
            existing.notes = note_str;
        }
        let res = AccountPublic::from(&*existing);
        storage::save_store(&store)?;
        return Ok(res);
    }

    let acc = StoredAccount {
        id: Uuid::new_v4().to_string(),
        user_id: user.id,
        username: user.name,
        display_name: user.display_name,
        avatar_url: user.avatar_url,
        group: grp,
        notes: note_str,
        cookie_encrypted: encrypted,
        is_valid: true,
        presence_type: None,
        last_location: None,
        created_at: Utc::now(),
        last_used: None,
    };

    let res = AccountPublic::from(&acc);
    store.accounts.push(acc);
    storage::save_store(&store)?;
    Ok(res)
}

#[tauri::command]
async fn bulk_import_cookies(
    raw_text: String,
    group: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<BulkImportResult, String> {
    let grp = group
        .map(|g| g.trim().to_string())
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| "Default".to_string());

    let mut unique_cookies: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for line in raw_text.lines() {
        let cleaned = roblox_api::sanitize_cookie(line);
        if cleaned.len() >= 30 && seen.insert(cleaned.clone()) {
            unique_cookies.push(cleaned);
        }
    }

    if unique_cookies.is_empty() {
        return Err("No valid .ROBLOSECURITY cookies found in input.".to_string());
    }

    let total = unique_cookies.len();
    let mut added = 0usize;
    let mut updated = 0usize;
    let mut failed = 0usize;
    let mut errors: Vec<String> = Vec::new();

    for (idx, cookie) in unique_cookies.into_iter().enumerate() {
        let _ = app.emit(
            "bulk-import-progress",
            serde_json::json!({
                "index": idx + 1,
                "total": total,
                "added": added,
                "updated": updated,
                "failed": failed
            }),
        );

        match roblox_api::validate_cookie(&cookie).await {
            Ok(user) => match dpapi::encrypt_string(&cookie) {
                Ok(encrypted) => {
                    let mut store = state.store.lock().unwrap();
                    if let Some(existing) =
                        store.accounts.iter_mut().find(|a| a.user_id == user.id)
                    {
                        existing.username = user.name;
                        existing.display_name = user.display_name;
                        existing.avatar_url = user.avatar_url;
                        existing.cookie_encrypted = encrypted;
                        existing.is_valid = true;
                        existing.group = grp.clone();
                        updated += 1;
                    } else {
                        store.accounts.push(StoredAccount {
                            id: Uuid::new_v4().to_string(),
                            user_id: user.id,
                            username: user.name,
                            display_name: user.display_name,
                            avatar_url: user.avatar_url,
                            group: grp.clone(),
                            notes: String::new(),
                            cookie_encrypted: encrypted,
                            is_valid: true,
                            presence_type: None,
                            last_location: None,
                            created_at: Utc::now(),
                            last_used: None,
                        });
                        added += 1;
                    }
                    let _ = storage::save_store(&store);
                }
                Err(e) => {
                    failed += 1;
                    errors.push(format!("Line {}: {}", idx + 1, e));
                }
            },
            Err(e) => {
                failed += 1;
                errors.push(format!("Line {}: {}", idx + 1, e));
            }
        }
    }

    Ok(BulkImportResult {
        added,
        updated,
        failed,
        errors,
    })
}

#[tauri::command]
async fn open_browser_login(app: AppHandle, group: Option<String>) -> Result<(), String> {
    browser_login::open_roblox_login_window(app, group.unwrap_or_else(|| "Default".to_string()))
        .await
}

#[tauri::command]
fn update_account_meta(
    id: String,
    group: String,
    notes: String,
    state: State<'_, AppState>,
) -> Result<AccountPublic, String> {
    let mut store = state.store.lock().unwrap();
    let acc = store
        .accounts
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or_else(|| "Account not found".to_string())?;
    acc.group = if group.trim().is_empty() {
        "Default".to_string()
    } else {
        group.trim().to_string()
    };
    acc.notes = notes.trim().to_string();
    let res = AccountPublic::from(&*acc);
    storage::save_store(&store)?;
    Ok(res)
}

#[tauri::command]
fn remove_account(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    store.accounts.retain(|a| a.id != id);
    storage::save_store(&store)
}

#[tauri::command]
async fn refresh_accounts_status(state: State<'_, AppState>) -> Result<Vec<AccountPublic>, String> {
    let snapshot: Vec<(String, u64, String)> = {
        let store = state.store.lock().unwrap();
        store
            .accounts
            .iter()
            .map(|a| (a.id.clone(), a.user_id, a.cookie_encrypted.clone()))
            .collect()
    };

    let mut first_valid_cookie: Option<String> = None;
    let mut updates: Vec<(String, bool, Option<roblox_api::AuthenticatedUser>)> = Vec::new();

    for (id, _uid, enc) in &snapshot {
        match dpapi::decrypt_string(enc) {
            Ok(cookie) => match roblox_api::validate_cookie(&cookie).await {
                Ok(user) => {
                    if first_valid_cookie.is_none() {
                        first_valid_cookie = Some(cookie);
                    }
                    updates.push((id.clone(), true, Some(user)));
                }
                Err(_) => {
                    updates.push((id.clone(), false, None));
                }
            },
            Err(_) => updates.push((id.clone(), false, None)),
        }
    }

    let user_ids: Vec<u64> = snapshot.iter().map(|(_, uid, _)| *uid).collect();
    let presences = roblox_api::fetch_presences(&user_ids, first_valid_cookie.as_deref())
        .await
        .unwrap_or_default();

    let mut store = state.store.lock().unwrap();
    for (id, valid, maybe_user) in updates {
        if let Some(acc) = store.accounts.iter_mut().find(|a| a.id == id) {
            acc.is_valid = valid;
            if let Some(u) = maybe_user {
                acc.username = u.name;
                acc.display_name = u.display_name;
                if u.avatar_url.is_some() {
                    acc.avatar_url = u.avatar_url;
                }
            }
            if let Some(p) = presences.iter().find(|p| p.user_id == acc.user_id) {
                acc.presence_type = Some(p.user_presence_type);
                acc.last_location = p.last_location.clone();
            }
        }
    }

    let _ = storage::save_store(&store);
    Ok(store.accounts.iter().map(AccountPublic::from).collect())
}

// ─── Encrypted Backup / Restore ──────────────────────────────────────────────

#[tauri::command]
fn export_encrypted_backup(
    password: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let store = state.store.lock().unwrap();
    let mut entries = Vec::new();
    for acc in &store.accounts {
        let plain = dpapi::decrypt_string(&acc.cookie_encrypted)?;
        entries.push(BackupAccountEntry {
            user_id: acc.user_id,
            username: acc.username.clone(),
            display_name: acc.display_name.clone(),
            avatar_url: acc.avatar_url.clone(),
            group: acc.group.clone(),
            notes: acc.notes.clone(),
            cookie_plain: plain,
        });
    }

    let payload = BackupPayload {
        exported_at: Utc::now().to_rfc3339(),
        accounts: entries,
        presets: store.presets.clone(),
    };
    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    security::encrypt_vault(&json, &password)
}

#[tauri::command]
fn import_encrypted_backup(
    vault_json: String,
    password: String,
    state: State<'_, AppState>,
) -> Result<BackupImportSummary, String> {
    let plain_json = security::decrypt_vault(&vault_json, &password)?;
    let payload: BackupPayload = serde_json::from_str(&plain_json)
        .map_err(|e| format!("Backup payload parse error: {}", e))?;

    let mut store = state.store.lock().unwrap();
    let mut accounts_imported = 0usize;
    let mut presets_imported = 0usize;

    for entry in payload.accounts {
        let enc = dpapi::encrypt_string(&entry.cookie_plain)?;
        if let Some(existing) = store
            .accounts
            .iter_mut()
            .find(|a| a.user_id == entry.user_id)
        {
            existing.username = entry.username;
            existing.display_name = entry.display_name;
            existing.avatar_url = entry.avatar_url;
            existing.group = entry.group;
            existing.notes = entry.notes;
            existing.cookie_encrypted = enc;
            existing.is_valid = true;
        } else {
            store.accounts.push(StoredAccount {
                id: Uuid::new_v4().to_string(),
                user_id: entry.user_id,
                username: entry.username,
                display_name: entry.display_name,
                avatar_url: entry.avatar_url,
                group: entry.group,
                notes: entry.notes,
                cookie_encrypted: enc,
                is_valid: true,
                presence_type: None,
                last_location: None,
                created_at: Utc::now(),
                last_used: None,
            });
        }
        accounts_imported += 1;
    }

    for p in payload.presets {
        if !store
            .presets
            .iter()
            .any(|x| x.place_id == p.place_id && x.name == p.name)
        {
            store.presets.push(GamePreset {
                id: Uuid::new_v4().to_string(),
                ..p
            });
            presets_imported += 1;
        }
    }

    storage::save_store(&store)?;
    Ok(BackupImportSummary {
        accounts_imported,
        presets_imported,
    })
}

// ─── Discord Rich Presence Commands ──────────────────────────────────────────

#[tauri::command]
fn get_discord_rpc_config(state: State<'_, AppState>) -> DiscordRpcConfig {
    state.store.lock().unwrap().discord_rpc.clone()
}

#[tauri::command]
fn get_discord_rpc_status(state: State<'_, AppState>) -> DiscordRpcStatus {
    state.discord_rpc.get_status()
}

#[tauri::command]
fn save_discord_rpc_config(
    config: DiscordRpcConfig,
    state: State<'_, AppState>,
) -> Result<DiscordRpcStatus, String> {
    {
        let mut store = state.store.lock().unwrap();
        store.discord_rpc = config.clone();
        storage::save_store(&store)?;
    }
    state.discord_rpc.update_config(config);
    Ok(state.discord_rpc.get_status())
}

#[tauri::command]
fn reconnect_discord_rpc(state: State<'_, AppState>) -> DiscordRpcStatus {
    state.discord_rpc.force_reconnect();
    state.discord_rpc.get_status()
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err("Only https:// URLs are allowed.".to_string());
    }
    window_manager::open_roblox_uri(trimmed)
}

// ─── Launching & Game Metadata Commands ──────────────────────────────────────

#[tauri::command]
async fn fetch_place_info(
    place_id: String,
    state: State<'_, AppState>,
) -> Result<PlaceInfo, String> {
    let info = roblox_api::get_place_info(&place_id).await?;
    state
        .discord_rpc
        .set_current_game(Some(info.name.clone()), info.icon_url.clone());
    Ok(info)
}

#[tauri::command]
async fn fetch_public_servers(
    place_id: String,
    cursor: Option<String>,
) -> Result<ServerListPage, String> {
    roblox_api::get_public_servers(&place_id, cursor).await
}

#[tauri::command]
async fn resolve_share_link(
    url: String,
    state: State<'_, AppState>,
) -> Result<ResolvedShareLink, String> {
    let cookie = {
        let store = state.store.lock().unwrap();
        store
            .accounts
            .iter()
            .find(|a| a.is_valid)
            .or_else(|| store.accounts.first())
            .and_then(|a| dpapi::decrypt_string(&a.cookie_encrypted).ok())
            .ok_or_else(|| {
                "Add at least one signed-in account first to resolve Roblox share links.".to_string()
            })?
    };

    roblox_api::resolve_share_link(&url, &cookie).await
}

#[tauri::command]
async fn launch_accounts(
    req: LaunchRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<LaunchProgressEvent>, String> {
    if req.account_ids.is_empty() {
        return Err("Select at least one account to launch.".to_string());
    }

    let (auto_close, auto_tag, default_rejoin, default_delay, randomize_btid, multi_enabled) = {
        let mut store = state.store.lock().unwrap();
        store.settings.last_place_id = req.place_id.clone();
        store.settings.last_job_id = req.job_id.clone().unwrap_or_default();
        store.settings.last_private_server_link =
            req.private_server_link.clone().unwrap_or_default();
        let _ = storage::save_store(&store);
        (
            store.settings.auto_close_singleton_handles,
            store.settings.auto_tag_window_title,
            store.settings.auto_rejoin_enabled,
            store.settings.launch_delay_ms,
            store.settings.randomize_browser_tracker,
            store.settings.multi_roblox_enabled,
        )
    };

    if multi_enabled && !state.multi_engine.get_status().enabled {
        state.multi_engine.set_enabled(true);
    }

    let delay_ms = req.delay_ms.unwrap_or(default_delay);
    let enable_rejoin = req.auto_rejoin.unwrap_or(default_rejoin);

    // Gather selected account credentials
    let selected: Vec<(String, String, String)> = {
        let store = state.store.lock().unwrap();
        req.account_ids
            .iter()
            .filter_map(|id| {
                store
                    .accounts
                    .iter()
                    .find(|a| &a.id == id)
                    .map(|a| (a.id.clone(), a.username.clone(), a.cookie_encrypted.clone()))
            })
            .collect()
    };

    if selected.is_empty() {
        return Err("None of the selected accounts were found.".to_string());
    }

    // Resolve modern roblox.com/share?code=... links automatically if present
    let mut place_input = req.place_id.clone();
    let mut priv_input = req.private_server_link.clone();

    let share_candidate = priv_input
        .as_deref()
        .filter(|s| roblox_api::extract_share_code(s).is_some())
        .or_else(|| {
            if roblox_api::extract_share_code(&place_input).is_some() {
                Some(place_input.as_str())
            } else {
                None
            }
        })
        .map(|s| s.to_string());

    if let Some(share_url) = share_candidate {
        let first_cookie = dpapi::decrypt_string(&selected[0].2)?;
        let resolved = roblox_api::resolve_share_link(&share_url, &first_cookie).await?;
        place_input = resolved.place_id.clone();
        priv_input = resolved.link_code.or(resolved.access_code);
    }

    let target = roblox_api::parse_launch_target(
        &place_input,
        req.job_id.as_deref(),
        priv_input.as_deref(),
    )?;

    let total = selected.len();
    let mut results = Vec::new();

    for (idx, (acc_id, username, enc_cookie)) in selected.into_iter().enumerate() {
        if auto_close {
            let _ = state.multi_engine.sweep_singleton_handles();
        }

        let start_evt = LaunchProgressEvent {
            account_id: acc_id.clone(),
            username: username.clone(),
            index: idx + 1,
            total,
            status: "launching".to_string(),
            message: format!("Fetching auth ticket for @{}...", username),
        };
        let _ = app.emit("launch-progress", &start_evt);

        let pids_before: HashSet<u32> = window_manager::list_roblox_pids().into_iter().collect();

        let step_result: Result<(), String> = async {
            let cookie = dpapi::decrypt_string(&enc_cookie)?;
            let ticket = roblox_api::get_auth_ticket(&cookie).await?;
            let uri = roblox_api::build_roblox_launch_uri(&ticket, &target, randomize_btid);
            window_manager::open_roblox_uri(&uri)?;
            Ok(())
        }
        .await;

        let done_evt = match step_result {
            Ok(()) => {
                {
                    let mut store = state.store.lock().unwrap();
                    if let Some(a) = store.accounts.iter_mut().find(|a| a.id == acc_id) {
                        a.last_used = Some(Utc::now());
                        a.is_valid = true;
                    }
                    let _ = storage::save_store(&store);
                }

                // Attach PID tracker + Auto-Tag + Auto-Rejoin Watchdog
                watchdog::spawn_pid_attacher(
                    app.clone(),
                    pids_before,
                    acc_id.clone(),
                    username.clone(),
                    target.clone(),
                    enable_rejoin,
                    auto_tag,
                    0,
                );

                LaunchProgressEvent {
                    account_id: acc_id.clone(),
                    username: username.clone(),
                    index: idx + 1,
                    total,
                    status: "launched".to_string(),
                    message: format!("Launched @{} into Place {}", username, target.place_id),
                }
            }
            Err(err) => LaunchProgressEvent {
                account_id: acc_id.clone(),
                username: username.clone(),
                index: idx + 1,
                total,
                status: "error".to_string(),
                message: err,
            },
        };

        let _ = app.emit("launch-progress", &done_evt);
        results.push(done_evt);

        if idx + 1 < total && delay_ms > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
        }
    }

    Ok(results)
}

// ─── Presets & Settings Commands ─────────────────────────────────────────────

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.store.lock().unwrap().settings.clone()
}

#[tauri::command]
fn save_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let multi_enabled = settings.multi_roblox_enabled;
    state.multi_engine.set_enabled(multi_enabled);
    let mut store = state.store.lock().unwrap();
    store.settings = settings.clone();
    storage::save_store(&store)?;
    Ok(settings)
}

#[tauri::command]
fn list_presets(state: State<'_, AppState>) -> Vec<GamePreset> {
    state.store.lock().unwrap().presets.clone()
}

#[tauri::command]
fn save_preset(
    name: String,
    place_id: String,
    job_id: Option<String>,
    private_server_link: Option<String>,
    icon_url: Option<String>,
    state: State<'_, AppState>,
) -> Result<GamePreset, String> {
    let preset = GamePreset {
        id: Uuid::new_v4().to_string(),
        name: name.trim().to_string(),
        place_id: place_id.trim().to_string(),
        job_id: job_id.filter(|s| !s.trim().is_empty()),
        private_server_link: private_server_link.filter(|s| !s.trim().is_empty()),
        icon_url,
    };
    let mut store = state.store.lock().unwrap();
    store.presets.push(preset.clone());
    storage::save_store(&store)?;
    Ok(preset)
}

#[tauri::command]
fn remove_preset(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    store.presets.retain(|p| p.id != id);
    storage::save_store(&store)
}

// ─── Window, Monitor & Watchdog Commands ─────────────────────────────────────

#[tauri::command]
fn list_monitors() -> Vec<MonitorInfo> {
    window_manager::list_monitors()
}

#[tauri::command]
fn list_roblox_instances(state: State<'_, AppState>) -> Vec<RobloxInstanceInfo> {
    let mut instances = window_manager::list_roblox_instances();
    let mut guarded = 0usize;
    for inst in &mut instances {
        if let Some(sess) = state.watchdog.get_by_pid(inst.pid) {
            inst.account_id = Some(sess.account_id);
            inst.username = Some(sess.username);
            inst.auto_rejoin = sess.auto_rejoin;
            inst.relaunch_count = sess.relaunch_count;
            if sess.auto_rejoin {
                guarded += 1;
            }
        }
    }
    let total_accounts = state.store.lock().unwrap().accounts.len();
    let multi_on = state.multi_engine.get_status().enabled;
    state.sync_discord_presence(instances.len(), guarded, total_accounts, multi_on);
    instances
}

#[tauri::command]
fn set_instance_auto_rejoin(
    pid: u32,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    if state.watchdog.set_auto_rejoin_for_pid(pid, enabled) {
        Ok(enabled)
    } else {
        Err("Only Roblox clients launched via XernityMultiple can use Auto-Rejoin.".to_string())
    }
}

#[tauri::command]
fn focus_roblox_window(hwnd: usize) -> Result<(), String> {
    window_manager::focus_window(hwnd)
}

#[tauri::command]
fn minimize_roblox_window(hwnd: usize) -> Result<(), String> {
    window_manager::minimize_window(hwnd)
}

#[tauri::command]
fn rename_roblox_window(hwnd: usize, title: String) -> Result<(), String> {
    window_manager::set_window_title(hwnd, &title)
}

#[tauri::command]
fn close_roblox_instance(pid: u32, state: State<'_, AppState>) -> Result<(), String> {
    state.watchdog.mark_manually_closed(pid);
    window_manager::close_process(pid)
}

#[tauri::command]
fn close_all_roblox_instances(state: State<'_, AppState>) -> Result<usize, String> {
    state.watchdog.clear_all();
    window_manager::close_all_roblox()
}

#[tauri::command]
fn minimize_all_roblox_instances() -> Result<usize, String> {
    window_manager::minimize_all_roblox()
}

#[tauri::command]
fn arrange_roblox_windows(
    mode: String,
    custom_cols: Option<u32>,
    monitor_index: Option<usize>,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let mon_idx = monitor_index.unwrap_or_else(|| {
        state.store.lock().unwrap().settings.preferred_monitor_index
    });
    window_manager::arrange_windows(&mode, custom_cols.unwrap_or(0), mon_idx)
}

// ─── App Entrypoint & Tray Setup ─────────────────────────────────────────────

#[cfg(windows)]
fn focus_existing_app_instance() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    unsafe {
        if let Ok(h) = CreateMutexW(None, false, w!("XernityMultiple_SingleInstance_Mutex")) {
            if !h.is_invalid() && GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(hwnd) = FindWindowW(None, w!("XernityMultiple")) {
                    if !hwnd.is_invalid() {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                        let _ = ShowWindow(hwnd, SW_SHOW);
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
                return true;
            }
            // Intentionally keep mutex handle open for the process lifetime
            let _ = std::mem::ManuallyDrop::new(h);
        }
    }
    false
}

#[cfg(not(windows))]
fn focus_existing_app_instance() -> bool {
    false
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if focus_existing_app_instance() {
        return;
    }

    std::panic::set_hook(Box::new(|info| {
        let log_path = storage::data_dir().join("crash.log");
        let _ = std::fs::write(&log_path, format!("PANIC: {}\n", info));
    }));

    let loaded_store = storage::load_store();
    let multi_engine = MultiRobloxEngine::new();
    if loaded_store.settings.multi_roblox_enabled {
        multi_engine.set_enabled(true);
    }
    let starts_unlocked = !loaded_store.app_lock.enabled;
    let discord_rpc = DiscordRpcManager::new(loaded_store.discord_rpc.clone());

    let app_state = AppState {
        store: Mutex::new(loaded_store),
        multi_engine,
        watchdog: WatchdogTracker::new(),
        discord_rpc,
        unlocked: AtomicBool::new(starts_unlocked),
    };

    tauri::Builder::default()
        .manage(app_state)
        .setup(|app| {
            let handle = app.handle().clone();

            // Start Auto-Rejoin Watchdog & Global Hotkeys
            watchdog::start_watchdog_loop(handle.clone());
            hotkeys::start_global_hotkeys(handle.clone());

            // Setup Windows System Tray
            let show_item = MenuItem::with_id(app, "show", "Show XernityMultiple", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let grid_item = MenuItem::with_id(
                app,
                "arrange_grid",
                "Arrange Roblox (Auto Grid)",
                true,
                None::<&str>,
            )?;
            let min_item = MenuItem::with_id(
                app,
                "minimize_all",
                "Minimize All Roblox",
                true,
                None::<&str>,
            )?;
            let unlock_item = MenuItem::with_id(
                app,
                "unlock_handles",
                "Unlock Running Clients",
                true,
                None::<&str>,
            )?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit XernityMultiple", true, None::<&str>)?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &show_item,
                    &sep1,
                    &grid_item,
                    &min_item,
                    &unlock_item,
                    &sep2,
                    &quit_item,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .tooltip("XernityMultiple — Roblox Multi-Instance Manager")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.unminimize();
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "arrange_grid" => {
                        let mon_idx = app
                            .state::<AppState>()
                            .store
                            .lock()
                            .unwrap()
                            .settings
                            .preferred_monitor_index;
                        let _ = window_manager::arrange_windows("auto", 0, mon_idx);
                    }
                    "minimize_all" => {
                        let _ = window_manager::minimize_all_roblox();
                    }
                    "unlock_handles" => {
                        let _ = app
                            .state::<AppState>()
                            .multi_engine
                            .sweep_singleton_handles();
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.unminimize();
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let minimize_to_tray = window
                        .app_handle()
                        .state::<AppState>()
                        .store
                        .lock()
                        .unwrap()
                        .settings
                        .minimize_to_tray;
                    if minimize_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_lock_status,
            unlock_app,
            lock_app_now,
            configure_app_lock,
            get_multi_roblox_status,
            toggle_multi_roblox,
            sweep_singleton_handles,
            list_accounts,
            add_account_by_cookie,
            bulk_import_cookies,
            open_browser_login,
            update_account_meta,
            remove_account,
            refresh_accounts_status,
            export_encrypted_backup,
            import_encrypted_backup,
            get_discord_rpc_config,
            get_discord_rpc_status,
            save_discord_rpc_config,
            reconnect_discord_rpc,
            open_external_url,
            fetch_place_info,
            fetch_public_servers,
            resolve_share_link,
            launch_accounts,
            get_settings,
            save_settings,
            list_presets,
            save_preset,
            remove_preset,
            list_monitors,
            list_roblox_instances,
            set_instance_auto_rejoin,
            focus_roblox_window,
            minimize_roblox_window,
            rename_roblox_window,
            close_roblox_instance,
            close_all_roblox_instances,
            minimize_all_roblox_instances,
            arrange_roblox_windows,
        ])
        .run(tauri::generate_context!())
        .expect("error while running XernityMultiple");
}
