mod activity_log;
mod browser_login;
mod discord_rpc;
mod dpapi;
mod hotkeys;
mod multi_roblox;
mod queue_runner;
mod roblox_api;
mod roblox_logs;
mod security;
mod storage;
mod updater;
mod watchdog;
mod window_manager;

use activity_log::{ActivityLogger, LogEntry};
use chrono::Utc;
use discord_rpc::{DiscordRpcManager, DiscordRpcStatus};
use multi_roblox::{MultiRobloxEngine, MultiRobloxStatus};
use queue_runner::{AutoCloseStatus, QueueManager, QueueStartRequest, QueueStatus};
use roblox_api::{ApiError, PlaceInfo, ReleaseUpdateInfo, ResolvedShareLink, ServerListPage};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use storage::{AccountPublic, AppDataStore, AppSettings, GamePreset, RecentPlace, StoredAccount};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use updater::UpdateCheckResult;
use uuid::Uuid;
use watchdog::{WatchdogSummary, WatchdogTracker};
use window_manager::{MemoryTrimResult, MonitorInfo, RobloxInstallStatus, RobloxInstanceInfo};
use zeroize::Zeroizing;

#[derive(Default)]
pub struct UnlockRateLimit {
    failed_attempts: u32,
    locked_until: Option<Instant>,
}

pub struct AppState {
    pub store: Mutex<AppDataStore>,
    pub multi_engine: MultiRobloxEngine,
    pub watchdog: WatchdogTracker,
    pub queue: QueueManager,
    pub discord_rpc: DiscordRpcManager,
    pub activity_log: ActivityLogger,
    pub unlocked: AtomicBool,
    pub update_required: AtomicBool,
    pub launch_cancel: AtomicBool,
    pub unlock_guard: Mutex<UnlockRateLimit>,
}

impl AppState {
    pub fn is_unlocked(&self) -> bool {
        self.unlocked.load(Ordering::Acquire)
    }

    pub fn sync_discord_presence(
        &self,
        active_clients: usize,
        guarded_clients: usize,
        multi_roblox_on: bool,
    ) {
        self.discord_rpc
            .update_counts(active_clients, guarded_clients, multi_roblox_on);
    }

    /// Clears leftover in-memory `InGame` presence for `account_id` if no other
    /// tracked PID belongs to that account, and notifies the frontend when changed.
    pub fn clear_account_ingame_presence_if_untracked(
        &self,
        app: Option<&AppHandle>,
        account_id: &str,
    ) -> bool {
        if self.watchdog.find_pid_by_account_id(account_id).is_some() {
            return false;
        }
        let updated = {
            let mut store = self.store.lock().unwrap();
            if store.clear_ingame_presence(account_id) {
                Some(store.accounts.iter().map(AccountPublic::from).collect::<Vec<_>>())
            } else {
                None
            }
        };
        if let Some(accounts) = updated {
            if let Some(handle) = app {
                let _ = handle.emit("accounts-updated", &accounts);
            }
            return true;
        }
        false
    }

    /// Clears leftover in-memory `InGame` presence across all accounts after
    /// closing all Roblox clients, and notifies the frontend when changed.
    pub fn clear_all_ingame_presence_and_emit(&self, app: Option<&AppHandle>) {
        let updated = {
            let mut store = self.store.lock().unwrap();
            if store.clear_all_ingame_presence() {
                Some(store.accounts.iter().map(AccountPublic::from).collect::<Vec<_>>())
            } else {
                None
            }
        };
        if let Some(accounts) = updated {
            if let Some(handle) = app {
                let _ = handle.emit("accounts-updated", &accounts);
            }
        }
    }
}

fn require_unlocked(state: &State<'_, AppState>) -> Result<(), String> {
    if !state.is_unlocked() {
        return Err("Application is locked. Unlock with your master password first.".to_string());
    }
    Ok(())
}

fn require_not_outdated(state: &State<'_, AppState>) -> Result<(), String> {
    if state.update_required.load(Ordering::Acquire) {
        return Err(
            "A required update is available. Please update XernityMultiple to continue.".to_string(),
        );
    }
    Ok(())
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
    pub smart_server: Option<bool>,
    pub use_per_account_targets: Option<bool>,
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

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupAccountEntry {
    user_id: u64,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    group: String,
    notes: String,
    cookie_plain: String,
    #[serde(default)]
    assigned_place_id: Option<String>,
    #[serde(default)]
    assigned_job_id: Option<String>,
    #[serde(default)]
    assigned_private_server_link: Option<String>,
    #[serde(default)]
    finished: bool,
}

impl fmt::Debug for BackupAccountEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BackupAccountEntry")
            .field("user_id", &self.user_id)
            .field("username", &self.username)
            .field("display_name", &self.display_name)
            .field("avatar_url", &self.avatar_url)
            .field("group", &self.group)
            .field("notes", &self.notes)
            .field("cookie_plain", &"[REDACTED]")
            .finish()
    }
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

// ─── App Version & Lock Commands ─────────────────────────────────────────────

#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
fn get_app_lock_status(state: State<'_, AppState>) -> AppLockStatus {
    let enabled = state.store.lock().unwrap().app_lock.enabled;
    let unlocked = if !enabled {
        true
    } else {
        state.is_unlocked()
    };
    AppLockStatus { enabled, unlocked }
}

#[tauri::command]
async fn unlock_app(password: String, state: State<'_, AppState>) -> Result<bool, String> {
    // Enforce brute-force lockout backoff
    {
        let guard = state.unlock_guard.lock().unwrap();
        if let Some(until) = guard.locked_until {
            let now = Instant::now();
            if now < until {
                let remaining = (until - now).as_secs().max(1);
                return Err(format!(
                    "Too many failed attempts. Please wait {}s before trying again.",
                    remaining
                ));
            }
        }
    }

    let lock_cfg = {
        let store = state.store.lock().unwrap();
        store.app_lock.clone()
    };

    if !lock_cfg.enabled {
        let mut guard = state.unlock_guard.lock().unwrap();
        guard.failed_attempts = 0;
        guard.locked_until = None;
        state.unlocked.store(true, Ordering::Release);
        return Ok(true);
    }

    let (Some(salt), Some(hash)) = (lock_cfg.salt, lock_cfg.hash) else {
        let mut guard = state.unlock_guard.lock().unwrap();
        guard.failed_attempts = 0;
        guard.locked_until = None;
        state.unlocked.store(true, Ordering::Release);
        return Ok(true);
    };

    let pwd = Zeroizing::new(password);
    let iterations = lock_cfg.iterations;
    let verified = tokio::task::spawn_blocking(move || {
        security::verify_password(&pwd, &salt, &hash, iterations)
    })
    .await
    .map_err(|_| "Password verification task failed.".to_string())?;

    if verified {
        let mut guard = state.unlock_guard.lock().unwrap();
        guard.failed_attempts = 0;
        guard.locked_until = None;
        state.unlocked.store(true, Ordering::Release);
        Ok(true)
    } else {
        let mut guard = state.unlock_guard.lock().unwrap();
        guard.failed_attempts = guard.failed_attempts.saturating_add(1);
        if guard.failed_attempts >= 5 {
            let exp = (guard.failed_attempts - 5).min(5);
            let lockout_secs = (15u64 << exp).min(300);
            guard.locked_until = Some(Instant::now() + Duration::from_secs(lockout_secs));
            Err(format!(
                "Incorrect master password. Locked out for {}s.",
                lockout_secs
            ))
        } else {
            Err("Incorrect master password.".to_string())
        }
    }
}

