use crate::roblox_api;
use crate::storage;
use crate::AppState;
use serde::Serialize;
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

static IN_FLIGHT_PLACE_SYNCS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

const DISCORD_CLIENT_ID: &str = "1580542544121438255";
const DEFAULT_LARGE_IMAGE: &str =
    "https://raw.githubusercontent.com/XerflyzDev/XernityMultiple/main/src-tauri/icons/icon-1024.png";
const LARGE_TEXT: &str = "XernityMultiple — Roblox Multi-Instance";
const GITHUB_BUTTON_LABEL: &str = "XernityMultiple on GitHub";
const GITHUB_URL: &str = "https://github.com/XerflyzDev/XernityMultiple";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordRpcStatus {
    pub enabled: bool,
    pub connected: bool,
    pub state: String, // "waiting" | "connected" | "error"
    pub message: String,
    pub details_preview: String,
    pub state_preview: String,
}

#[derive(Debug, Clone, Default)]
pub struct PresenceContext {
    pub active_clients: usize,
    pub guarded_clients: usize,
    pub multi_roblox_on: bool,
    pub current_game_name: Option<String>,
    pub current_game_icon: Option<String>,
}

pub struct DiscordRpcManager {
    context: Arc<Mutex<PresenceContext>>,
    status: Arc<Mutex<DiscordRpcStatus>>,
    start_epoch: u64,
    dirty: Arc<Mutex<bool>>,
    reconnect_requested: Arc<AtomicBool>,
}

impl DiscordRpcManager {
    pub fn new() -> Self {
        let start_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let initial_ctx = PresenceContext::default();
        let (details_preview, state_preview) = Self::build_activity_strings(&initial_ctx);

        let status = Arc::new(Mutex::new(DiscordRpcStatus {
            enabled: true,
            connected: false,
            state: "waiting".to_string(),
            message: "Waiting for Discord Desktop...".to_string(),
            details_preview,
            state_preview,
        }));

        let mgr = Self {
            context: Arc::new(Mutex::new(initial_ctx)),
            status,
            start_epoch,
            dirty: Arc::new(Mutex::new(true)),
            reconnect_requested: Arc::new(AtomicBool::new(false)),
        };

        mgr.spawn_worker();
        mgr
    }

    pub fn update_counts(
        &self,
        active_clients: usize,
        guarded_clients: usize,
        multi_roblox_on: bool,
    ) {
        let mut ctx = self.context.lock().unwrap();
        let changed = ctx.active_clients != active_clients
            || ctx.guarded_clients != guarded_clients
            || ctx.multi_roblox_on != multi_roblox_on;
        ctx.active_clients = active_clients;
        ctx.guarded_clients = guarded_clients;
        ctx.multi_roblox_on = multi_roblox_on;
        if changed {
            *self.dirty.lock().unwrap() = true;
        }
    }

    pub fn set_current_game(&self, name: Option<String>, icon: Option<String>) {
        let clean_name = name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let clean_icon = roblox_api::sanitize_asset_url(icon);
        let mut ctx = self.context.lock().unwrap();
        let changed = ctx.current_game_name != clean_name || ctx.current_game_icon != clean_icon;
        if changed {
            ctx.current_game_name = clean_name;
            ctx.current_game_icon = clean_icon;
            *self.dirty.lock().unwrap() = true;
        }
    }

    pub fn has_current_game(&self) -> bool {
        self.context
            .lock()
            .unwrap()
            .current_game_name
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    }

    pub fn force_reconnect(&self) {
        self.reconnect_requested.store(true, Ordering::Release);
        *self.dirty.lock().unwrap() = true;
    }

    pub fn get_status(&self) -> DiscordRpcStatus {
        self.status.lock().unwrap().clone()
    }

    fn build_activity_strings(ctx: &PresenceContext) -> (String, String) {
        let details = if let Some(ref game) = ctx.current_game_name {
            if !game.trim().is_empty() {
                format!("Playing {}", game.trim())
            } else if ctx.active_clients > 0 {
                format!(
                    "Running {} Roblox Client{}",
                    ctx.active_clients,
                    if ctx.active_clients == 1 { "" } else { "s" }
                )
            } else {
                "Roblox Multi-Instance Manager".to_string()
            }
        } else if ctx.active_clients > 0 {
            format!(
                "Running {} Roblox Client{}",
                ctx.active_clients,
                if ctx.active_clients == 1 { "" } else { "s" }
            )
        } else {
            "Roblox Multi-Instance Manager".to_string()
        };

        let mut parts: Vec<String> = Vec::new();
        parts.push(format!(
            "{} client{} active",
            ctx.active_clients,
            if ctx.active_clients == 1 { "" } else { "s" }
        ));
        if ctx.guarded_clients > 0 {
            parts.push(format!("{} Auto-Rejoin", ctx.guarded_clients));
        }
        if ctx.multi_roblox_on {
            parts.push("Multi-Roblox ON".to_string());
        } else {
            parts.push("Multi-Roblox OFF".to_string());
        }
        let state = parts.join(" · ");

        (details, state)
    }

