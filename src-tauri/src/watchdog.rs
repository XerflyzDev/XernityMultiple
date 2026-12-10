use crate::dpapi;
use crate::roblox_api::{self, ApiError, ParsedLaunchTarget};
use crate::storage;
use crate::window_manager;
use crate::AppState;
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

const MAX_REJOIN_FAILURES: u32 = 5;

#[derive(Debug, Clone)]
pub struct TrackedSession {
    pub pid: u32,
    pub account_id: String,
    pub username: String,
    pub target: ParsedLaunchTarget,
    pub auto_rejoin: bool,
    pub relaunch_count: u32,
    pub consecutive_failures: u32,
    pub last_launch: Instant,
    pub tagged_window: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchdogEvent {
    pub account_id: String,
    pub username: String,
    pub place_id: String,
    pub status: String, // "tagged" | "rejoining" | "rejoined" | "error"
    pub message: String,
}

#[derive(Default)]
struct ClaimQueue {
    next_seq: u64,
    pending: VecDeque<u64>,
}

pub struct WatchdogTracker {
    /// Active PID -> TrackedSession
    sessions: Mutex<HashMap<u32, TrackedSession>>,
    /// Serializes PID claiming across concurrent launches so two launches never swap PIDs
    claim_queue: Mutex<ClaimQueue>,
}

impl WatchdogTracker {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            claim_queue: Mutex::new(ClaimQueue::default()),
        }
    }

    pub fn enqueue_claim(&self) -> u64 {
        let mut q = self.claim_queue.lock().unwrap();
        q.next_seq = q.next_seq.wrapping_add(1).max(1);
        let seq = q.next_seq;
        q.pending.push_back(seq);
        seq
    }

    pub fn cancel_pending_claim(&self, seq: u64) {
        let mut q = self.claim_queue.lock().unwrap();
        q.pending.retain(|&s| s != seq);
    }

    /// Atomically checks if `seq` is at the front of the launch queue and claims the first
    /// untracked `RobloxPlayerBeta.exe` PID not in `known_pids_before`.
    #[allow(clippy::too_many_arguments)]
    pub fn try_claim_pid(
        &self,
        seq: u64,
        known_pids_before: &HashSet<u32>,
        account_id: &str,
        username: &str,
        target: &ParsedLaunchTarget,
        auto_rejoin: bool,
        relaunch_count: u32,
    ) -> Option<u32> {
        let mut q = self.claim_queue.lock().unwrap();
        if q.pending.front().copied() != Some(seq) {
            return None;
        }

        let current = window_manager::list_roblox_pids();
        let mut map = self.sessions.lock().unwrap();
        let new_pid = current
            .into_iter()
            .find(|pid| !known_pids_before.contains(pid) && !map.contains_key(pid))?;

        // Remove any stale entries for the same account_id
        map.retain(|_, s| s.account_id != account_id);
        map.insert(
            new_pid,
            TrackedSession {
                pid: new_pid,
                account_id: account_id.to_string(),
                username: username.to_string(),
                target: target.clone(),
                auto_rejoin,
                relaunch_count,
                consecutive_failures: 0,
                last_launch: Instant::now(),
                tagged_window: false,
            },
        );
        q.pending.pop_front();
        Some(new_pid)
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
            }
            return true;
        }
        false
    }

    pub fn record_rejoin_failure(&self, pid: u32) -> u32 {
        let mut map = self.sessions.lock().unwrap();
        if let Some(s) = map.get_mut(&pid) {
            s.consecutive_failures = s.consecutive_failures.saturating_add(1);
            s.last_launch = Instant::now();
            return s.consecutive_failures;
        }
        MAX_REJOIN_FAILURES
    }

    pub fn mark_manually_closed(&self, pid: u32) {
        self.sessions.lock().unwrap().remove(&pid);
    }

    pub fn clear_all(&self) {
        self.sessions.lock().unwrap().clear();
    }

    pub fn mark_tagged(&self, pid: u32) {
        if let Some(s) = self.sessions.lock().unwrap().get_mut(&pid) {
            s.tagged_window = true;
        }
    }

    pub fn snapshot(&self) -> Vec<TrackedSession> {
        self.sessions.lock().unwrap().values().cloned().collect()
    }
}