#[tauri::command]
fn lock_app_now(state: State<'_, AppState>) -> Result<(), String> {
    require_unlocked(&state)?;
    let enabled = state.store.lock().unwrap().app_lock.enabled;
    if !enabled {
        return Err("Set a Master Password in Settings first.".to_string());
    }
    state.unlocked.store(false, Ordering::Release);
    Ok(())
}

#[tauri::command]
async fn configure_app_lock(
    enable: bool,
    current_password: Option<String>,
    new_password: Option<String>,
    state: State<'_, AppState>,
) -> Result<AppLockStatus, String> {
    require_unlocked(&state)?;

    let existing_cfg = {
        let store = state.store.lock().unwrap();
        store.app_lock.clone()
    };

    // If lock is currently enabled, verify current_password off the UI thread before modifying or disabling
    if existing_cfg.enabled {
        if let (Some(salt), Some(hash)) = (existing_cfg.salt, existing_cfg.hash) {
            let cur = Zeroizing::new(current_password.unwrap_or_default());
            let iterations = existing_cfg.iterations;
            let ok = tokio::task::spawn_blocking(move || {
                security::verify_password(&cur, &salt, &hash, iterations)
            })
            .await
            .map_err(|_| "Password verification task failed.".to_string())?;
            if !ok {
                return Err("Current master password is incorrect.".to_string());
            }
        }
    }

    let hashed_pair = if enable {
        let pwd = Zeroizing::new(new_password.unwrap_or_default());
        if pwd.chars().count() < security::MIN_PASSWORD_LEN {
            return Err(format!(
                "Master password must be at least {} characters.",
                security::MIN_PASSWORD_LEN
            ));
        }
        let pair = tokio::task::spawn_blocking(move || security::hash_password(&pwd))
            .await
            .map_err(|_| "Password hashing task failed.".to_string())??;
        Some(pair)
    } else {
        None
    };

    let mut store = state.store.lock().unwrap();
    if let Some((salt, hash)) = hashed_pair {
        store.app_lock.enabled = true;
        store.app_lock.salt = Some(salt);
        store.app_lock.hash = Some(hash);
        store.app_lock.iterations = Some(security::PBKDF2_ITERS);
        state.unlocked.store(true, Ordering::Release);
    } else {
        store.app_lock.enabled = false;
        store.app_lock.salt = None;
        store.app_lock.hash = None;
        store.app_lock.iterations = None;
        state.unlocked.store(true, Ordering::Release);
    }

    storage::save_store(&store)?;
    Ok(AppLockStatus {
        enabled: store.app_lock.enabled,
        unlocked: true,
    })
}

// ─── Multi-Roblox Commands ───────────────────────────────────────────────────

#[tauri::command]
fn get_multi_roblox_status(state: State<'_, AppState>) -> Result<MultiRobloxStatus, String> {
    require_unlocked(&state)?;
    Ok(state.multi_engine.refresh_status())
}

