use crate::dpapi;
use crate::roblox_api::{self, ParsedLaunchTarget};
use crate::window_manager;
use crate::AppState;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone)]
pub struct TrackedSession {
    pub pid: u32,
    pub account_id: String,
    pub username: String,
    pub target: ParsedLaunchTarget,
    pub auto_rejoin: bool,
    pub relaunch_count: u32,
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

pub struct WatchdogTracker {
    /// Active PID -> TrackedSession
    sessions: Mutex<HashMap<u32, TrackedSession>>,
}

impl WatchdogTracker {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
        }
    }

    pub fn register_pid(&self, session: TrackedSession) {
        let mut map = self.sessions.lock().unwrap();
        // Remove stale entries for the same account_id
        map.retain(|_, s| s.account_id != session.account_id);
        map.insert(session.pid, session);
    }

    pub fn get_by_pid(&self, pid: u32) -> Option<TrackedSession> {
        self.sessions.lock().unwrap().get(&pid).cloned()
    }

    pub fn set_auto_rejoin_for_pid(&self, pid: u32, enabled: bool) -> bool {
        let mut map = self.sessions.lock().unwrap();
        if let Some(s) = map.get_mut(&pid) {
            s.auto_rejoin = enabled;
            return true;
        }
        false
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
/// binds it in `WatchdogTracker`, and auto-tags its window title to `@{username} — Roblox`.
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
    tokio::spawn(async move {
        let mut bound_pid: Option<u32> = None;

        // Wait up to 25 seconds for RobloxPlayerBeta.exe to spawn
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let current = window_manager::list_roblox_pids();
            let already_tracked: HashSet<u32> = {
                let state = app.state::<AppState>();
                state
                    .watchdog
                    .snapshot()
                    .into_iter()
                    .map(|s| s.pid)
                    .collect()
            };

            if let Some(&new_pid) = current
                .iter()
                .find(|pid| !known_pids_before.contains(pid) && !already_tracked.contains(pid))
            {
                bound_pid = Some(new_pid);
                let state = app.state::<AppState>();
                state.watchdog.register_pid(TrackedSession {
                    pid: new_pid,
                    account_id: account_id.clone(),
                    username: username.clone(),
                    target: target.clone(),
                    auto_rejoin,
                    relaunch_count,
                    last_launch: Instant::now(),
                    tagged_window: false,
                });
                break;
            }
        }

        let Some(pid) = bound_pid else {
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
                let total_accounts = state.store.lock().unwrap().accounts.len();
                let multi_on = state.multi_engine.get_status().enabled;
                let guarded_count = tracked
                    .iter()
                    .filter(|s| s.auto_rejoin && alive_pids.contains(&s.pid))
                    .count();
                let prev = state.discord_rpc.get_status();
                if prev.enabled {
                    state.sync_discord_presence(
                        alive_pids.len(),
                        guarded_count,
                        total_accounts,
                        multi_on,
                    );
                }
            }

            let (global_auto_rejoin, auto_close, auto_tag, randomize_btid) = {
                let state = app.state::<AppState>();
                let st = state.store.lock().unwrap();
                (
                    st.settings.auto_rejoin_enabled,
                    st.settings.auto_close_singleton_handles,
                    st.settings.auto_tag_window_title,
                    st.settings.randomize_browser_tracker,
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

                // Process has exited! Remove stale PID entry first
                {
                    let state = app.state::<AppState>();
                    state.watchdog.mark_manually_closed(sess.pid);
                }

                if !(sess.auto_rejoin || global_auto_rejoin) {
                    continue;
                }

                // Cooldown guard so we don't spin-loop if launch fails immediately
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

                let pids_before: HashSet<u32> =
                    window_manager::list_roblox_pids().into_iter().collect();

                let relaunch_res: Result<(), String> = async {
                    let cookie = dpapi::decrypt_string(&enc_cookie)?;
                    let ticket = roblox_api::get_auth_ticket(&cookie).await?;
                    let uri =
                        roblox_api::build_roblox_launch_uri(&ticket, &sess.target, randomize_btid);
                    window_manager::open_roblox_uri(&uri)?;
                    Ok(())
                }
                .await;

                match relaunch_res {
                    Ok(()) => {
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
                    Err(e) => {
                        let _ = app.emit(
                            "watchdog-event",
                            WatchdogEvent {
                                account_id: sess.account_id.clone(),
                                username: sess.username.clone(),
                                place_id: sess.target.place_id.clone(),
                                status: "error".to_string(),
                                message: format!(
                                    "Auto-Rejoin failed for @{}: {}",
                                    sess.username, e
                                ),
                            },
                        );
                    }
                }
            }
        }
    });
}