/// Watches for a newly spawned `RobloxPlayerBeta.exe` PID after launching `username`,
/// binds it in `WatchdogTracker` in serialized FIFO order, and auto-tags its window title
/// to `@{username} — Roblox`.
#[allow(clippy::too_many_arguments)]
pub fn spawn_pid_attacher(
    app: AppHandle,
    known_pids_before: HashSet<u32>,
    account_id: String,
    username: String,
    target: ParsedLaunchTarget,
    auto_rejoin: bool,
    auto_tag: bool,
    relaunch_count: u32,
) {
    let claim_seq = {
        let state = app.state::<AppState>();
        state.watchdog.enqueue_claim()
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
                &account_id,
                &username,
                &target,
                auto_rejoin,
                relaunch_count,
            ) {
                bound_pid = Some(pid);
                break;
            }
        }

        let Some(pid) = bound_pid else {
            let state = app.state::<AppState>();
            state.watchdog.cancel_pending_claim(claim_seq);
            let _ = app.emit(
                "watchdog-event",
                WatchdogEvent {
                    account_id,
                    username: username.clone(),
                    place_id: target.place_id,
                    status: "error".to_string(),
                    message: format!(
                        "Timed out waiting for Roblox client to start for @{}",
                        username
                    ),
                },
            );
            return;
        };

        if !auto_tag {
            return;
        }

        // Wait up to 25 more seconds for the process to create its visible HWND, then rename title
        for _ in 0..25 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let instances = window_manager::list_roblox_instances();
            if let Some(inst) = instances.into_iter().find(|i| i.pid == pid && i.hwnd != 0) {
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
                    break;
                }
            }
        }
    });
}