#[tauri::command]
fn toggle_multi_roblox(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MultiRobloxStatus, String> {
    require_unlocked(&state)?;
    let status = state.multi_engine.set_enabled(enabled);
    {
        let mut store = state.store.lock().unwrap();
        store.settings.multi_roblox_enabled = enabled;
        let _ = storage::save_store(&store);
    }
    state.activity_log.record(
        Some(&app),
        "info",
        "system",
        None,
        None,
        if enabled {
            "Multi-Roblox enabled"
        } else {
            "Multi-Roblox disabled"
        },
    );
    Ok(status)
}

#[tauri::command]
fn sweep_singleton_handles(state: State<'_, AppState>) -> Result<usize, String> {
    require_unlocked(&state)?;
    state.multi_engine.sweep_singleton_handles()
}

// ─── Pre-Flight & Update Checker Commands ────────────────────────────────────

#[tauri::command]
fn check_roblox_install(state: State<'_, AppState>) -> Result<RobloxInstallStatus, String> {
    require_unlocked(&state)?;
    Ok(window_manager::check_roblox_install())
}

#[tauri::command]
async fn check_update_policy(state: State<'_, AppState>) -> Result<UpdateCheckResult, String> {
    let res = updater::check_update_policy().await?;
    state
        .update_required
        .store(res.force_update, Ordering::Release);
    Ok(res)
}

#[tauri::command]
async fn install_app_update(
    app: AppHandle,
    state: State<'_, AppState>,
    download_url: String,
    checksum_url: String,
) -> Result<(), String> {
    if !state.update_required.load(Ordering::Acquire) {
        require_unlocked(&state)?;
    }
    updater::install_update(app, download_url, checksum_url).await
}

#[tauri::command]
async fn check_latest_release(state: State<'_, AppState>) -> Result<ReleaseUpdateInfo, String> {
    require_unlocked(&state)?;
    let policy = updater::check_update_policy().await?;
    state
        .update_required
        .store(policy.force_update, Ordering::Release);
    Ok(ReleaseUpdateInfo {
        current_version: policy.current_version,
        latest_version: policy.latest_version,
        has_update: policy.has_update,
        release_url: policy.release_url,
    })
}

#[tauri::command]
fn cancel_batch_launch(state: State<'_, AppState>) -> Result<(), String> {
    require_unlocked(&state)?;
    state.launch_cancel.store(true, Ordering::SeqCst);
    Ok(())
}

// ─── Account Commands ────────────────────────────────────────────────────────

#[tauri::command]
fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountPublic>, String> {
    require_unlocked(&state)?;
    let store = state.store.lock().unwrap();
    Ok(store.accounts.iter().map(AccountPublic::from).collect())
}

#[tauri::command]
async fn add_account_by_cookie(
    cookie: String,
    group: Option<String>,
    notes: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AccountPublic, String> {
    require_unlocked(&state)?;
    require_not_outdated(&state)?;
    let clean = Zeroizing::new(roblox_api::sanitize_cookie(&cookie));
    let user = roblox_api::validate_cookie(&clean)
        .await
        .map_err(ApiError::into_message)?;
    let encrypted = dpapi::encrypt_string(&clean)?;
    drop(clean);

    let (res, was_updated) = {
        let mut store = state.store.lock().unwrap();
        let out = store.upsert_account(&user, encrypted, group.as_deref(), notes.as_deref());
        storage::save_store(&store)?;
        out
    };

    state.activity_log.record(
        Some(&app),
        "success",
        "account",
        Some(res.username.clone()),
        None,
        if was_updated {
            format!("Updated @{} via cookie", res.username)
        } else {
            format!("Added @{} via cookie", res.username)
        },
    );

    Ok(res)
}

#[tauri::command]
async fn bulk_import_cookies(
    raw_text: String,
    group: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<BulkImportResult, String> {
    require_unlocked(&state)?;
    require_not_outdated(&state)?;
    let grp = group
        .map(|g| g.trim().to_string())
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| "Default".to_string());

    let mut unique_cookies: Vec<Zeroizing<String>> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for line in raw_text.lines() {
        let cleaned = roblox_api::sanitize_cookie(line);
        if cleaned.len() >= 30 && seen.insert(cleaned.clone()) {
            unique_cookies.push(Zeroizing::new(cleaned));
        }
    }
    drop(seen);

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
                    drop(cookie);
                    let mut store = state.store.lock().unwrap();
                    let (_, was_updated) =
                        store.upsert_account(&user, encrypted, Some(&grp), None);
                    if was_updated {
                        updated += 1;
                    } else {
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

    state.activity_log.record(
        Some(&app),
        if failed == 0 { "success" } else { "warn" },
        "account",
        None,
        None,
        format!(
            "Bulk cookie import: +{} added, {} updated, {} failed",
            added, updated, failed
        ),
    );

    Ok(BulkImportResult {
        added,
        updated,
        failed,
        errors,
    })
}

#[tauri::command]
async fn open_browser_login(
    app: AppHandle,
    group: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    require_unlocked(&state)?;
    require_not_outdated(&state)?;
    browser_login::open_roblox_login_window(app, group.unwrap_or_else(|| "Default".to_string()))
        .await
}

#[tauri::command]
fn update_account_meta(
    id: String,
    group: String,
    notes: String,
    assigned_place_id: Option<String>,
    assigned_job_id: Option<String>,
    assigned_private_server_link: Option<String>,
    state: State<'_, AppState>,
) -> Result<AccountPublic, String> {
    require_unlocked(&state)?;
    require_not_outdated(&state)?;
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
    acc.assigned_place_id = assigned_place_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    acc.assigned_job_id = assigned_job_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    acc.assigned_private_server_link = assigned_private_server_link
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let res = AccountPublic::from(&*acc);
    storage::save_store(&store)?;
    Ok(res)
}

#[tauri::command]
fn set_account_finished(
    id: String,
    finished: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AccountPublic, String> {
    require_unlocked(&state)?;
    let mut res = {
        let mut store = state.store.lock().unwrap();
        let acc = store
            .accounts
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| "Account not found".to_string())?;
        acc.finished = finished;
        let out = AccountPublic::from(&*acc);
        storage::save_store(&store)?;
        out
    };

    if finished {
        state.queue.remove_account(&id);
        state.watchdog.remove_pending_by_account(&id);
        let mut closed_tracked = false;
        while let Some(pid) = state.watchdog.find_pid_by_account_id(&id) {
            state.watchdog.mark_manually_closed(pid);
            let _ = window_manager::close_process(pid);
            closed_tracked = true;
        }
        if closed_tracked && state.clear_account_ingame_presence_if_untracked(None, &id) {
            let store = state.store.lock().unwrap();
            if let Some(acc) = store.accounts.iter().find(|a| a.id == id) {
                res = AccountPublic::from(acc);
            }
        }
        state.queue.wake();
        let q_status = state.queue.status(&state.watchdog);
        let _ = app.emit("queue-status", &q_status);
    }

    state.activity_log.record(
        Some(&app),
        if finished { "success" } else { "info" },
        "account",
        Some(res.username.clone()),
        None,
        if finished {
            format!("Marked @{} as Finished", res.username)
        } else {
            format!("Unmarked @{} as Finished", res.username)
        },
    );

    Ok(res)
}

#[tauri::command]
fn remove_account(id: String, state: State<'_, AppState>) -> Result<(), String> {
    require_unlocked(&state)?;
    require_not_outdated(&state)?;
    state.queue.remove_account(&id);
    state.watchdog.remove_pending_by_account(&id);
    let mut store = state.store.lock().unwrap();
    store.accounts.retain(|a| a.id != id);
    storage::save_store(&store)
}

#[tauri::command]
async fn refresh_accounts_status(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<AccountPublic>, String> {
    require_unlocked(&state)?;
    let snapshot: Vec<(String, u64, String)> = {
        let store = state.store.lock().unwrap();
        store
            .accounts
            .iter()
            .map(|a| (a.id.clone(), a.user_id, a.cookie_encrypted.clone()))
            .collect()
    };

    enum RefreshOutcome {
        Valid(roblox_api::AuthenticatedUser),
        Invalid,
        TransientUnchanged,
    }

    let mut first_valid_cookie: Option<Zeroizing<String>> = None;
    let mut updates: Vec<(String, RefreshOutcome, Option<bool>)> = Vec::new();

    for (id, uid, enc) in &snapshot {
        let outcome = match dpapi::decrypt_string(enc) {
            Ok(cookie_raw) => {
                let cookie = Zeroizing::new(cookie_raw);
                match roblox_api::validate_cookie(&cookie).await {
                    Ok(user) => {
                        if first_valid_cookie.is_none() {
                            first_valid_cookie = Some(cookie);
                        }
                        RefreshOutcome::Valid(user)
                    }
                    Err(err) if err.is_auth_failure() => RefreshOutcome::Invalid,
                    Err(_) => {
                        // Transient network / 429 / 5xx error: do not falsely mark cookie invalid
                        RefreshOutcome::TransientUnchanged
                    }
                }
            }
            Err(_) => RefreshOutcome::Invalid,
        };
        let ban_status = roblox_api::check_user_is_banned(*uid).await;
        updates.push((id.clone(), outcome, ban_status));
    }

    let user_ids: Vec<u64> = snapshot.iter().map(|(_, uid, _)| *uid).collect();
    let presences = roblox_api::fetch_presences(
        &user_ids,
        first_valid_cookie.as_ref().map(|c| c.as_str()),
    )
    .await
    .unwrap_or_default();
    drop(first_valid_cookie);

    let mut newly_banned: Vec<String> = Vec::new();
    let mut newly_expired: Vec<String> = Vec::new();
    let result_accounts = {
        let mut store = state.store.lock().unwrap();
        for (id, outcome, ban_status) in updates {
            if let Some(acc) = store.accounts.iter_mut().find(|a| a.id == id) {
                let was_valid = acc.is_valid;
                let was_banned = acc.is_banned;
                match outcome {
                    RefreshOutcome::Valid(u) => {
                        acc.is_valid = true;
                        acc.username = u.name;
                        acc.display_name = u.display_name;
                        if let Some(clean_avatar) = roblox_api::sanitize_asset_url(u.avatar_url) {
                            acc.avatar_url = Some(clean_avatar);
                        }
                    }
                    RefreshOutcome::Invalid => {
                        acc.is_valid = false;
                        if was_valid {
                            newly_expired.push(acc.username.clone());
                        }
                    }
                    RefreshOutcome::TransientUnchanged => {}
                }
                if let Some(banned) = ban_status {
                    acc.is_banned = banned;
                    if banned && !was_banned {
                        newly_banned.push(acc.username.clone());
                    }
                }
                if let Some(p) = presences.iter().find(|p| p.user_id == acc.user_id) {
                    acc.presence_type = Some(p.user_presence_type);
                    acc.last_location = p.last_location.clone();
                }
            }
        }

        let _ = storage::save_store(&store);
        store.accounts.iter().map(AccountPublic::from).collect()
    };

    for uname in newly_banned {
        state.activity_log.record(
            Some(&app),
            "warn",
            "account",
            Some(uname.clone()),
            None,
            format!("Account @{} flagged as Banned", uname),
        );
    }
    for uname in newly_expired {
        state.activity_log.record(
            Some(&app),
            "warn",
            "account",
            Some(uname.clone()),
            None,
            format!("Account @{} cookie marked Expired", uname),
        );
    }

    Ok(result_accounts)
}

#[tauri::command]
async fn refresh_accounts_presence(
    state: State<'_, AppState>,
) -> Result<Vec<AccountPublic>, String> {
    require_unlocked(&state)?;

    let (user_ids, auth_cookie): (Vec<u64>, Option<Zeroizing<String>>) = {
        let store = state.store.lock().unwrap();
        if store.accounts.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<u64> = store.accounts.iter().map(|a| a.user_id).collect();
        let cookie = store
            .accounts
            .iter()
            .filter(|a| a.is_valid)
            .find_map(|a| dpapi::decrypt_string(&a.cookie_encrypted).ok())
            .map(Zeroizing::new);
        (ids, cookie)
    };

    let presences = roblox_api::fetch_presences(
        &user_ids,
        auth_cookie.as_deref().map(String::as_str),
    )
    .await?;
    drop(auth_cookie);

    let mut store = state.store.lock().unwrap();
    for acc in &mut store.accounts {
        if let Some(p) = presences.iter().find(|p| p.user_id == acc.user_id) {
            acc.presence_type = Some(p.user_presence_type);
            acc.last_location = p.last_location.clone();
        }
    }

    Ok(store.accounts.iter().map(AccountPublic::from).collect())
}

// ─── Encrypted Backup / Restore ──────────────────────────────────────────────

#[tauri::command]
async fn export_encrypted_backup(
    password: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    require_unlocked(&state)?;

    let pwd = Zeroizing::new(password);
    if pwd.chars().count() < security::MIN_PASSWORD_LEN {
        return Err(format!(
            "Backup password must be at least {} characters.",
            security::MIN_PASSWORD_LEN
        ));
    }

    let json = {
        let store = state.store.lock().unwrap();
        let mut entries = Vec::new();
        for acc in &store.accounts {
            let plain = dpapi::decrypt_string(&acc.cookie_encrypted)?;
            entries.push(BackupAccountEntry {
                user_id: acc.user_id,
                username: acc.username.clone(),
                display_name: acc.display_name.clone(),
                avatar_url: roblox_api::sanitize_asset_url(acc.avatar_url.clone()),
                group: acc.group.clone(),
                notes: acc.notes.clone(),
                cookie_plain: plain,
                assigned_place_id: acc.assigned_place_id.clone(),
                assigned_job_id: acc.assigned_job_id.clone(),
                assigned_private_server_link: acc.assigned_private_server_link.clone(),
                finished: acc.finished,
            });
        }

        let payload = BackupPayload {
            exported_at: Utc::now().to_rfc3339(),
            accounts: entries,
            presets: store.presets.clone(),
        };
        Zeroizing::new(serde_json::to_string(&payload).map_err(|e| e.to_string())?)
    };

    tokio::task::spawn_blocking(move || security::encrypt_vault(&json, &pwd))
        .await
        .map_err(|_| "Backup encryption task failed.".to_string())?
}

#[tauri::command]
async fn import_encrypted_backup(
    vault_json: String,
    password: String,
    state: State<'_, AppState>,
) -> Result<BackupImportSummary, String> {
    require_unlocked(&state)?;
    require_not_outdated(&state)?;

    let pwd = Zeroizing::new(password);
    let plain_json = Zeroizing::new(
        tokio::task::spawn_blocking(move || security::decrypt_vault(&vault_json, &pwd))
            .await
            .map_err(|_| "Backup decryption task failed.".to_string())??,
    );

    let payload: BackupPayload = serde_json::from_str(&plain_json)
        .map_err(|e| format!("Backup payload parse error: {}", e))?;
    drop(plain_json);

    let mut store = state.store.lock().unwrap();
    let mut accounts_imported = 0usize;
    let mut presets_imported = 0usize;

    for entry in payload.accounts {
        let enc = dpapi::encrypt_string(&entry.cookie_plain)?;
        let clean_avatar = roblox_api::sanitize_asset_url(entry.avatar_url);
        if let Some(existing) = store
            .accounts
            .iter_mut()
            .find(|a| a.user_id == entry.user_id)
        {
            existing.username = entry.username;
            existing.display_name = entry.display_name;
            existing.avatar_url = clean_avatar;
            existing.group = entry.group;
            existing.notes = entry.notes;
            existing.cookie_encrypted = enc;
            existing.is_valid = true;
            if entry.assigned_place_id.is_some() {
                existing.assigned_place_id = entry.assigned_place_id;
            }
            if entry.assigned_job_id.is_some() {
                existing.assigned_job_id = entry.assigned_job_id;
            }
            if entry.assigned_private_server_link.is_some() {
                existing.assigned_private_server_link = entry.assigned_private_server_link;
            }
            existing.finished = entry.finished;
        } else {
            store.accounts.push(StoredAccount {
                id: Uuid::new_v4().to_string(),
                user_id: entry.user_id,
                username: entry.username,
                display_name: entry.display_name,
                avatar_url: clean_avatar,
                group: entry.group,
                notes: entry.notes,
                cookie_encrypted: enc,
                is_valid: true,
                presence_type: None,
                last_location: None,
                created_at: Utc::now(),
                last_used: None,
                assigned_place_id: entry.assigned_place_id,
                assigned_job_id: entry.assigned_job_id,
                assigned_private_server_link: entry.assigned_private_server_link,
                finished: entry.finished,
                is_banned: false,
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
                icon_url: roblox_api::sanitize_asset_url(p.icon_url),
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
fn get_discord_rpc_status(state: State<'_, AppState>) -> Result<DiscordRpcStatus, String> {
    require_unlocked(&state)?;
    Ok(state.discord_rpc.get_status())
}

#[tauri::command]
fn reconnect_discord_rpc(state: State<'_, AppState>) -> Result<DiscordRpcStatus, String> {
    require_unlocked(&state)?;
    state.discord_rpc.force_reconnect();
    Ok(state.discord_rpc.get_status())
}

#[tauri::command]
fn open_external_url(url: String, state: State<'_, AppState>) -> Result<(), String> {
    if !state.is_unlocked() {
        let allowed_during_force_update = state.update_required.load(Ordering::Acquire)
            && updater::is_trusted_release_url(&url);
        if !allowed_during_force_update {
            require_unlocked(&state)?;
        }
    }
    window_manager::open_https_url(&url)
}

// ─── Launching & Game Metadata Commands ──────────────────────────────────────

#[tauri::command]
async fn fetch_place_info(
    place_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlaceInfo, String> {
    require_unlocked(&state)?;
    let info = roblox_api::get_place_info(&place_id).await?;
    state
        .discord_rpc
        .set_current_game(Some(info.name.clone()), info.icon_url.clone());
    let recent_snapshot = {
        let mut store = state.store.lock().unwrap();
        store.record_recent_place(
            &info.place_id,
            Some(info.name.clone()),
            info.icon_url.clone(),
            None,
            None,
            false,
        );
        let _ = storage::save_store(&store);
        store.recent_places.clone()
    };
    let _ = app.emit("recent-places-updated", &recent_snapshot);
    Ok(info)
}

#[tauri::command]
async fn fetch_public_servers(
    place_id: String,
    cursor: Option<String>,
    sort_order: Option<String>,
    exclude_full: Option<bool>,
    state: State<'_, AppState>,
) -> Result<ServerListPage, String> {
    require_unlocked(&state)?;
    roblox_api::get_public_servers(&place_id, cursor, sort_order, exclude_full).await
}

#[tauri::command]
async fn resolve_share_link(
    url: String,
    state: State<'_, AppState>,
) -> Result<ResolvedShareLink, String> {
    require_unlocked(&state)?;
    let cookie = {
        let store = state.store.lock().unwrap();
        Zeroizing::new(
            store
                .accounts
                .iter()
                .find(|a| a.is_valid)
                .or_else(|| store.accounts.first())
                .and_then(|a| dpapi::decrypt_string(&a.cookie_encrypted).ok())
                .ok_or_else(|| {
                    "Add at least one signed-in account first to resolve Roblox share links."
                        .to_string()
                })?,
        )
    };

    roblox_api::resolve_share_link(&url, &cookie).await
}

#[tauri::command]
async fn launch_accounts(
    req: LaunchRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<LaunchProgressEvent>, String> {
    require_unlocked(&state)?;
    require_not_outdated(&state)?;

    if req.account_ids.is_empty() {
        return Err("Select at least one account to launch.".to_string());
    }

    state.launch_cancel.store(false, Ordering::SeqCst);

    let (auto_close, auto_tag, default_rejoin, default_delay, multi_enabled) = {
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
            store.settings.multi_roblox_enabled,
        )
    };

    if multi_enabled {
        let st = state.multi_engine.get_status();
        if !st.enabled {
            state.multi_engine.set_enabled(true);
        } else {
            state.multi_engine.ensure_claimed(auto_close);
        }
    }

    let delay_ms = req.delay_ms.unwrap_or(default_delay);
    let enable_rejoin = req.auto_rejoin.unwrap_or(default_rejoin);
    let use_smart_server = req.smart_server.unwrap_or(false);
    let use_per_account = req.use_per_account_targets.unwrap_or(false);

    struct SelectedLaunchAcc {
        id: String,
        user_id: u64,
        username: String,
        enc_cookie: String,
        assigned_place_id: Option<String>,
        assigned_job_id: Option<String>,
        assigned_private_server_link: Option<String>,
    }

    // Gather selected account credentials & optional per-account map targets
    let selected: Vec<SelectedLaunchAcc> = {
        let store = state.store.lock().unwrap();
        req.account_ids
            .iter()
            .filter_map(|id| {
                store.accounts.iter().find(|a| &a.id == id).map(|a| {
                    SelectedLaunchAcc {
                        id: a.id.clone(),
                        user_id: a.user_id,
                        username: a.username.clone(),
                        enc_cookie: a.cookie_encrypted.clone(),
                        assigned_place_id: a.assigned_place_id.clone(),
                        assigned_job_id: a.assigned_job_id.clone(),
                        assigned_private_server_link: a.assigned_private_server_link.clone(),
                    }
                })
            })
            .collect()
    };

    if selected.is_empty() {
        return Err("None of the selected accounts were found.".to_string());
    }

    // Resolve global target (required when !use_per_account; optional fallback when use_per_account)
    let has_global_input = !req.place_id.trim().is_empty()
        || req
            .private_server_link
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

    let mut global_target: Option<roblox_api::ParsedLaunchTarget> = if !use_per_account
        || has_global_input
    {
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
            let first_cookie = Zeroizing::new(dpapi::decrypt_string(&selected[0].enc_cookie)?);
            let resolved = roblox_api::resolve_share_link(&share_url, &first_cookie).await?;
            drop(first_cookie);
            place_input = resolved.place_id.clone();
            priv_input = resolved.link_code.or(resolved.access_code);
        }

        let parsed = roblox_api::parse_launch_target(
            &place_input,
            req.job_id.as_deref(),
            priv_input.as_deref(),
        )?;
        Some(parsed)
    } else {
        None
    };

    let mut smart_server_cache: HashMap<String, String> = HashMap::new();
    if use_smart_server {
        if let Some(ref mut gt) = global_target {
            if gt.link_code.is_none() && gt.job_id.is_none() {
                if let Ok(best) = roblox_api::pick_smart_server(&gt.place_id).await {
                    smart_server_cache.insert(gt.place_id.clone(), best.id.clone());
                    gt.job_id = Some(best.id);
                }
            }
        }
    }

    if let Some(ref gt) = global_target {
        let recent_snapshot = {
            let mut store = state.store.lock().unwrap();
            store.record_recent_place(
                &gt.place_id,
                None,
                None,
                req.job_id.clone(),
                req.private_server_link.clone(),
                true,
            );
            let _ = storage::save_store(&store);
            store.recent_places.clone()
        };
        let _ = app.emit("recent-places-updated", &recent_snapshot);
        discord_rpc::sync_discord_game_for_place(app.clone(), gt.place_id.clone());
    }

    let total = selected.len();
    let mut results = Vec::new();
    let mut cancelled_count = 0usize;

    for (idx, acc) in selected.into_iter().enumerate() {
        let acc_id = acc.id;
        let user_id = acc.user_id;
        let username = acc.username;
        let enc_cookie = acc.enc_cookie;

        if state.launch_cancel.load(Ordering::SeqCst) {
            cancelled_count += 1;
            let cancel_evt = LaunchProgressEvent {
                account_id: acc_id,
                username: username.clone(),
                index: idx + 1,
                total,
                status: "cancelled".to_string(),
                message: format!("Cancelled launch for @{}", username),
            };
            let _ = app.emit("launch-progress", &cancel_evt);
            results.push(cancel_evt);
            continue;
        }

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
        let known_logs_before = roblox_logs::snapshot_player_logs();

        let has_assigned_place = acc
            .assigned_place_id
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_assigned_priv = acc
            .assigned_private_server_link
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

        let used_per_account = use_per_account && (has_assigned_place || has_assigned_priv);
        let fallback_place_id = global_target
            .as_ref()
            .map(|t| t.place_id.clone())
            .or_else(|| {
                acc.assigned_place_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
                    .map(str::to_string)
            });

        let step_result: Result<(roblox_api::ParsedLaunchTarget, bool), ApiError> = async {
            let cookie =
                Zeroizing::new(dpapi::decrypt_string(&enc_cookie).map_err(ApiError::Transient)?);

            let mut acc_target = if used_per_account {
                let mut p_in = acc.assigned_place_id.clone().unwrap_or_default();
                let mut priv_in = acc.assigned_private_server_link.clone();

                let acc_share = priv_in
                    .as_deref()
                    .filter(|s| roblox_api::extract_share_code(s).is_some())
                    .or_else(|| {
                        if roblox_api::extract_share_code(&p_in).is_some() {
                            Some(p_in.as_str())
                        } else {
                            None
                        }
                    })
                    .map(|s| s.to_string());

                if let Some(share_url) = acc_share {
                    let resolved = roblox_api::resolve_share_link(&share_url, &cookie)
                        .await
                        .map_err(ApiError::Transient)?;
                    p_in = resolved.place_id;
                    priv_in = resolved.link_code.or(resolved.access_code);
                }

                roblox_api::parse_launch_target(
                    &p_in,
                    acc.assigned_job_id.as_deref(),
                    priv_in.as_deref(),
                )
                .map_err(ApiError::Transient)?
            } else {
                global_target.clone().ok_or_else(|| {
                    ApiError::Transient(format!(
                        "No target Place ID configured for @{} (assign a map or enter a global Place ID).",
                        username
                    ))
                })?
            };

            let mut picked_smart = !used_per_account
                && use_smart_server
                && acc_target.link_code.is_none()
                && smart_server_cache.contains_key(&acc_target.place_id);

            if use_smart_server && acc_target.link_code.is_none() && acc_target.job_id.is_none() {
                if let Some(cached_job) = smart_server_cache.get(&acc_target.place_id) {
                    acc_target.job_id = Some(cached_job.clone());
                    picked_smart = true;
                } else if let Ok(best) = roblox_api::pick_smart_server(&acc_target.place_id).await {
                    smart_server_cache.insert(acc_target.place_id.clone(), best.id.clone());
                    acc_target.job_id = Some(best.id);
                    picked_smart = true;
                }
            }

            let ticket = roblox_api::get_auth_ticket(&cookie).await?;
            drop(cookie);
            let uri = roblox_api::build_roblox_launch_uri(&ticket, &acc_target)
                .map_err(ApiError::Transient)?;
            window_manager::open_roblox_uri(&uri).map_err(ApiError::Transient)?;
            Ok((acc_target, picked_smart))
        }
        .await;

        let done_evt = match step_result {
            Ok((launched_target, picked_smart)) => {
                {
                    let mut store = state.store.lock().unwrap();
                    if let Some(a) = store.accounts.iter_mut().find(|a| a.id == acc_id) {
                        a.last_used = Some(Utc::now());
                        a.is_valid = true;
                    }
                    let _ = storage::save_store(&store);
                }

                state.watchdog.remove_pending_by_account(&acc_id);
                discord_rpc::sync_discord_game_for_place(
                    app.clone(),
                    launched_target.place_id.clone(),
                );

                // Attach PID tracker + Auto-Tag + Auto-Rejoin Watchdog
                watchdog::spawn_pid_attacher(
                    app.clone(),
                    pids_before,
                    known_logs_before,
                    acc_id.clone(),
                    user_id,
                    username.clone(),
                    launched_target.clone(),
                    enable_rejoin,
                    auto_tag,
                    0,
                    None,
                    0,
                );

                let mut mode_parts: Vec<&str> = Vec::new();
                if used_per_account {
                    mode_parts.push("Per-Account");
                }
                if launched_target.link_code.is_some() {
                    mode_parts.push("Private Server");
                } else if picked_smart {
                    mode_parts.push("Smart Server");
                } else if launched_target.job_id.is_some() {
                    mode_parts.push("Server Job");
                } else {
                    mode_parts.push("Public Server");
                }
                let mode_label = mode_parts.join(" · ");

                state.activity_log.record(
                    Some(&app),
                    "success",
                    "launch",
                    Some(username.clone()),
                    Some(launched_target.place_id.clone()),
                    format!(
                        "Launched @{} into Place {} ({})",
                        username, launched_target.place_id, mode_label
                    ),
                );

                LaunchProgressEvent {
                    account_id: acc_id.clone(),
                    username: username.clone(),
                    index: idx + 1,
                    total,
                    status: "launched".to_string(),
                    message: format!(
                        "Launched @{} into Place {}",
                        username, launched_target.place_id
                    ),
                }
            }
            Err(err) => {
                let is_auth = err.is_auth_failure();
                let err_msg = err.into_message();
                if is_auth {
                    let mut store = state.store.lock().unwrap();
                    if let Some(a) = store.accounts.iter_mut().find(|a| a.id == acc_id) {
                        a.is_valid = false;
                        let _ = storage::save_store(&store);
                    }
                    state.activity_log.record(
                        Some(&app),
                        "warn",
                        "account",
                        Some(username.clone()),
                        None,
                        format!("Cookie expired for @{} — re-login required", username),
                    );
                }
                state.activity_log.record(
                    Some(&app),
                    "error",
                    "launch",
                    Some(username.clone()),
                    fallback_place_id,
                    format!("Launch failed for @{}: {}", username, err_msg),
                );
                LaunchProgressEvent {
                    account_id: acc_id.clone(),
                    username: username.clone(),
                    index: idx + 1,
                    total,
                    status: "error".to_string(),
                    message: err_msg,
                }
            }
        };

        let _ = app.emit("launch-progress", &done_evt);
        results.push(done_evt);

        if idx + 1 < total && delay_ms > 0 {
            let mut remaining = delay_ms;
            while remaining > 0 {
                if state.launch_cancel.load(Ordering::SeqCst) {
                    break;
                }
                let step = remaining.min(100);
                tokio::time::sleep(Duration::from_millis(step)).await;
                remaining -= step;
            }
        }
    }

    if cancelled_count > 0 {
        state.activity_log.record(
            Some(&app),
            "warn",
            "launch",
            None,
            global_target.as_ref().map(|t| t.place_id.clone()),
            format!(
                "Batch launch cancelled ({} remaining account(s) skipped)",
                cancelled_count
            ),
        );
    }

    state.launch_cancel.store(false, Ordering::SeqCst);
    Ok(results)
}

// ─── Presets & Settings Commands ─────────────────────────────────────────────

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    require_unlocked(&state)?;
    Ok(state.store.lock().unwrap().settings.clone())
}

#[tauri::command]
fn save_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    require_unlocked(&state)?;
    let multi_enabled = settings.multi_roblox_enabled;
    let hotkeys_enabled = settings.global_hotkeys_enabled;
    state.multi_engine.set_enabled(multi_enabled);
    hotkeys::set_hotkeys_enabled(hotkeys_enabled);
    let mut store = state.store.lock().unwrap();
    store.settings = settings.clone();
    storage::save_store(&store)?;
    Ok(settings)
}

#[tauri::command]
fn list_presets(state: State<'_, AppState>) -> Result<Vec<GamePreset>, String> {
    require_unlocked(&state)?;
    Ok(state.store.lock().unwrap().presets.clone())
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
    require_unlocked(&state)?;
    let preset = GamePreset {
        id: Uuid::new_v4().to_string(),
        name: name.trim().to_string(),
        place_id: place_id.trim().to_string(),
        job_id: job_id.filter(|s| !s.trim().is_empty()),
        private_server_link: private_server_link.filter(|s| !s.trim().is_empty()),
        icon_url: roblox_api::sanitize_asset_url(icon_url),
    };
    let mut store = state.store.lock().unwrap();
    store.presets.push(preset.clone());
    storage::save_store(&store)?;
    Ok(preset)
}

#[tauri::command]
fn remove_preset(id: String, state: State<'_, AppState>) -> Result<(), String> {
    require_unlocked(&state)?;
    let mut store = state.store.lock().unwrap();
    store.presets.retain(|p| p.id != id);
    storage::save_store(&store)
}

// ─── Recent Places History Commands ──────────────────────────────────────────

#[tauri::command]
fn list_recent_places(state: State<'_, AppState>) -> Result<Vec<RecentPlace>, String> {
    require_unlocked(&state)?;
    Ok(state.store.lock().unwrap().recent_places.clone())
}

#[tauri::command]
fn toggle_pin_recent_place(
    place_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<RecentPlace>, String> {
    require_unlocked(&state)?;
    let pid = place_id.trim();
    let mut store = state.store.lock().unwrap();
    if let Some(entry) = store.recent_places.iter_mut().find(|r| r.place_id == pid) {
        entry.pinned = !entry.pinned;
        store.sort_recent_places();
        storage::save_store(&store)?;
    }
    Ok(store.recent_places.clone())
}

#[tauri::command]
fn remove_recent_place(
    place_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<RecentPlace>, String> {
    require_unlocked(&state)?;
    let pid = place_id.trim();
    let mut store = state.store.lock().unwrap();
    store.recent_places.retain(|r| r.place_id != pid);
    storage::save_store(&store)?;
    Ok(store.recent_places.clone())
}

#[tauri::command]
fn clear_recent_places(state: State<'_, AppState>) -> Result<Vec<RecentPlace>, String> {
    require_unlocked(&state)?;
    let mut store = state.store.lock().unwrap();
    store.recent_places.retain(|r| r.pinned);
    storage::save_store(&store)?;
    Ok(store.recent_places.clone())
}

// ─── Window, Monitor & Watchdog Commands ─────────────────────────────────────

#[tauri::command]
fn list_monitors(state: State<'_, AppState>) -> Result<Vec<MonitorInfo>, String> {
    require_unlocked(&state)?;
    Ok(window_manager::list_monitors())
}

#[tauri::command]
fn list_roblox_instances(state: State<'_, AppState>) -> Result<Vec<RobloxInstanceInfo>, String> {
    require_unlocked(&state)?;
    let mut instances = window_manager::list_roblox_instances();
    for inst in &mut instances {
        if let Some(sess) = state.watchdog.get_by_pid(inst.pid) {
            inst.account_id = Some(sess.account_id);
            inst.username = Some(sess.username);
            inst.auto_rejoin = sess.auto_rejoin;
            inst.relaunch_count = sess.relaunch_count;
            inst.status_note = sess.last_reason;
            inst.waiting_for_network = sess.waiting_for_network;
        }
    }
    let multi_on = state.multi_engine.get_status().enabled;
    let summary = state.watchdog.get_watchdog_summary();
    state.sync_discord_presence(instances.len(), summary.guarded_count, multi_on);
    Ok(instances)
}

#[tauri::command]
fn get_watchdog_summary(state: State<'_, AppState>) -> Result<WatchdogSummary, String> {
    require_unlocked(&state)?;
    Ok(state.watchdog.get_watchdog_summary())
}

#[tauri::command]
fn set_instance_auto_rejoin(
    pid: u32,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    require_unlocked(&state)?;
    if state.watchdog.set_auto_rejoin_for_pid(pid, enabled) {
        Ok(enabled)
    } else {
        Err("Only Roblox clients launched via XernityMultiple can use Auto-Rejoin.".to_string())
    }
}

#[tauri::command]
fn focus_roblox_window(hwnd: usize, state: State<'_, AppState>) -> Result<(), String> {
    require_unlocked(&state)?;
    window_manager::focus_window(hwnd)
}

#[tauri::command]
fn minimize_roblox_window(hwnd: usize, state: State<'_, AppState>) -> Result<(), String> {
    require_unlocked(&state)?;
    window_manager::minimize_window(hwnd)
}

#[tauri::command]
fn rename_roblox_window(
    hwnd: usize,
    title: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    require_unlocked(&state)?;
    window_manager::set_window_title(hwnd, &title)
}

#[tauri::command]
fn close_roblox_instance(
    pid: u32,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    require_unlocked(&state)?;
    let tracked = state
        .watchdog
        .get_by_pid(pid)
        .map(|s| (s.account_id, s.username));
    state.watchdog.mark_manually_closed(pid);
    window_manager::close_process(pid)?;
    if let Some((ref acc_id, _)) = tracked {
        state.clear_account_ingame_presence_if_untracked(Some(&app), acc_id);
    }
    let tracked_user = tracked.map(|(_, u)| u);
    state.activity_log.record(
        Some(&app),
        "info",
        "system",
        tracked_user.clone(),
        None,
        match tracked_user {
            Some(u) => format!("Terminated Roblox client for @{} (PID {})", u, pid),
            None => format!("Terminated Roblox client (PID {})", pid),
        },
    );
    Ok(())
}

#[tauri::command]
fn close_all_roblox_instances(app: AppHandle, state: State<'_, AppState>) -> Result<usize, String> {
    require_unlocked(&state)?;
    state.queue.stop();
    state.watchdog.clear_all();
    state.clear_all_ingame_presence_and_emit(Some(&app));
    state.discord_rpc.set_current_game(None, None);
    let q_status = state.queue.status(&state.watchdog);
    let _ = app.emit("queue-status", &q_status);
    let closed = window_manager::close_all_roblox()?;
    state.activity_log.record(
        Some(&app),
        "info",
        "system",
        None,
        None,
        format!("Terminated all Roblox clients ({} closed)", closed),
    );
    Ok(closed)
}

#[tauri::command]
fn minimize_all_roblox_instances(state: State<'_, AppState>) -> Result<usize, String> {
    require_unlocked(&state)?;
    window_manager::minimize_all_roblox()
}

#[tauri::command]
fn trim_roblox_memory(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MemoryTrimResult, String> {
    require_unlocked(&state)?;
    let res = window_manager::trim_roblox_memory()?;
    state.activity_log.record(
        Some(&app),
        "info",
        "memory",
        None,
        None,
        if res.trimmed_count > 0 {
            format!(
                "Manual RAM cleanup trimmed {} client(s), freed {:.1} MB",
                res.trimmed_count, res.freed_mb
            )
        } else {
            "Manual RAM cleanup: no active Roblox clients".to_string()
        },
    );
    Ok(res)
}

#[tauri::command]
fn resize_roblox_windows(
    width: i32,
    height: i32,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    require_unlocked(&state)?;
    window_manager::resize_roblox_windows(width, height)
}

// ─── Queue Runner & Auto-Close Timer Commands ────────────────────────────────

#[tauri::command]
fn start_queue(
    req: QueueStartRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<QueueStatus, String> {
    require_unlocked(&state)?;
    require_not_outdated(&state)?;

    let (default_max, default_rejoin, default_delay) = {
        let mut store = state.store.lock().unwrap();
        if !req.place_id.trim().is_empty() {
            store.settings.last_place_id = req.place_id.clone();
        }
        if let Some(ref job) = req.job_id {
            store.settings.last_job_id = job.clone();
        }
        if let Some(ref priv_link) = req.private_server_link {
            store.settings.last_private_server_link = priv_link.clone();
        }
        if let Some(mc) = req.max_concurrent {
            store.settings.max_concurrent_accounts = mc.clamp(1, 30);
        }
        let _ = storage::save_store(&store);
        (
            store.settings.max_concurrent_accounts,
            store.settings.auto_rejoin_enabled,
            store.settings.launch_delay_ms,
        )
    };

    state
        .queue
        .start(req, default_max, default_rejoin, default_delay)?;

    let status = state.queue.status(&state.watchdog);
    let _ = app.emit("queue-status", &status);
    state.activity_log.record(
        Some(&app),
        "info",
        "queue",
        None,
        None,
        format!(
            "Queue Runner started ({} queued, max {} concurrent)",
            status.queued_account_ids.len(),
            status.max_concurrent
        ),
    );
    Ok(status)
}

#[tauri::command]
fn stop_queue(app: AppHandle, state: State<'_, AppState>) -> Result<QueueStatus, String> {
    require_unlocked(&state)?;
    state.queue.stop();
    let status = state.queue.status(&state.watchdog);
    let _ = app.emit("queue-status", &status);
    state.activity_log.record(
        Some(&app),
        "info",
        "queue",
        None,
        None,
        "Queue Runner stopped",
    );
    Ok(status)
}

#[tauri::command]
fn get_queue_status(state: State<'_, AppState>) -> Result<QueueStatus, String> {
    require_unlocked(&state)?;
    Ok(state.queue.status(&state.watchdog))
}

#[tauri::command]
fn set_auto_close_timer(
    minutes: u64,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AutoCloseStatus, String> {
    require_unlocked(&state)?;
    let status = state.queue.set_auto_close_timer(minutes);
    let msg = if status.active {
        let clamped = minutes.min(10_080);
        if clamped >= 60 && clamped % 60 == 0 {
            format!("Auto-Close timer armed for {}h", clamped / 60)
        } else {
            format!("Auto-Close timer armed for {}m", clamped)
        }
    } else {
        "Auto-Close timer cancelled".to_string()
    };
    state
        .activity_log
        .record(Some(&app), "info", "system", None, None, msg);
    Ok(status)
}

// ─── Activity Logs Commands ──────────────────────────────────────────────────

#[tauri::command]
fn list_activity_logs(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<LogEntry>, String> {
    require_unlocked(&state)?;
    Ok(state.activity_log.list(limit.unwrap_or(300)))
}

#[tauri::command]
fn clear_activity_logs(state: State<'_, AppState>) -> Result<(), String> {
    require_unlocked(&state)?;
    state.activity_log.clear()
}

#[tauri::command]
fn export_activity_logs(state: State<'_, AppState>) -> Result<String, String> {
    require_unlocked(&state)?;
    Ok(state.activity_log.export_text())
}

#[tauri::command]
fn get_auto_close_status(state: State<'_, AppState>) -> Result<AutoCloseStatus, String> {
    require_unlocked(&state)?;
    Ok(state.queue.get_auto_close_status())
}

#[tauri::command]
fn arrange_roblox_windows(
    mode: String,
    custom_cols: Option<u32>,
    monitor_index: Option<usize>,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    require_unlocked(&state)?;
    let mon_idx = monitor_index.unwrap_or_else(|| {
        state
            .store
            .lock()
            .unwrap()
            .settings
            .preferred_monitor_index
    });
    window_manager::arrange_windows(&mode, custom_cols.unwrap_or(0), mon_idx)
}

// ─── App Entrypoint & Tray Setup ─────────────────────────────────────────────

fn focus_existing_app_instance() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    unsafe {
        if let Ok(h) = CreateMutexW(None, false, w!("Local\\XernityMultiple_SingleInstance_Mutex"))
        {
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

pub fn run() {
    updater::handle_post_update_startup();

    if focus_existing_app_instance() {
        return;
    }

    std::panic::set_hook(Box::new(|info| {
        let log_path = storage::data_dir().join("crash.log");
        let _ = std::fs::write(&log_path, format!("PANIC: {}\n", info));
    }));

    // Sweep any orphaned temporary login browser profiles left by prior crashes
    browser_login::sweep_stale_login_sessions();

    let loaded_store = storage::load_store();
    let multi_engine = MultiRobloxEngine::new();
    if loaded_store.settings.multi_roblox_enabled {
        multi_engine.set_enabled(true);
    }
    let starts_unlocked = !loaded_store.app_lock.enabled;
    let discord_rpc = DiscordRpcManager::new();
    let activity_log = ActivityLogger::new();
    activity_log.record(
        None,
        "info",
        "system",
        None,
        None,
        format!("XernityMultiple v{} started", env!("CARGO_PKG_VERSION")),
    );

    let app_state = AppState {
        store: Mutex::new(loaded_store),
        multi_engine,
        watchdog: WatchdogTracker::new(),
        queue: QueueManager::new(),
        discord_rpc,
        activity_log,
        unlocked: AtomicBool::new(starts_unlocked),
        update_required: AtomicBool::new(false),
        launch_cancel: AtomicBool::new(false),
        unlock_guard: Mutex::new(UnlockRateLimit::default()),
    };

    tauri::Builder::default()
        .manage(app_state)
        .setup(|app| {
            let handle = app.handle().clone();

            // Start Auto-Rejoin Watchdog, Queue Runner & Global Hotkeys
            watchdog::start_watchdog_loop(handle.clone());
            queue_runner::start_queue_loop(handle.clone());
            hotkeys::start_global_hotkeys(handle.clone());

            // Setup Windows System Tray
            let show_item =
                MenuItem::with_id(app, "show", "Show XernityMultiple", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let toggle_multi_item =
                MenuItem::with_id(app, "toggle_multi", "Toggle Multi-Roblox", true, None::<&str>)?;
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
            let close_all_item = MenuItem::with_id(
                app,
                "close_all",
                "Terminate All Roblox",
                true,
                None::<&str>,
            )?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItem::with_id(app, "quit", "Quit XernityMultiple", true, None::<&str>)?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &show_item,
                    &sep1,
                    &toggle_multi_item,
                    &grid_item,
                    &min_item,
                    &unlock_item,
                    &close_all_item,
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
                    "toggle_multi" => {
                        let state = app.state::<AppState>();
                        let next_enabled = !state.multi_engine.get_status().enabled;
                        state.multi_engine.set_enabled(next_enabled);
                        {
                            let mut store = state.store.lock().unwrap();
                            store.settings.multi_roblox_enabled = next_enabled;
                            let _ = storage::save_store(&store);
                        }
                        state.activity_log.record(
                            Some(app),
                            "info",
                            "system",
                            None,
                            None,
                            if next_enabled {
                                "Multi-Roblox enabled (via tray)"
                            } else {
                                "Multi-Roblox disabled (via tray)"
                            },
                        );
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
                    "close_all" => {
                        let state = app.state::<AppState>();
                        state.queue.stop();
                        state.watchdog.clear_all();
                        state.clear_all_ingame_presence_and_emit(Some(app));
                        state.discord_rpc.set_current_game(None, None);
                        let q_status = state.queue.status(&state.watchdog);
                        let _ = app.emit("queue-status", &q_status);
                        let closed = window_manager::close_all_roblox().unwrap_or(0);
                        state.activity_log.record(
                            Some(app),
                            "info",
                            "system",
                            None,
                            None,
                            format!("Terminated all Roblox clients via tray ({} closed)", closed),
                        );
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
            get_app_version,
            get_app_lock_status,
            unlock_app,
            lock_app_now,
            configure_app_lock,
            get_multi_roblox_status,
            toggle_multi_roblox,
            sweep_singleton_handles,
            check_roblox_install,
            check_update_policy,
            install_app_update,
            check_latest_release,
            cancel_batch_launch,
            list_accounts,
            add_account_by_cookie,
            bulk_import_cookies,
            open_browser_login,
            update_account_meta,
            set_account_finished,
            remove_account,
            refresh_accounts_status,
            refresh_accounts_presence,
            export_encrypted_backup,
            import_encrypted_backup,
            get_discord_rpc_status,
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
            list_recent_places,
            toggle_pin_recent_place,
            remove_recent_place,
            clear_recent_places,
            list_monitors,
            list_roblox_instances,
            get_watchdog_summary,
            set_instance_auto_rejoin,
            focus_roblox_window,
            minimize_roblox_window,
            rename_roblox_window,
            close_roblox_instance,
            close_all_roblox_instances,
            minimize_all_roblox_instances,
            arrange_roblox_windows,
            trim_roblox_memory,
            resize_roblox_windows,
            start_queue,
            stop_queue,
            get_queue_status,
            set_auto_close_timer,
            get_auto_close_status,
            list_activity_logs,
            clear_activity_logs,
            export_activity_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running XernityMultiple");
}
