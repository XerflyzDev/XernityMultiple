use crate::dpapi;
use crate::roblox_api;
use crate::AppState;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;
use zeroize::Zeroizing;

pub const LOGIN_WINDOW_LABEL: &str = "roblox-login";

fn login_sessions_root() -> PathBuf {
    std::env::temp_dir().join("XernityMultiple_LoginSessions")
}

/// Removes any orphaned temporary WebView2 login profile directories left behind from prior crashes.
pub fn sweep_stale_login_sessions() {
    let root = login_sessions_root();
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    let _ = std::fs::remove_dir(&root);
}

fn is_allowed_login_navigation(url: &url::Url) -> bool {
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let host_lc = host.to_ascii_lowercase();
    const ALLOWED_DOMAINS: &[&str] = &[
        "roblox.com",
        "rbxcdn.com",
        "arkoselabs.com",
        "funcaptcha.com",
    ];
    ALLOWED_DOMAINS
        .iter()
        .any(|d| host_lc == *d || host_lc.ends_with(&format!(".{}", d)))
}

pub async fn open_roblox_login_window(app: AppHandle, group: String) -> Result<(), String> {
    // If login window already exists, focus it
    if let Some(existing) = app.get_webview_window(LOGIN_WINDOW_LABEL) {
        let _ = existing.set_focus();
        return Ok(());
    }

    // Use a fresh isolated incognito WebView2 profile directory so every login starts completely clean
    let session_dir = login_sessions_root().join(Uuid::new_v4().to_string());
    let _ = std::fs::create_dir_all(&session_dir);

    let login_url = url::Url::parse("https://www.roblox.com/login")
        .map_err(|e| format!("Invalid URL: {}", e))?;

    let _win = WebviewWindowBuilder::new(&app, LOGIN_WINDOW_LABEL, WebviewUrl::External(login_url))
        .title("XernityMultiple — Sign in to Roblox")
        .inner_size(520.0, 680.0)
        .center()
        .resizable(true)
        .incognito(true)
        .data_directory(session_dir.clone())
        .on_navigation(|url| is_allowed_login_navigation(url))
        .build()
        .map_err(|e| format!("Failed to open login window: {}", e))?;

    let app_handle = app.clone();
    let target_group = if group.trim().is_empty() {
        "Default".to_string()
    } else {
        group.trim().to_string()
    };

    tokio::spawn(async move {
        let check_url = url::Url::parse("https://www.roblox.com").unwrap();

        loop {
            tokio::time::sleep(Duration::from_millis(1200)).await;

            let Some(window) = app_handle.get_webview_window(LOGIN_WINDOW_LABEL) else {
                // User closed the login window manually
                let _ = app_handle.emit(
                    "login-window-closed",
                    serde_json::json!({ "captured": false }),
                );
                break;
            };

            if let Ok(cookies) = window.cookies_for_url(check_url.clone()) {
                if let Some(rbx_cookie) = cookies
                    .into_iter()
                    .find(|c| c.name().eq_ignore_ascii_case(".ROBLOSECURITY"))
                {
                    let val = Zeroizing::new(rbx_cookie.value().to_string());
                    if val.len() > 30 {
                        // Validate cookie against Roblox API before accepting
                        if let Ok(user) = roblox_api::validate_cookie(&val).await {
                            let encrypted = match dpapi::encrypt_string(&val) {
                                Ok(enc) => enc,
                                Err(e) => {
                                    drop(val);
                                    let _ = window.clear_all_browsing_data();
                                    let _ = window.close();
                                    let _ = app_handle.emit(
                                        "login-error",
                                        serde_json::json!({ "message": e }),
                                    );
                                    break;
                                }
                            };
                            // Zero & drop plaintext cookie immediately after DPAPI encryption
                            drop(val);

                            let (public_acc, was_updated) = {
                                let state = app_handle.state::<AppState>();
                                let mut store = state.store.lock().unwrap();
                                let res = store.upsert_account(
                                    &user,
                                    encrypted,
                                    Some(&target_group),
                                    None,
                                );
                                let _ = crate::storage::save_store(&store);
                                res
                            };

                            {
                                let state = app_handle.state::<AppState>();
                                state.activity_log.record(
                                    Some(&app_handle),
                                    "success",
                                    "account",
                                    Some(public_acc.username.clone()),
                                    None,
                                    if was_updated {
                                        format!(
                                            "Updated @{} via browser login",
                                            public_acc.username
                                        )
                                    } else {
                                        format!("Added @{} via browser login", public_acc.username)
                                    },
                                );
                            }

                            let _ = window.clear_all_browsing_data();
                            let _ = window.close();
                            let _ = app_handle.emit("login-captured", &public_acc);
                            break;
                        }
                    }
                }
            }
        }

        // Cleanup temporary browser profile directory with retries (WebView2 releases file locks asynchronously)
        for attempt in 0..5u64 {
            tokio::time::sleep(Duration::from_secs(1 + attempt / 2)).await;
            if !session_dir.exists() || std::fs::remove_dir_all(&session_dir).is_ok() {
                break;
            }
        }
    });

    Ok(())
}
