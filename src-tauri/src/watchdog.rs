use crate::discord_rpc;
use crate::dpapi;
use crate::roblox_api::{self, ApiError, ParsedLaunchTarget};
use crate::roblox_logs;
use crate::storage;
use crate::window_manager;
use crate::AppState;
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

const MAX_REJOIN_FAILURES: u32 = 5;
const REJOIN_COOLDOWN: Duration = Duration::from_secs(15);
const ACTIVE_CHECK_GRACE: Duration = Duration::from_secs(45);
const LOG_BIND_WINDOW: Duration = Duration::from_secs(35);
const PRESENCE_GRACE_AFTER_SEEN: Duration = Duration::from_secs(75);
const PRESENCE_GRACE_NEVER_SEEN: Duration = Duration::from_secs(120);
const TELEPORT_GRACE: Duration = Duration::from_secs(45);
const PENDING_DISCONNECT_CONFIRM: Duration = Duration::from_secs(18);
const PRESENCE_NON_INGAME_THRESHOLD: u8 = 4;

#[derive(Debug, Clone)]
pub struct TrackedSession {
    pub pid: u32,
    pub account_id: String,
    pub user_id: u64,
    pub username: String,
    pub target: ParsedLaunchTarget,
    pub auto_rejoin: bool,
    pub relaunch_count: u32,
    pub consecutive_failures: u32,
    pub last_launch: Instant,
    pub tagged_window: bool,
    pub known_logs_before: HashSet<PathBuf>,
    pub log_path: Option<PathBuf>,
    pub log_offset: u64,
    pub seen_in_game: bool,
    pub non_ingame_ticks: u8,
    pub hung_ticks: u8,
    pub waiting_for_network: bool,
    pub last_reason: Option<String>,
    pub job_rejoin_attempts: u32,
    pub auto_minimized: bool,
    pub auto_resized: bool,
    pub ram_over_ticks: u8,
    pub teleport_grace_until: Option<Instant>,
    pub pending_disconnect: Option<(String, Instant)>,
}

#[derive(Debug, Clone)]
pub struct PendingRejoin {
    pub account_id: String,
    pub user_id: u64,
    pub username: String,
    pub target: ParsedLaunchTarget,
    pub relaunch_count: u32,
    pub consecutive_failures: u32,
    pub job_rejoin_attempts: u32,
    pub reason: String,
    pub last_attempt: Option<Instant>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchdogSummary {
    pub guarded_count: usize,
    pub waiting_for_network_count: usize,
    pub network_offline: bool,
    pub queued_usernames: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchdogEvent {
    pub account_id: String,
    pub username: String,
    pub place_id: String,
    pub status: String, // "tagged" | "rejoining" | "rejoined" | "offline" | "error"
    pub message: String,
}

#[derive(Default)]
struct ClaimQueue {
    next_seq: u64,
    pending: VecDeque<(u64, String)>,
}

pub struct WatchdogTracker {
    /// Active PID -> TrackedSession
    sessions: Mutex<HashMap<u32, TrackedSession>>,
    /// Exited / disconnected guarded sessions awaiting rejoin or internet recovery
    pending_rejoins: Mutex<Vec<PendingRejoin>>,
    /// True while Roblox connectivity probe reports offline with pending rejoins
    network_offline: AtomicBool,
    /// Serializes PID claiming across concurrent launches so two launches never swap PIDs
    claim_queue: Mutex<ClaimQueue>,
}

impl WatchdogTracker {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            pending_rejoins: Mutex::new(Vec::new()),
            network_offline: AtomicBool::new(false),
            claim_queue: Mutex::new(ClaimQueue::default()),
        }
    }

    pub fn enqueue_claim(&self, account_id: &str) -> u64 {
        let mut q = self.claim_queue.lock().unwrap();
        q.next_seq = q.next_seq.wrapping_add(1).max(1);
        let seq = q.next_seq;
        q.pending.push_back((seq, account_id.to_string()));
        seq
    }

    pub fn cancel_pending_claim(&self, seq: u64) {
        let mut q = self.claim_queue.lock().unwrap();
        q.pending.retain(|(s, _)| *s != seq);
    }

    pub fn has_pending_claims(&self) -> bool {
        !self.claim_queue.lock().unwrap().pending.is_empty()
    }

    /// Atomically checks if `seq` is at the front of the launch queue and claims the first
    /// untracked `RobloxPlayerBeta.exe` PID not in `known_pids_before`.
    #[allow(clippy::too_many_arguments)]
    pub fn try_claim_pid(
        &self,
        seq: u64,
        known_pids_before: &HashSet<u32>,
        known_logs_before: &HashSet<PathBuf>,
        account_id: &str,
        user_id: u64,
        username: &str,
        target: &ParsedLaunchTarget,
        auto_rejoin: bool,
        relaunch_count: u32,
        last_reason: Option<String>,
        job_rejoin_attempts: u32,
    ) -> Option<u32> {
        let mut q = self.claim_queue.lock().unwrap();
        if q.pending.front().map(|(s, _)| *s) != Some(seq) {
            return None;
        }

        let current = window_manager::list_roblox_pids();
        let mut map = self.sessions.lock().unwrap();
        let new_pid = current
            .into_iter()
            .find(|pid| !known_pids_before.contains(pid) && !map.contains_key(pid))?;

        // Remove any stale entries for the same account_id
        map.retain(|_, s| s.account_id != account_id);

        let claimed_logs: HashSet<PathBuf> =
            map.values().filter_map(|s| s.log_path.clone()).collect();
        let initial_log = roblox_logs::find_new_player_log(known_logs_before, &claimed_logs);

        map.insert(
            new_pid,
            TrackedSession {
                pid: new_pid,
                account_id: account_id.to_string(),
                user_id,
                username: username.to_string(),
                target: target.clone(),
                auto_rejoin,
                relaunch_count,
                consecutive_failures: 0,
                last_launch: Instant::now(),
                tagged_window: false,
                known_logs_before: known_logs_before.clone(),
                log_path: initial_log,
                log_offset: 0,
                seen_in_game: false,
                non_ingame_ticks: 0,
                hung_ticks: 0,
                waiting_for_network: false,
                last_reason,
                job_rejoin_attempts,
                auto_minimized: false,
                auto_resized: false,
                ram_over_ticks: 0,
                teleport_grace_until: None,
                pending_disconnect: None,
            },
        );
        drop(map);

        let mut pending = self.pending_rejoins.lock().unwrap();
        pending.retain(|p| p.account_id != account_id);
        drop(pending);

        q.pending.pop_front();
        Some(new_pid)
    }

