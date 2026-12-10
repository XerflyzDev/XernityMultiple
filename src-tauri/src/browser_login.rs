use crate::dpapi;
use crate::roblox_api;
use crate::storage::{AccountPublic, StoredAccount};
use crate::AppState;
use chrono::Utc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

pub const LOGIN_WINDOW_LABEL: &str = "roblox-login";

pub async fn open_roblox_login_window(
    app: AppHandle,
    group: String,
) -> Result<(), String> {
    // If login window already exists, focus it
    if let Some(existing) = app.get_webview_window(LOGIN_WINDOW_LABEL) {
        let _ = existing.set_focus();
        return Ok(());
    }

    // Use a fresh isolated WebView2 profile directory so every login starts completely clean
    let session_dir = std::env::temp_dir()
        .join("XernityMultiple_LoginSessions")
        .join(Uuid::new_v4().to_string());
    let _ = std::fs::create_dir_all(&session_dir);

    let login_url = url::Url::parse("https://www.roblox.com/login")
        .map_err(|e| format!("Invalid URL: {}", e))?;

    let _win = WebviewWindowBuilder::new(&app, LOGIN_WINDOW_LABEL, WebviewUrl::External(login_url))
        .title("XernityMultiple — Sign in to Roblox")
        .inner_size(520.0, 680.0)
        .center()
        .resizable(true)
        .data_directory(session_dir.clone())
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
        let mut captured_cookie: Option<String> = None;

        loop {
            tokio::time::sleep(Duration::from_millis(1200)).await;

            let Some(window) = app_handle.get_webview_window(LOGIN_WINDOW_LABEL) else {
                // User closed the login window manually
                let _ = app_handle.emit("login-window-closed", serde_json::json!({ "captured": false }));
                break;
            };

            if let Ok(cookies) = window.cookies_for_url(check_url.clone()) {
                if let Some(rbx_cookie) = cookies
                    .into_iter()
                    .find(|c| c.name().eq_ignore_ascii_case(".ROBLOSECURITY"))
                {
                    let val = rbx_cookie.value().to_string();
                    if val.len() > 30 {
                        // Validate cookie against Roblox API before accepting
                        if let Ok(user) = roblox_api::validate_cookie(&val).await {
                            let encrypted = match dpapi::encrypt_string(&val) {
                                Ok(enc) => enc,
                                Err(e) => {
                                    let _ = app_handle.emit(
                                        "login-error",
                                        serde_json::json!({ "message": e }),
                                    );
                                    break;
                                }
                            };

                            let public_acc = {
                                let state = app_handle.state::<AppState>();
                                let mut store = state.store.lock().unwrap();

                                if let Some(existing) =
                                    store.accounts.iter_mut().find(|a| a.user_id == user.id)
                                {
                                    existing.username = user.name.clone();
                                    existing.display_name = user.display_name.clone();
                                    existing.avatar_url = user.avatar_url.clone();
                                    existing.cookie_encrypted = encrypted;
                                    existing.is_valid = true;
                                    let pub_copy = AccountPublic::from(&*existing);
                                    let _ = crate::storage::save_store(&store);
                                    pub_copy
                                } else {
                                    let new_acc = StoredAccount {
                                        id: Uuid::new_v4().to_string(),
                                        user_id: user.id,
                                        username: user.name.clone(),
                                        display_name: user.display_name.clone(),
                                        avatar_url: user.avatar_url.clone(),
                                        group: target_group.clone(),
                                        notes: String::new(),
                                        cookie_encrypted: encrypted,
                                        is_valid: true,
                                        presence_type: None,
                                        last_location: None,
                                        created_at: Utc::now(),
                                        last_used: None,
                                    };
                                    let pub_copy = AccountPublic::from(&new_acc);
                                    store.accounts.push(new_acc);
                                    let _ = crate::storage::save_store(&store);
                                    pub_copy
                                }
                            };

                            captured_cookie = Some(val);
                            let _ = window.close();
                            let _ = app_handle.emit("login-captured", &public_acc);
                            break;
                        }
                    }
                }
            }
        }

        // Cleanup temporary browser profile directory
        tokio::time::sleep(Duration::from_secs(2)).await;
        let _ = std::fs::remove_dir_all(&session_dir);
        let _ = captured_cookie;
    });

    Ok(())
}
