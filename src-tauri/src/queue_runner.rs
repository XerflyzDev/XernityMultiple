use crate::discord_rpc;
use crate::dpapi;
use crate::roblox_api::{self, ApiError};
use crate::roblox_logs;
use crate::storage;
use crate::watchdog::{self, WatchdogEvent, WatchdogTracker};
use crate::window_manager;
use crate::AppState;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStartRequest {
    pub account_ids: Vec<String>,
    pub place_id: String,
    pub job_id: Option<String>,
    pub private_server_link: Option<String>,
    pub max_concurrent: Option<usize>,
    pub smart_server: Option<bool>,
    pub use_per_account_targets: Option<bool>,
    pub auto_rejoin: Option<bool>,
    pub delay_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStatus {
    pub running: bool,
    pub max_concurrent: usize,
    pub queued_account_ids: Vec<String>,
    pub active_account_ids: Vec<String>,
    pub launched_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoCloseStatus {
    pub active: bool,
    pub remaining_sec: u64,
}

#[derive(Debug, Clone)]
struct QueueConfig {
    place_id: String,
    job_id: Option<String>,
    private_server_link: Option<String>,
    max_concurrent: usize,
    smart_server: bool,
    use_per_account_targets: bool,
    auto_rejoin: bool,
    delay_ms: u64,
}

struct QueueInner {
    running: bool,
    config: Option<QueueConfig>,
    pending: VecDeque<String>,
    launched_count: usize,
    skipped_count: usize,
    generation: u64,
    auto_close_deadline: Option<Instant>,
}

pub struct QueueManager {
    inner: Mutex<QueueInner>,
    wake_flag: AtomicBool,
}

impl QueueManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(QueueInner {
                running: false,
                config: None,
                pending: VecDeque::new(),
                launched_count: 0,
                skipped_count: 0,
                generation: 0,
                auto_close_deadline: None,
            }),
            wake_flag: AtomicBool::new(false),
        }
    }

    pub fn wake(&self) {
        self.wake_flag.store(true, Ordering::Release);
    }

    fn take_wake(&self) -> bool {
        self.wake_flag.swap(false, Ordering::AcqRel)
    }

    pub fn start(
        &self,
        req: QueueStartRequest,
        default_max_concurrent: usize,
        default_rejoin: bool,
        default_delay_ms: u64,
    ) -> Result<u64, String> {
        let mut seen = HashSet::new();
        let mut deduped = VecDeque::new();
        for id in req.account_ids {
            let trimmed = id.trim().to_string();
            if !trimmed.is_empty() && seen.insert(trimmed.clone()) {
                deduped.push_back(trimmed);
            }
        }
        if deduped.is_empty() {
            return Err("Select at least one account to start the Queue Runner.".to_string());
        }

        let use_per_account_targets = req.use_per_account_targets.unwrap_or(false);
        let has_global_place = !req.place_id.trim().is_empty();
        let has_global_priv = req
            .private_server_link
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

        if !use_per_account_targets && !has_global_place && !has_global_priv {
            return Err(
                "Enter a Place ID or Private Server Link (or enable Per-Account targets)."
                    .to_string(),
            );
        }

        let max_concurrent = req
            .max_concurrent
            .unwrap_or(default_max_concurrent)
            .clamp(1, 30);

        let cfg = QueueConfig {
            place_id: req.place_id.trim().to_string(),
            job_id: req
                .job_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            private_server_link: req
                .private_server_link
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            max_concurrent,
            smart_server: req.smart_server.unwrap_or(false),
            use_per_account_targets,
            auto_rejoin: req.auto_rejoin.unwrap_or(default_rejoin),
            delay_ms: req.delay_ms.unwrap_or(default_delay_ms),
        };

        let gen = {
            let mut inner = self.inner.lock().unwrap();
            inner.generation = inner.generation.wrapping_add(1).max(1);
            inner.running = true;
            inner.config = Some(cfg);
            inner.pending = deduped;
            inner.launched_count = 0;
            inner.skipped_count = 0;
            inner.generation
        };
        self.wake();
        Ok(gen)
    }

    pub fn stop(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.generation = inner.generation.wrapping_add(1).max(1);
        inner.running = false;
        inner.config = None;
        inner.pending.clear();
    }

    pub fn remove_account(&self, account_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        inner.pending.retain(|id| id != account_id);
    }

    pub fn status(&self, watchdog: &WatchdogTracker) -> QueueStatus {
        let alive_pids: HashSet<u32> = window_manager::list_roblox_pids().into_iter().collect();
        let active_account_ids = watchdog.active_account_ids(&alive_pids);

        let inner = self.inner.lock().unwrap();
        QueueStatus {
            running: inner.running,
            max_concurrent: inner
                .config
                .as_ref()
                .map(|c| c.max_concurrent)
                .unwrap_or(4),
            queued_account_ids: inner.pending.iter().cloned().collect(),
            active_account_ids,
            launched_count: inner.launched_count,
            skipped_count: inner.skipped_count,
        }
    }

    pub fn set_auto_close_timer(&self, minutes: u64) -> AutoCloseStatus {
        let mut inner = self.inner.lock().unwrap();
        if minutes == 0 {
            inner.auto_close_deadline = None;
            return AutoCloseStatus {
                active: false,
                remaining_sec: 0,
            };
        }
        let clamped_mins = minutes.min(10_080); // max 7 days
        let secs = clamped_mins.saturating_mul(60);
        inner.auto_close_deadline = Some(Instant::now() + Duration::from_secs(secs));
        AutoCloseStatus {
            active: true,
            remaining_sec: secs,
        }
    }

    pub fn get_auto_close_status(&self) -> AutoCloseStatus {
        let inner = self.inner.lock().unwrap();
        if let Some(deadline) = inner.auto_close_deadline {
            let now = Instant::now();
            let remaining_sec = if deadline > now {
                (deadline - now).as_secs()
            } else {
                0
            };
            AutoCloseStatus {
                active: true,
                remaining_sec,
            }
        } else {
            AutoCloseStatus {
                active: false,
                remaining_sec: 0,
            }
        }
    }

    pub fn check_auto_close_expired(&self) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if let Some(deadline) = inner.auto_close_deadline {
            if Instant::now() >= deadline {
                inner.auto_close_deadline = None;
                return true;
            }
        }
        false
    }

    fn snapshot_run(&self) -> Option<(u64, QueueConfig)> {
        let inner = self.inner.lock().unwrap();
        if !inner.running {
            return None;
        }
        inner
            .config
            .as_ref()
            .map(|c| (inner.generation, c.clone()))
    }

    fn is_gen_running(&self, gen: u64) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.running && inner.generation == gen
    }

    fn pop_next_if_gen(&self, gen: u64) -> Option<String> {
        let mut inner = self.inner.lock().unwrap();
        if !inner.running || inner.generation != gen {
            return None;
        }
        inner.pending.pop_front()
    }

    fn record_launched(&self, gen: u64) {
        let mut inner = self.inner.lock().unwrap();
        if inner.generation == gen {
            inner.launched_count = inner.launched_count.saturating_add(1);
        }
    }

    fn record_skipped(&self, gen: u64) {
        let mut inner = self.inner.lock().unwrap();
        if inner.generation == gen {
            inner.skipped_count = inner.skipped_count.saturating_add(1);
        }
    }

    fn finish_if_idle(&self, gen: u64, active_count: usize) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if inner.running && inner.generation == gen && inner.pending.is_empty() && active_count == 0
        {
            inner.running = false;
            inner.config = None;
            return true;
        }
        false
    }
}