/// Long-running Watchdog loop that checks tracked Roblox sessions every 6 seconds.
/// If a session with `auto_rejoin == true` exits unexpectedly, it automatically relaunches it.
pub fn start_watchdog_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(6)).await;

            let alive_pids: HashSet<u32> = window_manager::list_roblox_pids().into_iter().collect();
            let tracked = {
                let state = app.state::<AppState>();
                state.watchdog.snapshot()
            };

            // Keep Discord Rich Presence live even when minimized to System Tray
            {
                let state = app.state::<AppState>();
                let multi_on = state.multi_engine.get_status().enabled;
                let guarded_count = tracked
                    .iter()
                    .filter(|s| s.auto_rejoin && alive_pids.contains(&s.pid))
                    .count();
                let prev = state.discord_rpc.get_status();
                if prev.enabled {
                    state.sync_discord_presence(alive_pids.len(), guarded_count, multi_on);
                }
            }

            let (auto_close, auto_tag) = {
                let state = app.state::<AppState>();
                let st = state.store.lock().unwrap();
                (
                    st.settings.auto_close_singleton_handles,
                    st.settings.auto_tag_window_title,
                )
            };

            for sess in tracked {
                if alive_pids.contains(&sess.pid) {
                    // Re-apply window tag if Roblox reset its own title back to "Roblox"
                    if auto_tag && !sess.tagged_window {
                        let instances = window_manager::list_roblox_instances();
                        if let Some(inst) =
                            instances.into_iter().find(|i| i.pid == sess.pid && i.hwnd != 0)
                        {
                            let desired = format!("@{} — Roblox", sess.username);
                            if window_manager::set_window_title(inst.hwnd, &desired).is_ok() {
                                let state = app.state::<AppState>();
                                state.watchdog.mark_tagged(sess.pid);
                            }
                        }
                    }
                    continue;
                }

                // Respect per-instance auto_rejoin setting strictly
                if !sess.auto_rejoin {
                    let state = app.state::<AppState>();
                    state.watchdog.mark_manually_closed(sess.pid);
                    continue;
                }

                // Cooldown guard so we don't spin-loop; keep session guarded until cooldown expires
                if sess.last_launch.elapsed() < Duration::from_secs(18) {
                    continue;
                }

                let enc_cookie = {
                    let state = app.state::<AppState>();
                    let store = state.store.lock().unwrap();
                    store
                        .accounts
                        .iter()
                        .find(|a| a.id == sess.account_id)
                        .map(|a| a.cookie_encrypted.clone())
                };

                let Some(enc_cookie) = enc_cookie else {
                    let state = app.state::<AppState>();
                    state.watchdog.mark_manually_closed(sess.pid);
                    continue;
                };

                let _ = app.emit(
                    "watchdog-event",
                    WatchdogEvent {
                        account_id: sess.account_id.clone(),
                        username: sess.username.clone(),
                        place_id: sess.target.place_id.clone(),
                        status: "rejoining".to_string(),
                        message: format!(
                            "Auto-Rejoin: @{} disconnected — relaunching Place {}...",
                            sess.username, sess.target.place_id
                        ),
                    },
                );

                if auto_close {
                    let state = app.state::<AppState>();
                    let _ = state.multi_engine.sweep_singleton_handles();
                }

                let (multi_enabled, auto_close) = {
                    let state = app.state::<AppState>();
                    let store = state.store.lock().unwrap();
                    (
                        store.settings.multi_roblox_enabled,
                        store.settings.auto_close_singleton_handles,
                    )
                };
                if multi_enabled {
                    let state = app.state::<AppState>();
                    state.multi_engine.ensure_claimed(auto_close);
                }

                let pids_before: HashSet<u32> =
                    window_manager::list_roblox_pids().into_iter().collect();

                let relaunch_res: Result<(), ApiError> = async {
                    let cookie = Zeroizing::new(
                        dpapi::decrypt_string(&enc_cookie).map_err(ApiError::Transient)?,
                    );
                    let ticket = roblox_api::get_auth_ticket(&cookie).await?;
                    drop(cookie);
                    let uri = roblox_api::build_roblox_launch_uri(&ticket, &sess.target)
                        .map_err(ApiError::Transient)?;
                    window_manager::open_roblox_uri(&uri).map_err(ApiError::Transient)?;
                    Ok(())
                }
                .await;

                match relaunch_res {
                    Ok(()) => {
                        {
                            let state = app.state::<AppState>();
                            state.watchdog.mark_manually_closed(sess.pid);
                        }
                        let next_count = sess.relaunch_count + 1;
                        spawn_pid_attacher(
                            app.clone(),
                            pids_before,
                            sess.account_id.clone(),
                            sess.username.clone(),
                            sess.target.clone(),
                            true,
                            auto_tag,
                            next_count,
                        );
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: sess.account_id.clone(),
                                username: sess.username.clone(),
                                place_id: sess.target.place_id.clone(),
                                status: "rejoined".to_string(),
                                message: format!(
                                    "Auto-Rejoin: @{} relaunched (attempt #{})",
                                    sess.username, next_count
                                ),
                            },
                        );
                    }
                    Err(ApiError::AuthFailed(e)) => {
                        // Confirmed expired/invalid cookie: flip account is_valid = false and stop retrying
                        {
                            let state = app.state::<AppState>();
                            state.watchdog.mark_manually_closed(sess.pid);
                            let mut store = state.store.lock().unwrap();
                            if let Some(acc) =
                                store.accounts.iter_mut().find(|a| a.id == sess.account_id)
                            {
                                acc.is_valid = false;
                                let _ = storage::save_store(&store);
                            }
                        }
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: sess.account_id.clone(),
                                username: sess.username.clone(),
                                place_id: sess.target.place_id.clone(),
                                status: "error".to_string(),
                                message: format!(
                                    "Auto-Rejoin stopped for @{} (re-login required): {}",
                                    sess.username, e
                                ),
                            },
                        );
                    }
                    Err(ApiError::Transient(e)) => {
                        let failures = {
                            let state = app.state::<AppState>();
                            state.watchdog.record_rejoin_failure(sess.pid)
                        };
                        if failures >= MAX_REJOIN_FAILURES {
                            let state = app.state::<AppState>();
                            state.watchdog.mark_manually_closed(sess.pid);
                            let _ = app.emit(
                                "watchdog-event",
                                WatchdogEvent {
                                    account_id: sess.account_id.clone(),
                                    username: sess.username.clone(),
                                    place_id: sess.target.place_id.clone(),
                                    status: "error".to_string(),
                                    message: format!(
                                        "Auto-Rejoin stopped for @{} after {} consecutive failures: {}",
                                        sess.username, failures, e
                                    ),
                                },
                            );
                        } else {
                            // Keep session guarded and retry after cooldown
                            let _ = app.emit(
                                "watchdog-event",
                                WatchdogEvent {
                                    account_id: sess.account_id.clone(),
                                    username: sess.username.clone(),
                                    place_id: sess.target.place_id.clone(),
                                    status: "error".to_string(),
                                    message: format!(
                                        "Auto-Rejoin failed for @{} ({}/{} — will retry): {}",
                                        sess.username, failures, MAX_REJOIN_FAILURES, e
                                    ),
                                },
                            );
                        }
                    }
                }
            }
        }
    });
}
