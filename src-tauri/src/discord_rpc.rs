use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub const DEFAULT_DISCORD_CLIENT_ID: &str = "1580542544121438255";
const DEFAULT_LARGE_IMAGE: &str =
    "https://raw.githubusercontent.com/XerflyzDev/XernityMultiple/main/src-tauri/icons/icon-1024.png";
const GITHUB_URL: &str = "https://github.com/XerflyzDev/XernityMultiple";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DiscordRpcConfig {
    pub enabled: bool,
    pub client_id: String,
    pub show_instance_count: bool,
    pub show_game_name: bool,
    pub show_elapsed_time: bool,
    pub show_github_button: bool,
    pub custom_details: String,
    pub custom_state: String,
}

impl Default for DiscordRpcConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            client_id: DEFAULT_DISCORD_CLIENT_ID.to_string(),
            show_instance_count: true,
            show_game_name: true,
            show_elapsed_time: true,
            show_github_button: true,
            custom_details: String::new(),
            custom_state: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordRpcStatus {
    pub enabled: bool,
    pub connected: bool,
    pub state: String, // "disabled" | "missing_client_id" | "waiting" | "connected" | "error"
    pub message: String,
    pub details_preview: String,
    pub state_preview: String,
}

#[derive(Debug, Clone, Default)]
pub struct PresenceContext {
    pub active_clients: usize,
    pub guarded_clients: usize,
    pub total_accounts: usize,
    pub multi_roblox_on: bool,
    pub current_game_name: Option<String>,
    pub current_game_icon: Option<String>,
}

pub struct DiscordRpcManager {
    config: Arc<Mutex<DiscordRpcConfig>>,
    context: Arc<Mutex<PresenceContext>>,
    status: Arc<Mutex<DiscordRpcStatus>>,
    start_epoch: u64,
    dirty: Arc<Mutex<bool>>,
}

impl DiscordRpcManager {
    pub fn new(initial_config: DiscordRpcConfig) -> Self {
        let start_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let initial_state = if !initial_config.enabled {
            "disabled"
        } else if initial_config.client_id.trim().is_empty() {
            "missing_client_id"
        } else {
            "waiting"
        };

        let status = Arc::new(Mutex::new(DiscordRpcStatus {
            enabled: initial_config.enabled,
            connected: false,
            state: initial_state.to_string(),
            message: if !initial_config.enabled {
                "Discord Rich Presence is disabled".to_string()
            } else if initial_config.client_id.trim().is_empty() {
                "Enter your Discord Application Client ID to connect".to_string()
            } else {
                "Waiting for Discord Desktop...".to_string()
            },
            details_preview: String::new(),
            state_preview: String::new(),
        }));

        let mgr = Self {
            config: Arc::new(Mutex::new(initial_config)),
            context: Arc::new(Mutex::new(PresenceContext::default())),
            status,
            start_epoch,
            dirty: Arc::new(Mutex::new(true)),
        };

        mgr.spawn_worker();
        mgr
    }

    pub fn update_config(&self, cfg: DiscordRpcConfig) {
        *self.config.lock().unwrap() = cfg;
        *self.dirty.lock().unwrap() = true;
    }

    pub fn update_counts(
        &self,
        active_clients: usize,
        guarded_clients: usize,
        total_accounts: usize,
        multi_roblox_on: bool,
    ) {
        let mut ctx = self.context.lock().unwrap();
        let changed = ctx.active_clients != active_clients
            || ctx.guarded_clients != guarded_clients
            || ctx.total_accounts != total_accounts
            || ctx.multi_roblox_on != multi_roblox_on;
        ctx.active_clients = active_clients;
        ctx.guarded_clients = guarded_clients;
        ctx.total_accounts = total_accounts;
        ctx.multi_roblox_on = multi_roblox_on;
        if changed {
            *self.dirty.lock().unwrap() = true;
        }
    }

    pub fn set_current_game(&self, name: Option<String>, icon: Option<String>) {
        let mut ctx = self.context.lock().unwrap();
        ctx.current_game_name = name;
        ctx.current_game_icon = icon;
        *self.dirty.lock().unwrap() = true;
    }

    pub fn force_reconnect(&self) {
        *self.dirty.lock().unwrap() = true;
    }

    pub fn get_status(&self) -> DiscordRpcStatus {
        self.status.lock().unwrap().clone()
    }

    fn build_activity_strings(cfg: &DiscordRpcConfig, ctx: &PresenceContext) -> (String, String) {
        let details = if !cfg.custom_details.trim().is_empty() {
            cfg.custom_details.trim().to_string()
        } else if cfg.show_game_name {
            if let Some(ref game) = ctx.current_game_name {
                if !game.trim().is_empty() {
                    format!("Playing {}", game.trim())
                } else if ctx.active_clients > 0 && cfg.show_instance_count {
                    format!(
                        "Running {} Roblox Client{}",
                        ctx.active_clients,
                        if ctx.active_clients == 1 { "" } else { "s" }
                    )
                } else {
                    "Roblox Multi-Instance Manager".to_string()
                }
            } else if ctx.active_clients > 0 && cfg.show_instance_count {
                format!(
                    "Running {} Roblox Client{}",
                    ctx.active_clients,
                    if ctx.active_clients == 1 { "" } else { "s" }
                )
            } else {
                "Roblox Multi-Instance Manager".to_string()
            }
        } else if ctx.active_clients > 0 && cfg.show_instance_count {
            format!(
                "Running {} Roblox Client{}",
                ctx.active_clients,
                if ctx.active_clients == 1 { "" } else { "s" }
            )
        } else {
            "Roblox Multi-Instance Manager".to_string()
        };

        let state = if !cfg.custom_state.trim().is_empty() {
            cfg.custom_state.trim().to_string()
        } else {
            let mut parts: Vec<String> = Vec::new();
            if cfg.show_instance_count {
                parts.push(format!(
                    "{} client{} active",
                    ctx.active_clients,
                    if ctx.active_clients == 1 { "" } else { "s" }
                ));
            }
            if ctx.guarded_clients > 0 {
                parts.push(format!("{} Auto-Rejoin", ctx.guarded_clients));
            }
            if ctx.multi_roblox_on {
                parts.push("Multi-Roblox ON".to_string());
            } else {
                parts.push("Multi-Roblox OFF".to_string());
            }
            parts.join(" · ")
        };

        (details, state)
    }