    pub fn try_bind_log(&self, pid: u32) -> Option<PathBuf> {
        let (known_before, claimed_logs) = {
            let map = self.sessions.lock().unwrap();
            let sess = map.get(&pid)?;
            if sess.log_path.is_some() {
                return sess.log_path.clone();
            }
            let claimed: HashSet<PathBuf> =
                map.values().filter_map(|s| s.log_path.clone()).collect();
            (sess.known_logs_before.clone(), claimed)
        };

        let found = roblox_logs::find_new_player_log(&known_before, &claimed_logs)?;

        let mut map = self.sessions.lock().unwrap();
        let already_claimed = map
            .values()
            .any(|s| s.log_path.as_ref() == Some(&found));
        if already_claimed {
            return None;
        }
        if let Some(sess) = map.get_mut(&pid) {
            if sess.log_path.is_none() {
                sess.log_path = Some(found.clone());
                sess.log_offset = 0;
                return Some(found);
            }
            return sess.log_path.clone();
        }
        None
    }

    pub fn update_log_offset(&self, pid: u32, offset: u64) {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            s.log_offset = offset;
        }
    }

    pub fn record_teleport_or_reconnect(&self, pid: u32) {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            s.teleport_grace_until = Some(Instant::now() + TELEPORT_GRACE);
            s.pending_disconnect = None;
            s.non_ingame_ticks = 0;
        }
    }

    /// Records a candidate log disconnect (if none is already pending) and returns
    /// `Some(reason)` only after it persists for `PENDING_DISCONNECT_CONFIRM` (18s)
    /// without a teleport/reconnect cancelling it and while outside teleport grace.
    pub fn evaluate_pending_disconnect(
        &self,
        pid: u32,
        new_reason: Option<String>,
    ) -> Option<String> {
        let mut map = self.sessions.lock().unwrap();
        let s = map.get_mut(&pid)?;
        let now = Instant::now();

        if s.teleport_grace_until
            .map(|until| now < until)
            .unwrap_or(false)
        {
            s.pending_disconnect = None;
            return None;
        }

        if let Some(reason) = new_reason {
            if s.pending_disconnect.is_none() {
                s.pending_disconnect = Some((reason, now));
            }
        }

        if let Some((ref reason, started)) = s.pending_disconnect {
            if now.saturating_duration_since(started) >= PENDING_DISCONNECT_CONFIRM {
                let confirmed = reason.clone();
                s.pending_disconnect = None;
                return Some(confirmed);
            }
        }

        None
    }

    pub fn record_hung_tick(&self, pid: u32, is_hung: bool) -> u8 {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            if is_hung {
                s.hung_ticks = s.hung_ticks.saturating_add(1);
            } else {
                s.hung_ticks = 0;
            }
            return s.hung_ticks;
        }
        0
    }

    pub fn record_presence_result(&self, pid: u32, in_game: bool) -> Option<u8> {
        let mut map = self.sessions.lock().unwrap();
        let s = map.get_mut(&pid)?;
        if in_game {
            s.seen_in_game = true;
            s.non_ingame_ticks = 0;
            s.job_rejoin_attempts = 0;
            return Some(0);
        }
        if s.teleport_grace_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
        {
            s.non_ingame_ticks = 0;
            return Some(0);
        }
        let elapsed = s.last_launch.elapsed();
        if elapsed >= PRESENCE_GRACE_AFTER_SEEN
            && (s.seen_in_game || elapsed >= PRESENCE_GRACE_NEVER_SEEN)
        {
            s.non_ingame_ticks = s.non_ingame_ticks.saturating_add(1);
            return Some(s.non_ingame_ticks);
        }
        Some(0)
    }

    pub fn disable_auto_rejoin_with_reason(&self, pid: u32, reason: String) {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            s.auto_rejoin = false;
            s.last_reason = Some(reason);
        }
    }

    pub fn queue_rejoin_from_session(&self, pid: u32, reason: String) -> Option<PendingRejoin> {
        let sess = {
            let mut map = self.sessions.lock().unwrap();
            map.remove(&pid)?
        };
        let item = PendingRejoin {
            account_id: sess.account_id,
            user_id: sess.user_id,
            username: sess.username,
            target: sess.target,
            relaunch_count: sess.relaunch_count,
            consecutive_failures: sess.consecutive_failures,
            job_rejoin_attempts: sess.job_rejoin_attempts,
            reason,
            last_attempt: Some(sess.last_launch),
        };
        let mut pending = self.pending_rejoins.lock().unwrap();
        pending.retain(|p| p.account_id != item.account_id);
        pending.push(item.clone());
        Some(item)
    }

    pub fn get_by_pid(&self, pid: u32) -> Option<TrackedSession> {
        self.sessions.lock().unwrap().get(&pid).cloned()
    }

    pub fn set_auto_rejoin_for_pid(&self, pid: u32, enabled: bool) -> bool {
        let mut map = self.sessions.lock().unwrap();
        if let Some(s) = map.get_mut(&pid) {
            s.auto_rejoin = enabled;
            if enabled {
                s.consecutive_failures = 0;
                s.hung_ticks = 0;
                s.non_ingame_ticks = 0;
                s.pending_disconnect = None;
            }
            return true;
        }
        false
    }

    pub fn mark_manually_closed(&self, pid: u32) {
        let removed_account = {
            let mut map = self.sessions.lock().unwrap();
            map.remove(&pid).map(|s| s.account_id)
        };
        if let Some(acc_id) = removed_account {
            let mut pending = self.pending_rejoins.lock().unwrap();
            pending.retain(|p| p.account_id != acc_id);
        }
    }

    pub fn remove_pending_by_account(&self, account_id: &str) {
        let mut pending = self.pending_rejoins.lock().unwrap();
        pending.retain(|p| p.account_id != account_id);
    }

    pub fn has_pending(&self, account_id: &str) -> bool {
        self.pending_rejoins
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.account_id == account_id)
    }

    pub fn update_pending_failure(&self, account_id: &str, failures: u32) {
        let mut pending = self.pending_rejoins.lock().unwrap();
        if let Some(p) = pending.iter_mut().find(|p| p.account_id == account_id) {
            p.consecutive_failures = failures;
            p.last_attempt = Some(Instant::now());
        }
    }

    pub fn snapshot_pending(&self) -> Vec<PendingRejoin> {
        self.pending_rejoins.lock().unwrap().clone()
    }

    pub fn clear_all(&self) {
        self.sessions.lock().unwrap().clear();
        self.pending_rejoins.lock().unwrap().clear();
        self.network_offline.store(false, Ordering::Release);
    }

    pub fn mark_tagged(&self, pid: u32) {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            s.tagged_window = true;
        }
    }

    pub fn mark_auto_minimized(&self, pid: u32) {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            s.auto_minimized = true;
        }
    }

    pub fn mark_auto_resized(&self, pid: u32) {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            s.auto_resized = true;
        }
    }

    pub fn record_ram_over_tick(&self, pid: u32, over_limit: bool) -> u8 {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            if over_limit {
                s.ram_over_ticks = s.ram_over_ticks.saturating_add(1);
            } else {
                s.ram_over_ticks = 0;
            }
            return s.ram_over_ticks;
        }
        0
    }

    pub fn find_pid_by_account_id(&self, account_id: &str) -> Option<u32> {
        self.sessions
            .lock()
            .unwrap()
            .iter()
            .find(|(_, s)| s.account_id == account_id)
            .map(|(pid, _)| *pid)
    }

    /// Returns unique active account IDs across live tracked PIDs, pending rejoins, and in-flight claims.
    pub fn active_account_ids(&self, alive_pids: &HashSet<u32>) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        {
            let map = self.sessions.lock().unwrap();
            for (pid, s) in map.iter() {
                if alive_pids.contains(pid) && seen.insert(s.account_id.clone()) {
                    ids.push(s.account_id.clone());
                }
            }
        }
        {
            let pending = self.pending_rejoins.lock().unwrap();
            for p in pending.iter() {
                if seen.insert(p.account_id.clone()) {
                    ids.push(p.account_id.clone());
                }
            }
        }
        {
            let q = self.claim_queue.lock().unwrap();
            for (_, acc_id) in q.pending.iter() {
                if seen.insert(acc_id.clone()) {
                    ids.push(acc_id.clone());
                }
            }
        }
        ids
    }

    pub fn snapshot(&self) -> Vec<TrackedSession> {
        self.sessions.lock().unwrap().values().cloned().collect()
    }

    pub fn is_network_offline(&self) -> bool {
        self.network_offline.load(Ordering::Acquire)
    }

    /// Sets `network_offline` and returns the previous value.
    pub fn set_network_offline(&self, offline: bool) -> bool {
        self.network_offline.swap(offline, Ordering::AcqRel)
    }

    pub fn get_watchdog_summary(&self) -> WatchdogSummary {
        let active_guarded = {
            let map = self.sessions.lock().unwrap();
            map.values().filter(|s| s.auto_rejoin).count()
        };
        let (waiting_for_network_count, queued_usernames) = {
            let pending = self.pending_rejoins.lock().unwrap();
            let names = pending.iter().map(|p| p.username.clone()).collect();
            (pending.len(), names)
        };
        WatchdogSummary {
            guarded_count: active_guarded + waiting_for_network_count,
            waiting_for_network_count,
            network_offline: self.network_offline.load(Ordering::Acquire),
            queued_usernames,
        }
    }
}