    fn spawn_worker(&self) {
        let context_arc = Arc::clone(&self.context);
        let status_arc = Arc::clone(&self.status);
        let dirty_arc = Arc::clone(&self.dirty);
        let reconnect_arc = Arc::clone(&self.reconnect_requested);
        let start_epoch = self.start_epoch;

        std::thread::spawn(move || {
            let mut pipe: Option<DiscordIpcPipe> = None;
            let mut last_payload_sig = String::new();

            loop {
                let ctx = context_arc.lock().unwrap().clone();
                let is_dirty = {
                    let mut d = dirty_arc.lock().unwrap();
                    let val = *d;
                    *d = false;
                    val
                };
                if reconnect_arc.swap(false, Ordering::AcqRel) {
                    pipe = None;
                    last_payload_sig.clear();
                }

                let (details, state_text) = Self::build_activity_strings(&ctx);

                // Attempt connection if not connected
                if pipe.is_none() {
                    match DiscordIpcPipe::connect_and_handshake(DISCORD_CLIENT_ID) {
                        Ok(p) => {
                            pipe = Some(p);
                            last_payload_sig.clear();
                        }
                        Err(err) => {
                            let is_not_running = err.contains("Discord Desktop not detected");
                            *status_arc.lock().unwrap() = DiscordRpcStatus {
                                enabled: true,
                                connected: false,
                                state: if is_not_running {
                                    "waiting".to_string()
                                } else {
                                    "error".to_string()
                                },
                                message: err,
                                details_preview: details,
                                state_preview: state_text,
                            };
                            std::thread::sleep(Duration::from_secs(4));
                            continue;
                        }
                    }
                }

                // Build fixed, always-on SET_ACTIVITY payload
                let large_img = ctx
                    .current_game_icon
                    .as_deref()
                    .filter(|u| roblox_api::is_valid_roblox_asset_url(u))
                    .unwrap_or(DEFAULT_LARGE_IMAGE);

                let activity = serde_json::json!({
                    "details": details,
                    "state": state_text,
                    "assets": {
                        "large_image": large_img,
                        "large_text": LARGE_TEXT
                    },
                    "timestamps": {
                        "start": start_epoch
                    },
                    "buttons": [
                        {
                            "label": GITHUB_BUTTON_LABEL,
                            "url": GITHUB_URL
                        }
                    ]
                });

                let sig = activity.to_string();
                if is_dirty || sig != last_payload_sig {
                    if let Some(ref mut p) = pipe {
                        match p.set_activity(activity) {
                            Ok(()) => {
                                last_payload_sig = sig;
                                *status_arc.lock().unwrap() = DiscordRpcStatus {
                                    enabled: true,
                                    connected: true,
                                    state: "connected".to_string(),
                                    message: "Connected to Discord Desktop".to_string(),
                                    details_preview: details,
                                    state_preview: state_text,
                                };
                            }
                            Err(err) => {
                                pipe = None;
                                last_payload_sig.clear();
                                *status_arc.lock().unwrap() = DiscordRpcStatus {
                                    enabled: true,
                                    connected: false,
                                    state: "waiting".to_string(),
                                    message: format!("Reconnecting ({})", err),
                                    details_preview: details,
                                    state_preview: state_text,
                                };
                            }
                        }
                    }
                }

                std::thread::sleep(Duration::from_secs(3));
            }
        });
    }
}

