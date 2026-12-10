use crate::window_manager;
use crate::AppState;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, PostThreadMessageW, MSG, WM_HOTKEY, WM_USER,
};

const HK_GRID: i32 = 101;
const HK_MINIMIZE: i32 = 102;
const HK_UNLOCK: i32 = 103;

const VK_G: u32 = 0x47;
const VK_M: u32 = 0x4D;
const VK_U: u32 = 0x55;

const WM_TOGGLE_HOTKEYS: u32 = WM_USER + 1;

static HOTKEY_THREAD_ID: AtomicU32 = AtomicU32::new(0);

unsafe fn register_all_hotkeys() {
    let mods = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0 | MOD_NOREPEAT.0);
    let _ = RegisterHotKey(None, HK_GRID, mods, VK_G);
    let _ = RegisterHotKey(None, HK_MINIMIZE, mods, VK_M);
    let _ = RegisterHotKey(None, HK_UNLOCK, mods, VK_U);
}

unsafe fn unregister_all_hotkeys() {
    let _ = UnregisterHotKey(None, HK_GRID);
    let _ = UnregisterHotKey(None, HK_MINIMIZE);
    let _ = UnregisterHotKey(None, HK_UNLOCK);
}

/// Signals the global hotkey message thread to actually register or unregister the OS hotkeys.
pub fn set_hotkeys_enabled(enabled: bool) {
    let tid = HOTKEY_THREAD_ID.load(Ordering::Acquire);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(
                tid,
                WM_TOGGLE_HOTKEYS,
                WPARAM(usize::from(enabled)),
                LPARAM(0),
            );
        }
    }
}

/// Registers native Windows Global Hotkeys on a dedicated message thread:
/// - `Ctrl + Shift + G` : Arrange all Roblox windows in Auto Grid on preferred monitor
/// - `Ctrl + Shift + M` : Minimize all Roblox windows
/// - `Ctrl + Shift + U` : Unlock running Roblox singleton handles
pub fn start_global_hotkeys(app: AppHandle) {
    thread::spawn(move || unsafe {
        let tid = GetCurrentThreadId();
        HOTKEY_THREAD_ID.store(tid, Ordering::Release);

        let initial_enabled = {
            let state = app.state::<AppState>();
            let store = state.store.lock().unwrap();
            store.settings.global_hotkeys_enabled
        };

        let mut registered = false;
        if initial_enabled {
            register_all_hotkeys();
            registered = true;
        }

        let mut msg = MSG::default();
        loop {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 <= 0 {
                break;
            }

            if msg.message == WM_TOGGLE_HOTKEYS {
                let want_enabled = msg.wParam.0 != 0;
                if want_enabled && !registered {
                    register_all_hotkeys();
                    registered = true;
                } else if !want_enabled && registered {
                    unregister_all_hotkeys();
                    registered = false;
                }
                continue;
            }

            if msg.message == WM_HOTKEY {
                let (unlocked, enabled, monitor_idx) = {
                    let state = app.state::<AppState>();
                    let unlocked = state.is_unlocked();
                    let store = state.store.lock().unwrap();
                    (
                        unlocked,
                        store.settings.global_hotkeys_enabled,
                        store.settings.preferred_monitor_index,
                    )
                };
                if !unlocked || !enabled {
                    continue;
                }

                match msg.wParam.0 as i32 {
                    HK_GRID => {
                        if let Ok(n) = window_manager::arrange_windows("auto", 0, monitor_idx) {
                            let _ = app.emit(
                                "hotkey-triggered",
                                serde_json::json!({
                                    "action": "grid",
                                    "message": format!("Hotkey: Arranged {} Roblox window(s)", n)
                                }),
                            );
                        }
                    }
                    HK_MINIMIZE => {
                        if let Ok(n) = window_manager::minimize_all_roblox() {
                            let _ = app.emit(
                                "hotkey-triggered",
                                serde_json::json!({
                                    "action": "minimize",
                                    "message": format!("Hotkey: Minimized {} Roblox window(s)", n)
                                }),
                            );
                        }
                    }
                    HK_UNLOCK => {
                        let state = app.state::<AppState>();
                        if let Ok(n) = state.multi_engine.sweep_singleton_handles() {
                            let _ = app.emit(
                                "hotkey-triggered",
                                serde_json::json!({
                                    "action": "unlock",
                                    "message": format!("Hotkey: Closed {} singleton handle(s)", n)
                                }),
                            );
                        }
                    }
                    _ => {}
                }
            }
        }

        if registered {
            unregister_all_hotkeys();
        }
        HOTKEY_THREAD_ID.store(0, Ordering::Release);
    });
}