/// Watches for a newly spawned `RobloxPlayerBeta.exe` PID after launching `username`,
/// binds it in `WatchdogTracker` in serialized FIFO order, links its Roblox Player log file,
/// auto-tags its window title to `@{username} — Roblox`, and optionally re-arranges windows after Auto-Rejoin.
#[allow(clippy::too_many_arguments)]
pub fn spawn_pid_attacher(
    app: AppHandle,
    known_pids_before: HashSet<u32>,
    known_logs_before: HashSet<PathBuf>,
    account_id: String,
    user_id: u64,
    username: String,
    target: ParsedLaunchTarget,
    auto_rejoin: bool,
    auto_tag: bool,
    relaunch_count: u32,
    last_reason: Option<String>,
    job_rejoin_attempts: u32,
) {
    let claim_seq = {
        let state = app.state::<AppState>();
        state.watchdog.enqueue_claim(&account_id)
    };

    tokio::spawn(async move {
        let mut bound_pid: Option<u32> = None;

        // Wait up to 25 seconds for RobloxPlayerBeta.exe to spawn
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let state = app.state::<AppState>();
            if let Some(pid) = state.watchdog.try_claim_pid(
                claim_seq,
                &known_pids_before,
                &known_logs_before,
                &account_id,
                user_id,
                &username,
                &target,
                auto_rejoin,
                relaunch_count,
                last_reason.clone(),
                job_rejoin_attempts,
            ) {
                bound_pid = Some(pid);
                break;
            }
        }

        let Some(pid) = bound_pid else {
            let state = app.state::<AppState>();
            state.watchdog.cancel_pending_claim(claim_seq);
            let msg = format!(
                "Timed out waiting for Roblox client to start for @{}",
                username
            );
            state.activity_log.record(
                Some(&app),
                "error",
                "launch",
                Some(username.clone()),
                Some(target.place_id.clone()),
                msg.clone(),
            );
            let _ = app.emit(
                "watchdog-event",
                WatchdogEvent {
                    account_id,
                    username,
                    place_id: target.place_id,
                    status: "error".to_string(),
                    message: msg,
                },
            );
            return;
        };

        // Attempt to bind the Roblox Player log file right after claiming the PID
        {
            let state = app.state::<AppState>();
            let _ = state.watchdog.try_bind_log(pid);
        }

        let (
            auto_arrange_after_rejoin,
            preferred_monitor_index,
            auto_resize_enabled,
            window_width,
            window_height,
        ) = {
            let state = app.state::<AppState>();
            let st = state.store.lock().unwrap();
            (
                st.settings.auto_arrange_after_rejoin,
                st.settings.preferred_monitor_index,
                st.settings.auto_resize_enabled,
                st.settings.window_width,
                st.settings.window_height,
            )
        };

        let should_arrange = relaunch_count > 0 && auto_arrange_after_rejoin;
        if !auto_tag && !should_arrange && !auto_resize_enabled {
            return;
        }

        // Wait up to 25 more seconds for the process to create its visible HWND,
        // then rename title, optionally auto-resize, and optionally auto-arrange rejoined windows.
        for _ in 0..25 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            {
                let state = app.state::<AppState>();
                let _ = state.watchdog.try_bind_log(pid);
            }
            let instances = window_manager::list_roblox_instances();
            if let Some(inst) = instances.into_iter().find(|i| i.pid == pid && i.hwnd != 0) {
                if auto_tag {
                    let new_title = format!("@{} — Roblox", username);
                    if window_manager::set_window_title(inst.hwnd, &new_title).is_ok() {
                        let state = app.state::<AppState>();
                        state.watchdog.mark_tagged(pid);
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: account_id.clone(),
                                username: username.clone(),
                                place_id: target.place_id.clone(),
                                status: "tagged".to_string(),
                                message: format!("Tagged window PID {} as @{}", pid, username),
                            },
                        );
                    }
                }
                if auto_resize_enabled
                    && window_manager::resize_window(inst.hwnd, window_width, window_height).is_ok()
                {
                    let state = app.state::<AppState>();
                    state.watchdog.mark_auto_resized(pid);
                }
                if should_arrange {
                    let _ = window_manager::arrange_windows("auto", 0, preferred_monitor_index);
                }
                break;
            }
        }
    });
}