/// Automatically syncs Discord Rich Presence game name & icon for a launched `place_id`.
/// Uses cached `recent_places` immediately when a real game name + icon already exist (zero latency);
/// otherwise spawns a background task to fetch `roblox_api::get_place_info`, update Discord RPC,
/// enrich `recent_places`, save the store, and emit `"recent-places-updated"`.
pub fn sync_discord_game_for_place(app: AppHandle, place_id: String) {
    let pid = place_id.trim().to_string();
    if pid.is_empty() {
        return;
    }

    let cached: Option<(String, Option<String>)> = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store
            .recent_places
            .iter()
            .find(|r| r.place_id == pid)
            .and_then(|r| {
                let name = r.name.trim();
                let is_real_name = !name.is_empty() && !name.starts_with("Place ");
                if is_real_name {
                    Some((name.to_string(), r.icon_url.clone()))
                } else {
                    None
                }
            })
    };

    if let Some((name, Some(icon_url))) = cached {
        let state = app.state::<AppState>();
        state
            .discord_rpc
            .set_current_game(Some(name), Some(icon_url));
        return;
    } else if let Some((name, None)) = cached {
        let state = app.state::<AppState>();
        state.discord_rpc.set_current_game(Some(name), None);
    }

    let in_flight = IN_FLIGHT_PLACE_SYNCS.get_or_init(|| Mutex::new(HashSet::new()));
    {
        let mut set = in_flight.lock().unwrap();
        if !set.insert(pid.clone()) {
            return;
        }
    }

    tauri::async_runtime::spawn(async move {
        let res = roblox_api::get_place_info(&pid).await;
        if let Some(set) = IN_FLIGHT_PLACE_SYNCS.get() {
            set.lock().unwrap().remove(&pid);
        }

        if let Ok(info) = res {
            let state = app.state::<AppState>();
            state
                .discord_rpc
                .set_current_game(Some(info.name.clone()), info.icon_url.clone());

            let updated_list = {
                let mut store = state.store.lock().unwrap();
                store.record_recent_place(
                    &info.place_id,
                    Some(info.name),
                    info.icon_url,
                    None,
                    None,
                    false,
                );
                let _ = storage::save_store(&store);
                store.recent_places.clone()
            };
            let _ = app.emit("recent-places-updated", &updated_list);
        }
    });
}

// ─── Minimal Native Windows Named Pipe Discord IPC Transport ─────────────────

struct DiscordIpcPipe {
    file: File,
}

impl DiscordIpcPipe {
    fn connect_and_handshake(client_id: &str) -> Result<Self, String> {
        let mut opened = None;
        for i in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{}", i);
            if let Ok(f) = OpenOptions::new().read(true).write(true).open(&path) {
                opened = Some(f);
                break;
            }
        }

        let file = opened.ok_or_else(|| {
            "Discord Desktop not detected — open Discord to display Rich Presence".to_string()
        })?;

        let mut conn = Self { file };

        let handshake = serde_json::json!({
            "v": 1,
            "client_id": client_id
        });
        conn.write_frame(0, &handshake)?;
        let (op, resp) = conn.read_frame()?;
        if op == 2 {
            let msg = resp
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("Invalid Discord Application Client ID");
            return Err(format!("Discord rejected handshake: {}", msg));
        }
        Ok(conn)
    }

    fn set_activity(&mut self, activity: serde_json::Value) -> Result<(), String> {
        let payload = serde_json::json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": activity
            },
            "nonce": Uuid::new_v4().to_string()
        });
        self.write_frame(1, &payload)?;
        let _ = self.read_frame()?;
        Ok(())
    }

    fn write_frame(&mut self, opcode: u32, payload: &serde_json::Value) -> Result<(), String> {
        let bytes = payload.to_string().into_bytes();
        let mut packet = Vec::with_capacity(8 + bytes.len());
        packet.extend_from_slice(&opcode.to_le_bytes());
        packet.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        packet.extend_from_slice(&bytes);
        self.file
            .write_all(&packet)
            .map_err(|e| format!("IPC write failed: {}", e))?;
        self.file
            .flush()
            .map_err(|e| format!("IPC flush failed: {}", e))?;
        Ok(())
    }

    fn read_frame(&mut self) -> Result<(u32, serde_json::Value), String> {
        let mut header = [0u8; 8];
        self.file
            .read_exact(&mut header)
            .map_err(|e| format!("IPC read header failed: {}", e))?;
        let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len > 1024 * 1024 {
            return Err("IPC frame too large".to_string());
        }
        let mut buf = vec![0u8; len];
        self.file
            .read_exact(&mut buf)
            .map_err(|e| format!("IPC read payload failed: {}", e))?;
        let val = serde_json::from_slice(&buf).unwrap_or(serde_json::Value::Null);
        Ok((opcode, val))
    }
}