fn emit_queue_status(app: &AppHandle) {
    let state = app.state::<AppState>();
    let status = state.queue.status(&state.watchdog);
    let _ = app.emit("queue-status", &status);
}

/// Long-running Queue Runner background loop (checks every 4 seconds, or immediately on wake).
/// Maintains up to `max_concurrent` active Roblox clients and automatically backfills whenever
/// a running account is marked Finished, closed, expired, or banned.
pub fn start_queue_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut sub_ticks: u8 = 0;

        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            sub_ticks = sub_ticks.wrapping_add(1);

            let should_run_tick = {
                let state = app.state::<AppState>();
                state.queue.take_wake() || sub_ticks >= 8
            };
            if !should_run_tick {
                continue;
            }
            sub_ticks = 0;

            let (gen, config) = {
                let state = app.state::<AppState>();
                if !state.is_unlocked() || state.update_required.load(Ordering::Acquire) {
                    continue;
                }
                match state.queue.snapshot_run() {
                    Some(v) => v,
                    None => continue,
                }
            };

            loop {
                {
                    let state = app.state::<AppState>();
                    if !state.queue.is_gen_running(gen)
                        || !state.is_unlocked()
                        || state.update_required.load(Ordering::Acquire)
                    {
                        break;
                    }
                }

                let alive_pids: HashSet<u32> =
                    window_manager::list_roblox_pids().into_iter().collect();
                let active_ids = {
                    let state = app.state::<AppState>();
                    state.watchdog.active_account_ids(&alive_pids)
                };

                if active_ids.len() >= config.max_concurrent {
                    break;
                }

                let next_acc_id = {
                    let state = app.state::<AppState>();
                    state.queue.pop_next_if_gen(gen)
                };

                let Some(account_id) = next_acc_id else {
                    let finished = {
                        let state = app.state::<AppState>();
                        state.queue.finish_if_idle(gen, active_ids.len())
                    };
                    if finished {
                        {
                            let state = app.state::<AppState>();
                            state.activity_log.record(
                                Some(&app),
                                "info",
                                "queue",
                                None,
                                None,
                                "Queue Runner completed all queued accounts",
                            );
                        }
                        emit_queue_status(&app);
                    }
                    break;
                };

                // Skip if already active in watchdog (running, claiming, or pending rejoin)
                if active_ids.iter().any(|id| id == &account_id) {
                    let state = app.state::<AppState>();
                    state.queue.record_skipped(gen);
                    emit_queue_status(&app);
                    continue;
                }

                // Look up account metadata & validate eligibility
                let acc_info = {
                    let state = app.state::<AppState>();
                    let store = state.store.lock().unwrap();
                    store
                        .accounts
                        .iter()
                        .find(|a| a.id == account_id)
                        .map(|a| {
                            (
                                a.user_id,
                                a.username.clone(),
                                a.cookie_encrypted.clone(),
                                a.is_valid,
                                a.finished,
                                a.is_banned,
                                a.assigned_place_id.clone(),
                                a.assigned_job_id.clone(),
                                a.assigned_private_server_link.clone(),
                            )
                        })
                };

                let Some((
                    user_id,
                    username,
                    enc_cookie,
                    is_valid,
                    finished,
                    is_banned,
                    assigned_place,
                    assigned_job,
                    assigned_priv,
                )) = acc_info
                else {
                    let state = app.state::<AppState>();
                    state.queue.record_skipped(gen);
                    emit_queue_status(&app);
                    continue;
                };

                if finished || is_banned || !is_valid {
                    let skip_reason = if finished {
                        "marked Finished"
                    } else if is_banned {
                        "account Banned"
                    } else {
                        "cookie Expired"
                    };
                    let state = app.state::<AppState>();
                    state.queue.record_skipped(gen);
                    state.activity_log.record(
                        Some(&app),
                        "warn",
                        "queue",
                        Some(username.clone()),
                        None,
                        format!("Queue skipped @{} ({})", username, skip_reason),
                    );
                    emit_queue_status(&app);
                    continue;
                }

                // Determine per-account vs global launch target
                let has_assigned_place = assigned_place
                    .as_deref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false);
                let has_assigned_priv = assigned_priv
                    .as_deref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false);

                let used_per_account =
                    config.use_per_account_targets && (has_assigned_place || has_assigned_priv);
                let (mut place_in, job_in, mut priv_in) = if used_per_account {
                        (
                            assigned_place.unwrap_or_default(),
                            assigned_job,
                            assigned_priv,
                        )
                    } else {
                        (
                            config.place_id.clone(),
                            config.job_id.clone(),
                            config.private_server_link.clone(),
                        )
                    };

                // Decrypt cookie
                let cookie = match dpapi::decrypt_string(&enc_cookie) {
                    Ok(plain) => Zeroizing::new(plain),
                    Err(e) => {
                        let state = app.state::<AppState>();
                        state.queue.record_skipped(gen);
                        state.activity_log.record(
                            Some(&app),
                            "warn",
                            "queue",
                            Some(username.clone()),
                            None,
                            format!("Queue skipped @{}: {}", username, e),
                        );
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: account_id.clone(),
                                username: username.clone(),
                                place_id: place_in.clone(),
                                status: "error".to_string(),
                                message: format!("Queue skipped @{}: {}", username, e),
                            },
                        );
                        emit_queue_status(&app);
                        continue;
                    }
                };

                // Resolve share link if needed
                let share_candidate = priv_in
                    .as_deref()
                    .filter(|s| roblox_api::extract_share_code(s).is_some())
                    .or_else(|| {
                        if roblox_api::extract_share_code(&place_in).is_some() {
                            Some(place_in.as_str())
                        } else {
                            None
                        }
                    })
                    .map(|s| s.to_string());

                if let Some(share_url) = share_candidate {
                    match roblox_api::resolve_share_link(&share_url, &cookie).await {
                        Ok(resolved) => {
                            place_in = resolved.place_id;
                            priv_in = resolved.link_code.or(resolved.access_code);
                        }
                        Err(e) => {
                            drop(cookie);
                            let state = app.state::<AppState>();
                            state.queue.record_skipped(gen);
                            state.activity_log.record(
                                Some(&app),
                                "warn",
                                "queue",
                                Some(username.clone()),
                                None,
                                format!("Queue skipped @{}: {}", username, e),
                            );
                            let _ = app.emit(
                                "watchdog-event",
                                WatchdogEvent {
                                    account_id: account_id.clone(),
                                    username: username.clone(),
                                    place_id: place_in.clone(),
                                    status: "error".to_string(),
                                    message: format!("Queue skipped @{}: {}", username, e),
                                },
                            );
                            emit_queue_status(&app);
                            continue;
                        }
                    }
                }

                let mut target = match roblox_api::parse_launch_target(
                    &place_in,
                    job_in.as_deref(),
                    priv_in.as_deref(),
                ) {
                    Ok(t) => t,
                    Err(e) => {
                        drop(cookie);
                        let state = app.state::<AppState>();
                        state.queue.record_skipped(gen);
                        state.activity_log.record(
                            Some(&app),
                            "warn",
                            "queue",
                            Some(username.clone()),
                            None,
                            format!("Queue skipped @{}: {}", username, e),
                        );
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: account_id.clone(),
                                username: username.clone(),
                                place_id: place_in.clone(),
                                status: "error".to_string(),
                                message: format!("Queue skipped @{}: {}", username, e),
                            },
                        );
                        emit_queue_status(&app);
                        continue;
                    }
                };

                // Smart Server: pick lowest-ping / lowest-population server when no link_code or explicit job_id
                let mut picked_smart = false;
                if config.smart_server && target.link_code.is_none() && target.job_id.is_none() {
                    if let Ok(best) = roblox_api::pick_smart_server(&target.place_id).await {
                        target.job_id = Some(best.id);
                        picked_smart = true;
                    }
                }

                // Abort before launch if queue was stopped/restarted while resolving target
                {
                    let state = app.state::<AppState>();
                    if !state.queue.is_gen_running(gen) {
                        drop(cookie);
                        break;
                    }
                }

                let (multi_enabled, auto_close, auto_tag) = {
                    let state = app.state::<AppState>();
                    let store = state.store.lock().unwrap();
                    (
                        store.settings.multi_roblox_enabled,
                        store.settings.auto_close_singleton_handles,
                        store.settings.auto_tag_window_title,
                    )
                };

                if auto_close {
                    let state = app.state::<AppState>();
                    let _ = state.multi_engine.sweep_singleton_handles();
                }
                if multi_enabled {
                    let state = app.state::<AppState>();
                    let st = state.multi_engine.get_status();
                    if !st.enabled {
                        state.multi_engine.set_enabled(true);
                    } else {
                        state.multi_engine.ensure_claimed(auto_close);
                    }
                }

                let pids_before: HashSet<u32> =
                    window_manager::list_roblox_pids().into_iter().collect();
                let logs_before = roblox_logs::snapshot_player_logs();

                let launch_res: Result<(), ApiError> = async {
                    let ticket = roblox_api::get_auth_ticket(&cookie).await?;
                    drop(cookie);
                    let uri = roblox_api::build_roblox_launch_uri(&ticket, &target)
                        .map_err(ApiError::Transient)?;
                    window_manager::open_roblox_uri(&uri).map_err(ApiError::Transient)?;
                    Ok(())
                }
                .await;

                match launch_res {
                    Ok(()) => {
                        {
                            let state = app.state::<AppState>();
                            let mut store = state.store.lock().unwrap();
                            if let Some(a) = store.accounts.iter_mut().find(|a| a.id == account_id)
                            {
                                a.last_used = Some(Utc::now());
                                a.is_valid = true;
                            }
                            let _ = storage::save_store(&store);
                            state.watchdog.remove_pending_by_account(&account_id);
                        }

                        discord_rpc::sync_discord_game_for_place(
                            app.clone(),
                            target.place_id.clone(),
                        );

                        watchdog::spawn_pid_attacher(
                            app.clone(),
                            pids_before,
                            logs_before,
                            account_id.clone(),
                            user_id,
                            username.clone(),
                            target.clone(),
                            config.auto_rejoin,
                            auto_tag,
                            0,
                            None,
                            0,
                        );

                        {
                            let mut mode_parts: Vec<&str> = Vec::new();
                            if used_per_account {
                                mode_parts.push("Per-Account");
                            }
                            if target.link_code.is_some() {
                                mode_parts.push("Private Server");
                            } else if picked_smart {
                                mode_parts.push("Smart Server");
                            } else if target.job_id.is_some() {
                                mode_parts.push("Server Job");
                            } else {
                                mode_parts.push("Public Server");
                            }
                            let mode_label = mode_parts.join(" · ");

                            let state = app.state::<AppState>();
                            state.queue.record_launched(gen);
                            state.activity_log.record(
                                Some(&app),
                                "success",
                                "launch",
                                Some(username.clone()),
                                Some(target.place_id.clone()),
                                format!(
                                    "Queue launched @{} into Place {} ({})",
                                    username, target.place_id, mode_label
                                ),
                            );
                        }
                        emit_queue_status(&app);

                        // Stagger launches cleanly using delay_ms
                        if config.delay_ms > 0 {
                            let mut remaining = config.delay_ms;
                            while remaining > 0 {
                                {
                                    let state = app.state::<AppState>();
                                    if !state.queue.is_gen_running(gen) {
                                        break;
                                    }
                                }
                                let step = remaining.min(200);
                                tokio::time::sleep(Duration::from_millis(step)).await;
                                remaining -= step;
                            }
                        }
                    }
                    Err(err) => {
                        let is_auth = err.is_auth_failure();
                        let err_msg = err.into_message();
                        if is_auth {
                            let state = app.state::<AppState>();
                            {
                                let mut store = state.store.lock().unwrap();
                                if let Some(a) = store.accounts.iter_mut().find(|a| a.id == account_id)
                                {
                                    a.is_valid = false;
                                    let _ = storage::save_store(&store);
                                }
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
                        {
                            let state = app.state::<AppState>();
                            state.queue.record_skipped(gen);
                            state.activity_log.record(
                                Some(&app),
                                "error",
                                "launch",
                                Some(username.clone()),
                                Some(target.place_id.clone()),
                                format!("Queue launch failed for @{}: {}", username, err_msg),
                            );
                        }
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: account_id.clone(),
                                username: username.clone(),
                                place_id: target.place_id.clone(),
                                status: "error".to_string(),
                                message: format!(
                                    "Queue launch failed for @{}: {}",
                                    username, err_msg
                                ),
                            },
                        );
                        emit_queue_status(&app);
                    }
                }
            }
        }
    });
}