/// Long-running Watchdog loop that checks tracked Roblox sessions every 6 seconds:
/// - Read-only Roblox log tailing (AFK 20-min kick, Error 267/277/279/273/266/278/529)
/// - Win32 `IsHungAppWindow` frozen window detection (3 consecutive ticks = 18s)
/// - Batched Roblox Presence backup check (every 5th tick = ~30s)
/// - Exited PID detection & network-recovery rejoin queue
pub fn start_watchdog_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick_count: u64 = 0;
        let mut last_ram_trim = Instant::now();

        loop {
            tokio::time::sleep(Duration::from_secs(6)).await;
            tick_count = tick_count.wrapping_add(1);

            // 0. Auto-Close Timer expiry check
            let auto_close_expired = {
                let state = app.state::<AppState>();
                state.queue.check_auto_close_expired()
            };
            if auto_close_expired {
                let state = app.state::<AppState>();
                state.queue.stop();
                state.watchdog.clear_all();
                state.clear_all_ingame_presence_and_emit(Some(&app));
                state.discord_rpc.set_current_game(None, None);
                let closed = window_manager::close_all_roblox().unwrap_or(0);
                let q_status = state.queue.status(&state.watchdog);
                let _ = app.emit("queue-status", &q_status);
                let msg = format!(
                    "Auto-Close timer expired — closed {} Roblox client(s)",
                    closed
                );
                state
                    .activity_log
                    .record(Some(&app), "info", "system", None, None, msg.clone());
                let _ = app.emit(
                    "watchdog-event",
                    WatchdogEvent {
                        account_id: String::new(),
                        username: String::new(),
                        place_id: String::new(),
                        status: "rejoining".to_string(),
                        message: msg,
                    },
                );
                continue;
            }

            let instances = window_manager::list_roblox_instances();
            let alive_pids: HashSet<u32> = instances.iter().map(|i| i.pid).collect();
            let hwnd_by_pid: HashMap<u32, usize> =
                instances.iter().map(|i| (i.pid, i.hwnd)).collect();
            let mem_by_pid: HashMap<u32, f64> =
                instances.iter().map(|i| (i.pid, i.memory_mb)).collect();

            let tracked = {
                let state = app.state::<AppState>();
                state.watchdog.snapshot()
            };

            let (
                multi_enabled,
                auto_close,
                auto_tag,
                auto_rejoin_on_disconnect,
                rejoin_fallback_public,
                launch_delay_ms,
                auto_minimize_enabled,
                auto_minimize_delay_secs,
                ram_cleanup_enabled,
                ram_cleanup_interval_mins,
                ram_limit_mb,
                auto_resize_enabled,
                window_width,
                window_height,
            ) = {
                let state = app.state::<AppState>();
                let st = state.store.lock().unwrap();
                (
                    st.settings.multi_roblox_enabled,
                    st.settings.auto_close_singleton_handles,
                    st.settings.auto_tag_window_title,
                    st.settings.auto_rejoin_on_disconnect,
                    st.settings.rejoin_fallback_public,
                    st.settings.launch_delay_ms,
                    st.settings.auto_minimize_enabled,
                    st.settings.auto_minimize_delay_secs,
                    st.settings.ram_cleanup_enabled,
                    st.settings.ram_cleanup_interval_mins,
                    st.settings.ram_limit_mb,
                    st.settings.auto_resize_enabled,
                    st.settings.window_width,
                    st.settings.window_height,
                )
            };

            // Periodic Safe RAM Cleanup (EmptyWorkingSet)
            if ram_cleanup_enabled
                && ram_cleanup_interval_mins > 0
                && !alive_pids.is_empty()
                && last_ram_trim.elapsed()
                    >= Duration::from_secs(ram_cleanup_interval_mins.saturating_mul(60))
            {
                if let Ok(res) = window_manager::trim_roblox_memory() {
                    if res.freed_mb >= 10.0 {
                        let state = app.state::<AppState>();
                        state.activity_log.record(
                            Some(&app),
                            "info",
                            "memory",
                            None,
                            None,
                            format!(
                                "Periodic RAM cleanup freed {:.1} MB across {} client(s)",
                                res.freed_mb, res.trimmed_count
                            ),
                        );
                    }
                }
                last_ram_trim = Instant::now();
            }

            // 1. Active PID checks + Exited PID detection
            for sess in &tracked {
                if alive_pids.contains(&sess.pid) {
                    let hwnd = hwnd_by_pid.get(&sess.pid).copied().unwrap_or(0);

                    // Re-apply window tag if Roblox reset its title back to "Roblox"
                    if auto_tag && !sess.tagged_window && hwnd != 0 {
                        let desired = format!("@{} — Roblox", sess.username);
                        if window_manager::set_window_title(hwnd, &desired).is_ok() {
                            let state = app.state::<AppState>();
                            state.watchdog.mark_tagged(sess.pid);
                        }
                    }

                    // Fallback Auto-Resize if HWND appeared after initial attacher window
                    if auto_resize_enabled && !sess.auto_resized && hwnd != 0 {
                        if window_manager::resize_window(hwnd, window_width, window_height).is_ok()
                        {
                            let state = app.state::<AppState>();
                            state.watchdog.mark_auto_resized(sess.pid);
                        }
                    }

                    // Auto-Minimize with configurable delay
                    if auto_minimize_enabled
                        && !sess.auto_minimized
                        && sess.last_launch.elapsed()
                            >= Duration::from_secs(auto_minimize_delay_secs)
                        && hwnd != 0
                    {
                        if window_manager::minimize_window(hwnd).is_ok() {
                            let state = app.state::<AppState>();
                            state.watchdog.mark_auto_minimized(sess.pid);
                            state.activity_log.record(
                                Some(&app),
                                "info",
                                "system",
                                Some(sess.username.clone()),
                                Some(sess.target.place_id.clone()),
                                format!(
                                    "Auto-minimized window for @{} (PID {})",
                                    sess.username, sess.pid
                                ),
                            );
                        }
                    }

                    // RAM Limit Auto-Restart (trim on 1st tick, restart & rejoin on 2nd consecutive tick)
                    if ram_limit_mb > 0
                        && sess.auto_rejoin
                        && sess.last_launch.elapsed() >= Duration::from_secs(60)
                    {
                        let mem_mb = mem_by_pid.get(&sess.pid).copied().unwrap_or(0.0);
                        if mem_mb >= ram_limit_mb as f64 {
                            if sess.ram_over_ticks == 0 {
                                let _ = window_manager::trim_roblox_memory();
                                let state = app.state::<AppState>();
                                state.watchdog.record_ram_over_tick(sess.pid, true);
                            } else {
                                let reason = format!(
                                    "RAM limit exceeded ({:.0} MB >= {} MB)",
                                    mem_mb, ram_limit_mb
                                );
                                let _ = window_manager::close_process(sess.pid);
                                {
                                    let state = app.state::<AppState>();
                                    state
                                        .watchdog
                                        .queue_rejoin_from_session(sess.pid, reason.clone());
                                    state.clear_account_ingame_presence_if_untracked(
                                        Some(&app),
                                        &sess.account_id,
                                    );
                                    state.activity_log.record(
                                        Some(&app),
                                        "warn",
                                        "disconnect",
                                        Some(sess.username.clone()),
                                        Some(sess.target.place_id.clone()),
                                        format!("@{} {} — restarting client", sess.username, reason),
                                    );
                                }
                                let _ = app.emit(
                                    "watchdog-event",
                                    WatchdogEvent {
                                        account_id: sess.account_id.clone(),
                                        username: sess.username.clone(),
                                        place_id: sess.target.place_id.clone(),
                                        status: "rejoining".to_string(),
                                        message: format!(
                                            "Auto-Rejoin: @{} — {} — queuing rejoin...",
                                            sess.username, reason
                                        ),
                                    },
                                );
                                continue;
                            }
                        } else if sess.ram_over_ticks > 0 {
                            let state = app.state::<AppState>();
                            state.watchdog.record_ram_over_tick(sess.pid, false);
                        }
                    }

                    // Retry log file binding during the first 35s after launch if not bound yet
                    let mut log_path = sess.log_path.clone();
                    if log_path.is_none() && sess.last_launch.elapsed() <= LOG_BIND_WINDOW {
                        let state = app.state::<AppState>();
                        log_path = state.watchdog.try_bind_log(sess.pid);
                    }

                    // Active disconnect / AFK / frozen window checks
                    if sess.auto_rejoin
                        && auto_rejoin_on_disconnect
                        && sess.last_launch.elapsed() >= ACTIVE_CHECK_GRACE
                    {
                        // (a) Read-only Roblox Player log inspection (teleport-aware + 18s debounce)
                        if let Some(ref path) = log_path {
                            let mut offset = sess.log_offset;
                            let outcome = roblox_logs::check_log_for_disconnect(path, &mut offset);
                            {
                                let state = app.state::<AppState>();
                                state.watchdog.update_log_offset(sess.pid, offset);
                            }

                            // Priority 1: Error 273 stops Auto-Rejoin immediately (even during teleport grace)
                            if let Some(ref reason) = outcome.disconnect_reason {
                                if roblox_logs::is_same_account_error(reason) {
                                    let state = app.state::<AppState>();
                                    state
                                        .watchdog
                                        .disable_auto_rejoin_with_reason(sess.pid, reason.clone());
                                    state.activity_log.record(
                                        Some(&app),
                                        "warn",
                                        "disconnect",
                                        Some(sess.username.clone()),
                                        Some(sess.target.place_id.clone()),
                                        format!("@{} disconnected: {}", sess.username, reason),
                                    );
                                    state.activity_log.record(
                                        Some(&app),
                                        "error",
                                        "rejoin",
                                        Some(sess.username.clone()),
                                        Some(sess.target.place_id.clone()),
                                        format!(
                                            "Auto-Rejoin stopped for @{}: {}",
                                            sess.username, reason
                                        ),
                                    );
                                    let _ = app.emit(
                                        "watchdog-event",
                                        WatchdogEvent {
                                            account_id: sess.account_id.clone(),
                                            username: sess.username.clone(),
                                            place_id: sess.target.place_id.clone(),
                                            status: "error".to_string(),
                                            message: format!(
                                                "Auto-Rejoin paused for @{}: {}",
                                                sess.username, reason
                                            ),
                                        },
                                    );
                                    continue;
                                }
                            }

                            // Normal in-game server teleport / reconnect: extend grace window, cancel any pending disconnect, reset presence counter
                            if outcome.teleport_or_reconnect_seen {
                                let state = app.state::<AppState>();
                                state.watchdog.record_teleport_or_reconnect(sess.pid);
                            }

                            let confirmed_disconnect = {
                                let state = app.state::<AppState>();
                                state
                                    .watchdog
                                    .evaluate_pending_disconnect(sess.pid, outcome.disconnect_reason)
                            };

                            if let Some(reason) = confirmed_disconnect {
                                let _ = window_manager::close_process(sess.pid);
                                {
                                    let state = app.state::<AppState>();
                                    state
                                        .watchdog
                                        .queue_rejoin_from_session(sess.pid, reason.clone());
                                    state.clear_account_ingame_presence_if_untracked(
                                        Some(&app),
                                        &sess.account_id,
                                    );
                                    state.activity_log.record(
                                        Some(&app),
                                        "warn",
                                        "disconnect",
                                        Some(sess.username.clone()),
                                        Some(sess.target.place_id.clone()),
                                        format!("@{} disconnected: {}", sess.username, reason),
                                    );
                                }
                                let _ = app.emit(
                                    "watchdog-event",
                                    WatchdogEvent {
                                        account_id: sess.account_id.clone(),
                                        username: sess.username.clone(),
                                        place_id: sess.target.place_id.clone(),
                                        status: "rejoining".to_string(),
                                        message: format!(
                                            "Auto-Rejoin: @{} — {} — queuing rejoin...",
                                            sess.username, reason
                                        ),
                                    },
                                );
                                continue;
                            }
                        }

                        // (b) Win32 hung-window detection (3 consecutive ticks = 18s)
                        let is_hung = window_manager::is_window_hung(hwnd);
                        let hung_ticks = {
                            let state = app.state::<AppState>();
                            state.watchdog.record_hung_tick(sess.pid, is_hung)
                        };
                        if hung_ticks >= 3 {
                            let reason = "Window froze (Not Responding)".to_string();
                            let _ = window_manager::close_process(sess.pid);
                            {
                                let state = app.state::<AppState>();
                                state
                                    .watchdog
                                    .queue_rejoin_from_session(sess.pid, reason.clone());
                                state.clear_account_ingame_presence_if_untracked(
                                    Some(&app),
                                    &sess.account_id,
                                );
                                state.activity_log.record(
                                    Some(&app),
                                    "warn",
                                    "disconnect",
                                    Some(sess.username.clone()),
                                    Some(sess.target.place_id.clone()),
                                    format!(
                                        "@{} window froze (Not Responding) — restarting",
                                        sess.username
                                    ),
                                );
                            }
                            let _ = app.emit(
                                "watchdog-event",
                                WatchdogEvent {
                                    account_id: sess.account_id.clone(),
                                    username: sess.username.clone(),
                                    place_id: sess.target.place_id.clone(),
                                    status: "rejoining".to_string(),
                                    message: format!(
                                        "Auto-Rejoin: @{} — {} — queuing rejoin...",
                                        sess.username, reason
                                    ),
                                },
                            );
                            continue;
                        }
                    }

                    continue;
                }

                // 2. Exited PID detection
                if sess.auto_rejoin {
                    let state = app.state::<AppState>();
                    state
                        .watchdog
                        .queue_rejoin_from_session(sess.pid, "Client closed unexpectedly".to_string());
                    state.clear_account_ingame_presence_if_untracked(
                        Some(&app),
                        &sess.account_id,
                    );
                    state.activity_log.record(
                        Some(&app),
                        "warn",
                        "disconnect",
                        Some(sess.username.clone()),
                        Some(sess.target.place_id.clone()),
                        format!(
                            "@{} client exited unexpectedly — queuing Auto-Rejoin",
                            sess.username
                        ),
                    );
                } else {
                    let state = app.state::<AppState>();
                    state.watchdog.mark_manually_closed(sess.pid);
                    state.clear_account_ingame_presence_if_untracked(
                        Some(&app),
                        &sess.account_id,
                    );
                    state.activity_log.record(
                        Some(&app),
                        "warn",
                        "disconnect",
                        Some(sess.username.clone()),
                        Some(sess.target.place_id.clone()),
                        format!(
                            "@{} client closed unexpectedly (Auto-Rejoin off)",
                            sess.username
                        ),
                    );
                }
            }

            // 1c. Batched Roblox Presence backup check (every 5th tick = ~30s)
            if tick_count % 5 == 0 && auto_rejoin_on_disconnect {
                let is_offline = {
                    let state = app.state::<AppState>();
                    state.watchdog.is_network_offline()
                };
                if !is_offline {
                    let alive_guarded: Vec<TrackedSession> = {
                        let state = app.state::<AppState>();
                        state
                            .watchdog
                            .snapshot()
                            .into_iter()
                            .filter(|s| {
                                s.auto_rejoin && s.user_id > 0 && alive_pids.contains(&s.pid)
                            })
                            .collect()
                    };

                    if !alive_guarded.is_empty() {
                        let mut seen_uids = HashSet::new();
                        let user_ids: Vec<u64> = alive_guarded
                            .iter()
                            .filter_map(|s| {
                                if seen_uids.insert(s.user_id) {
                                    Some(s.user_id)
                                } else {
                                    None
                                }
                            })
                            .collect();

                        let auth_cookie: Option<Zeroizing<String>> = {
                            let state = app.state::<AppState>();
                            let store = state.store.lock().unwrap();
                            store
                                .accounts
                                .iter()
                                .find(|a| a.is_valid)
                                .and_then(|a| dpapi::decrypt_string(&a.cookie_encrypted).ok())
                                .map(Zeroizing::new)
                        };

                        if let Ok(presences) = roblox_api::fetch_presences(
                            &user_ids,
                            auth_cookie.as_deref().map(String::as_str),
                        )
                        .await
                        {
                            drop(auth_cookie);
                            for sess in &alive_guarded {
                                if let Some(p) = presences.iter().find(|p| p.user_id == sess.user_id)
                                {
                                    let in_game = p.user_presence_type == 2;
                                    let non_ingame_ticks = {
                                        let state = app.state::<AppState>();
                                        state
                                            .watchdog
                                            .record_presence_result(sess.pid, in_game)
                                            .unwrap_or(0)
                                    };
                                    if non_ingame_ticks >= PRESENCE_NON_INGAME_THRESHOLD {
                                        let reason =
                                            "Disconnected (left in-game presence)".to_string();
                                        let _ = window_manager::close_process(sess.pid);
                                        {
                                            let state = app.state::<AppState>();
                                            state.watchdog.queue_rejoin_from_session(
                                                sess.pid,
                                                reason.clone(),
                                            );
                                            state.clear_account_ingame_presence_if_untracked(
                                                Some(&app),
                                                &sess.account_id,
                                            );
                                            state.activity_log.record(
                                                Some(&app),
                                                "warn",
                                                "disconnect",
                                                Some(sess.username.clone()),
                                                Some(sess.target.place_id.clone()),
                                                format!(
                                                    "@{} disconnected (left in-game presence) — restarting",
                                                    sess.username
                                                ),
                                            );
                                        }
                                        let _ = app.emit(
                                            "watchdog-event",
                                            WatchdogEvent {
                                                account_id: sess.account_id.clone(),
                                                username: sess.username.clone(),
                                                place_id: sess.target.place_id.clone(),
                                                status: "rejoining".to_string(),
                                                message: format!(
                                                    "Auto-Rejoin: @{} — {} — queuing rejoin...",
                                                    sess.username, reason
                                                ),
                                            },
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 3. Network Recovery Queue Processing (`pending_rejoins`)
            let mut launched_any_this_tick = false;
            let initial_pending = {
                let state = app.state::<AppState>();
                state.watchdog.snapshot_pending()
            };

            if initial_pending.is_empty() {
                let state = app.state::<AppState>();
                if state.watchdog.is_network_offline() {
                    state.watchdog.set_network_offline(false);
                }
            } else {
                let online = roblox_api::check_roblox_connectivity().await;
                if !online {
                    let was_offline = {
                        let state = app.state::<AppState>();
                        state.watchdog.set_network_offline(true)
                    };
                    if !was_offline {
                        {
                            let state = app.state::<AppState>();
                            state.activity_log.record(
                                Some(&app),
                                "warn",
                                "rejoin",
                                None,
                                None,
                                format!(
                                    "Network offline — holding {} client(s) in rejoin queue",
                                    initial_pending.len()
                                ),
                            );
                        }
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: String::new(),
                                username: String::new(),
                                place_id: String::new(),
                                status: "offline".to_string(),
                                message: format!(
                                    "Network offline — waiting for internet to rejoin {} queued client(s)...",
                                    initial_pending.len()
                                ),
                            },
                        );
                    }
                } else {
                    let was_offline = {
                        let state = app.state::<AppState>();
                        state.watchdog.set_network_offline(false)
                    };
                    if was_offline {
                        {
                            let state = app.state::<AppState>();
                            state.activity_log.record(
                                Some(&app),
                                "info",
                                "rejoin",
                                None,
                                None,
                                format!(
                                    "Internet restored — rejoining {} queued client(s)",
                                    initial_pending.len()
                                ),
                            );
                        }
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: String::new(),
                                username: String::new(),
                                place_id: String::new(),
                                status: "rejoining".to_string(),
                                message: format!(
                                    "Internet restored — rejoining {} queued Roblox client(s)...",
                                    initial_pending.len()
                                ),
                            },
                        );
                        tokio::time::sleep(Duration::from_secs(3)).await;
                    }

                    // Re-snapshot in case user cleared or manually relaunched during settle wait
                    let ready_items: Vec<PendingRejoin> = {
                        let state = app.state::<AppState>();
                        state
                            .watchdog
                            .snapshot_pending()
                            .into_iter()
                            .filter(|item| {
                                item.last_attempt
                                    .map(|t| t.elapsed() >= REJOIN_COOLDOWN)
                                    .unwrap_or(true)
                            })
                            .collect()
                    };

                    for item in ready_items {
                        if launched_any_this_tick && launch_delay_ms > 0 {
                            tokio::time::sleep(Duration::from_millis(launch_delay_ms)).await;
                        }

                        // Ensure this item wasn't cancelled while staggering
                        {
                            let state = app.state::<AppState>();
                            if !state.watchdog.has_pending(&item.account_id) {
                                continue;
                            }
                        }

                        let enc_cookie = {
                            let state = app.state::<AppState>();
                            let store = state.store.lock().unwrap();
                            store
                                .accounts
                                .iter()
                                .find(|a| a.id == item.account_id && !a.finished && !a.is_banned)
                                .map(|a| a.cookie_encrypted.clone())
                        };

                        let Some(enc_cookie) = enc_cookie else {
                            let state = app.state::<AppState>();
                            state.watchdog.remove_pending_by_account(&item.account_id);
                            continue;
                        };

                        let mut target = item.target.clone();
                        let mut next_job_attempts = item.job_rejoin_attempts;
                        let mut effective_reason = item.reason.clone();

                        if rejoin_fallback_public
                            && target.job_id.is_some()
                            && item.job_rejoin_attempts >= 2
                        {
                            target.job_id = None;
                            next_job_attempts = 0;
                            effective_reason =
                                "Falling back from unavailable Job ID to public server".to_string();
                            {
                                let state = app.state::<AppState>();
                                state.activity_log.record(
                                    Some(&app),
                                    "info",
                                    "rejoin",
                                    Some(item.username.clone()),
                                    Some(target.place_id.clone()),
                                    format!(
                                        "@{} Job ID unavailable — falling back to public server",
                                        item.username
                                    ),
                                );
                            }
                            let _ = app.emit(
                                "watchdog-event",
                                WatchdogEvent {
                                    account_id: item.account_id.clone(),
                                    username: item.username.clone(),
                                    place_id: target.place_id.clone(),
                                    status: "rejoining".to_string(),
                                    message: format!(
                                        "Auto-Rejoin: @{} — Falling back from unavailable Job ID to public server",
                                        item.username
                                    ),
                                },
                            );
                        } else if target.job_id.is_some() {
                            next_job_attempts = next_job_attempts.saturating_add(1);
                        }

                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: item.account_id.clone(),
                                username: item.username.clone(),
                                place_id: target.place_id.clone(),
                                status: "rejoining".to_string(),
                                message: format!(
                                    "Auto-Rejoin: @{} ({}) — relaunching Place {}...",
                                    item.username, effective_reason, target.place_id
                                ),
                            },
                        );

                        if auto_close {
                            let state = app.state::<AppState>();
                            let _ = state.multi_engine.sweep_singleton_handles();
                        }
                        if multi_enabled {
                            let state = app.state::<AppState>();
                            state.multi_engine.ensure_claimed(auto_close);
                        }

                        let pids_before: HashSet<u32> =
                            window_manager::list_roblox_pids().into_iter().collect();
                        let logs_before = roblox_logs::snapshot_player_logs();

                        let relaunch_res: Result<(), ApiError> = async {
                            let cookie = Zeroizing::new(
                                dpapi::decrypt_string(&enc_cookie).map_err(ApiError::Transient)?,
                            );
                            let ticket = roblox_api::get_auth_ticket(&cookie).await?;
                            drop(cookie);
                            let uri = roblox_api::build_roblox_launch_uri(&ticket, &target)
                                .map_err(ApiError::Transient)?;
                            window_manager::open_roblox_uri(&uri).map_err(ApiError::Transient)?;
                            Ok(())
                        }
                        .await;

                        match relaunch_res {
                            Ok(()) => {
                                {
                                    let state = app.state::<AppState>();
                                    state.watchdog.remove_pending_by_account(&item.account_id);
                                }
                                discord_rpc::sync_discord_game_for_place(
                                    app.clone(),
                                    target.place_id.clone(),
                                );
                                let next_count = item.relaunch_count + 1;
                                {
                                    let state = app.state::<AppState>();
                                    state.activity_log.record(
                                        Some(&app),
                                        "success",
                                        "rejoin",
                                        Some(item.username.clone()),
                                        Some(target.place_id.clone()),
                                        format!(
                                            "Auto-Rejoin relaunched @{} into Place {} (attempt #{})",
                                            item.username, target.place_id, next_count
                                        ),
                                    );
                                }
                                spawn_pid_attacher(
                                    app.clone(),
                                    pids_before,
                                    logs_before,
                                    item.account_id.clone(),
                                    item.user_id,
                                    item.username.clone(),
                                    target.clone(),
                                    true,
                                    auto_tag,
                                    next_count,
                                    Some(effective_reason),
                                    next_job_attempts,
                                );
                                let _ = app.emit(
                                    "watchdog-event",
                                    WatchdogEvent {
                                        account_id: item.account_id.clone(),
                                        username: item.username.clone(),
                                        place_id: target.place_id.clone(),
                                        status: "rejoined".to_string(),
                                        message: format!(
                                            "Auto-Rejoin: @{} relaunched (attempt #{})",
                                            item.username, next_count
                                        ),
                                    },
                                );
                                launched_any_this_tick = true;
                            }
                            Err(ApiError::AuthFailed(e)) => {
                                {
                                    let state = app.state::<AppState>();
                                    state.watchdog.remove_pending_by_account(&item.account_id);
                                    {
                                        let mut store = state.store.lock().unwrap();
                                        if let Some(acc) = store
                                            .accounts
                                            .iter_mut()
                                            .find(|a| a.id == item.account_id)
                                        {
                                            acc.is_valid = false;
                                            let _ = storage::save_store(&store);
                                        }
                                    }
                                    state.activity_log.record(
                                        Some(&app),
                                        "warn",
                                        "account",
                                        Some(item.username.clone()),
                                        None,
                                        format!(
                                            "Cookie expired for @{} — re-login required",
                                            item.username
                                        ),
                                    );
                                    state.activity_log.record(
                                        Some(&app),
                                        "error",
                                        "rejoin",
                                        Some(item.username.clone()),
                                        Some(target.place_id.clone()),
                                        format!(
                                            "Auto-Rejoin stopped for @{} (cookie expired): {}",
                                            item.username, e
                                        ),
                                    );
                                }
                                let _ = app.emit(
                                    "watchdog-event",
                                    WatchdogEvent {
                                        account_id: item.account_id.clone(),
                                        username: item.username.clone(),
                                        place_id: target.place_id.clone(),
                                        status: "error".to_string(),
                                        message: format!(
                                            "Auto-Rejoin stopped for @{} (re-login required): {}",
                                            item.username, e
                                        ),
                                    },
                                );
                            }
                            Err(ApiError::Transient(e)) => {
                                // Check whether internet dropped mid-rejoin before burning a retry
                                let still_online = roblox_api::check_roblox_connectivity().await;
                                if !still_online {
                                    let was_off = {
                                        let state = app.state::<AppState>();
                                        state.watchdog.set_network_offline(true)
                                    };
                                    if !was_off {
                                        {
                                            let state = app.state::<AppState>();
                                            state.activity_log.record(
                                                Some(&app),
                                                "warn",
                                                "rejoin",
                                                None,
                                                None,
                                                "Network offline mid-rejoin — holding queued clients in rejoin queue",
                                            );
                                        }
                                        let _ = app.emit(
                                            "watchdog-event",
                                            WatchdogEvent {
                                                account_id: item.account_id.clone(),
                                                username: item.username.clone(),
                                                place_id: target.place_id.clone(),
                                                status: "offline".to_string(),
                                                message: "Internet connection dropped mid-rejoin — waiting for network to return...".to_string(),
                                            },
                                        );
                                    }
                                    break;
                                }

                                let failures = item.consecutive_failures.saturating_add(1);
                                if failures >= MAX_REJOIN_FAILURES {
                                    let state = app.state::<AppState>();
                                    state.watchdog.remove_pending_by_account(&item.account_id);
                                    state.activity_log.record(
                                        Some(&app),
                                        "error",
                                        "rejoin",
                                        Some(item.username.clone()),
                                        Some(target.place_id.clone()),
                                        format!(
                                            "Auto-Rejoin stopped for @{} after {} consecutive failures: {}",
                                            item.username, failures, e
                                        ),
                                    );
                                    let _ = app.emit(
                                        "watchdog-event",
                                        WatchdogEvent {
                                            account_id: item.account_id.clone(),
                                            username: item.username.clone(),
                                            place_id: target.place_id.clone(),
                                            status: "error".to_string(),
                                            message: format!(
                                                "Auto-Rejoin stopped for @{} after {} consecutive failures: {}",
                                                item.username, failures, e
                                            ),
                                        },
                                    );
                                } else {
                                    let state = app.state::<AppState>();
                                    state
                                        .watchdog
                                        .update_pending_failure(&item.account_id, failures);
                                    state.activity_log.record(
                                        Some(&app),
                                        "warn",
                                        "rejoin",
                                        Some(item.username.clone()),
                                        Some(target.place_id.clone()),
                                        format!(
                                            "Auto-Rejoin failed for @{} ({}/{} — will retry): {}",
                                            item.username, failures, MAX_REJOIN_FAILURES, e
                                        ),
                                    );
                                    let _ = app.emit(
                                        "watchdog-event",
                                        WatchdogEvent {
                                            account_id: item.account_id.clone(),
                                            username: item.username.clone(),
                                            place_id: target.place_id.clone(),
                                            status: "error".to_string(),
                                            message: format!(
                                                "Auto-Rejoin failed for @{} ({}/{} — will retry): {}",
                                                item.username, failures, MAX_REJOIN_FAILURES, e
                                            ),
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
            }

            // Keep Discord Rich Presence live even when minimized to System Tray
            let place_to_sync: Option<String> = {
                let state = app.state::<AppState>();
                let multi_on = state.multi_engine.get_status().enabled;
                let summary = state.watchdog.get_watchdog_summary();
                let prev = state.discord_rpc.get_status();

                let mut pending_sync = None;
                if alive_pids.is_empty() {
                    if !launched_any_this_tick && !state.watchdog.has_pending_claims() {
                        state.discord_rpc.set_current_game(None, None);
                    }
                } else if !state.discord_rpc.has_current_game() {
                    if let Some(sess) = tracked.iter().find(|s| alive_pids.contains(&s.pid)) {
                        pending_sync = Some(sess.target.place_id.clone());
                    }
                }

                if prev.enabled {
                    state.sync_discord_presence(
                        alive_pids.len(),
                        summary.guarded_count,
                        multi_on,
                    );
                }
                pending_sync
            };
            if let Some(pid_to_sync) = place_to_sync {
                discord_rpc::sync_discord_game_for_place(app.clone(), pid_to_sync);
            }
        }
    });
}