    fn spawn_worker(&self) {
        let config_arc = Arc::clone(&self.config);
        let context_arc = Arc::clone(&self.context);
        let status_arc = Arc::clone(&self.status);
        let dirty_arc = Arc::clone(&self.dirty);
        let start_epoch = self.start_epoch;

        std::thread::spawn(move || {
            let mut pipe: Option<DiscordIpcPipe> = None;
            let mut connected_client_id = String::new();
            let mut last_payload_sig = String::new();

            loop {
                let cfg = config_arc.lock().unwrap().clone();
                let ctx = context_arc.lock().unwrap().clone();
                let is_dirty = {
                    let mut d = dirty_arc.lock().unwrap();
                    let val = *d;
                    *d = false;
                    val
                };

                let (details, state_text) = Self::build_activity_strings(&cfg, &ctx);

                if !cfg.enabled {
                    if let Some(mut p) = pipe.take() {
                        let _ = p.clear_activity();
                    }
                    connected_client_id.clear();
                    last_payload_sig.clear();
                    *status_arc.lock().unwrap() = DiscordRpcStatus {
                        enabled: false,
                        connected: false,
                        state: "disabled".to_string(),
                        message: "Discord Rich Presence is disabled".to_string(),
                        details_preview: details,
                        state_preview: state_text,
                    };
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }

                let cid = if cfg.client_id.trim().is_empty() {
                    DEFAULT_DISCORD_CLIENT_ID.to_string()
                } else {
                    cfg.client_id.trim().to_string()
                };
                if !cid.chars().all(|c| c.is_ascii_digit()) || cid.len() < 15 {
                    if let Some(mut p) = pipe.take() {
                        let _ = p.clear_activity();
                    }
                    connected_client_id.clear();
                    last_payload_sig.clear();
                    *status_arc.lock().unwrap() = DiscordRpcStatus {
                        enabled: true,
                        connected: false,
                        state: "missing_client_id".to_string(),
                        message: "Enter a valid numeric Discord Application Client ID".to_string(),
                        details_preview: details,
                        state_preview: state_text,
                    };
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }

                // Reconnect if client_id changed
                if pipe.is_some() && connected_client_id != cid {
                    if let Some(mut p) = pipe.take() {
                        let _ = p.clear_activity();
                    }
                    connected_client_id.clear();
                    last_payload_sig.clear();
                }

                // Attempt connection if not connected
                if pipe.is_none() {
                    match DiscordIpcPipe::connect_and_handshake(&cid) {
                        Ok(p) => {
                            pipe = Some(p);
                            connected_client_id = cid.clone();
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

                // Build SET_ACTIVITY payload
                let large_img = if cfg.show_game_name {
                    ctx.current_game_icon
                        .as_deref()
                        .filter(|u| u.starts_with("https://"))
                        .unwrap_or(DEFAULT_LARGE_IMAGE)
                } else {
                    DEFAULT_LARGE_IMAGE
                };

                let mut activity = serde_json::json!({
                    "details": details,
                    "state": state_text,
                    "assets": {
                        "large_image": large_img,
                        "large_text": "XernityMultiple — Roblox Multi-Instance"
                    }
                });

                if cfg.show_elapsed_time {
                    activity["timestamps"] = serde_json::json!({
                        "start": start_epoch
                    });
                }

                if cfg.show_github_button {
                    activity["buttons"] = serde_json::json!([
                        {
                            "label": "XernityMultiple on GitHub",
                            "url": GITHUB_URL
                        }
                    ]);
                }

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
                                connected_client_id.clear();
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

// ─── Minimal Native Windows Named Pipe Discord IPC Transport ─────────────────

struct DiscordIpcPipe {
    #[cfg(windows)]
    file: std::fs::File,
}

impl DiscordIpcPipe {
    #[cfg(windows)]
    fn connect_and_handshake(client_id: &str) -> Result<Self, String> {
        use std::fs::OpenOptions;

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

    #[cfg(not(windows))]
    fn connect_and_handshake(_client_id: &str) -> Result<Self, String> {
        Err("Discord IPC named pipes are Windows-only".to_string())
    }

    #[cfg(windows)]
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

    #[cfg(not(windows))]
    fn set_activity(&mut self, _activity: serde_json::Value) -> Result<(), String> {
        Ok(())
    }

    #[cfg(windows)]
    fn clear_activity(&mut self) -> Result<(), String> {
        let payload = serde_json::json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": serde_json::Value::Null
            },
            "nonce": Uuid::new_v4().to_string()
        });
        let _ = self.write_frame(1, &payload);
        let _ = self.write_frame(2, &serde_json::json!({}));
        Ok(())
    }

    #[cfg(not(windows))]
    fn clear_activity(&mut self) -> Result<(), String> {
        Ok(())
    }

    #[cfg(windows)]
    fn write_frame(&mut self, opcode: u32, payload: &serde_json::Value) -> Result<(), String> {
        use std::io::Write;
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

    #[cfg(windows)]
    fn read_frame(&mut self) -> Result<(u32, serde_json::Value), String> {
        use std::io::Read;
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
