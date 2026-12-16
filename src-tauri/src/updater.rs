use reqwest::header::{ACCEPT, CACHE_CONTROL, USER_AGENT};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;
use tauri::{AppHandle, Emitter};

const POLICY_URL: &str =
    "https://raw.githubusercontent.com/XerflyzDev/XernityMultiple/main/update-policy.json";
const RELEASES_API_URL: &str =
    "https://api.github.com/repos/XerflyzDev/XernityMultiple/releases/latest";
const TRUSTED_RELEASE_PREFIX: &str =
    "https://github.com/XerflyzDev/XernityMultiple/releases/";
const DEFAULT_RELEASE_URL: &str =
    "https://github.com/XerflyzDev/XernityMultiple/releases/latest";
const DEFAULT_DOWNLOAD_URL: &str =
    "https://github.com/XerflyzDev/XernityMultiple/releases/latest/download/XernityMultiple.exe";
const DEFAULT_CHECKSUM_URL: &str =
    "https://github.com/XerflyzDev/XernityMultiple/releases/latest/download/SHA256SUMS.txt";
const DEFAULT_MESSAGE: &str =
    "Update to the latest version of XernityMultiple for security fixes and new features.";
const WAIT_PID_ENV: &str = "XERNITY_WAIT_PID";
const MAX_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024; // 256 MB safety ceiling

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static UPDATE_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

struct UpdateInstallGuard;

impl Drop for UpdateInstallGuard {
    fn drop(&mut self) {
        UPDATE_IN_PROGRESS.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub min_version: String,
    pub has_update: bool,
    pub force_update: bool,
    pub release_url: String,
    pub download_url: String,
    pub checksum_url: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub stage: String, // "downloading" | "verifying" | "installing" | "restarting" | "error"
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawUpdatePolicy {
    min_version: String,
    latest_version: String,
    release_url: String,
    download_url: String,
    checksum_url: String,
    #[serde(default)]
    message: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: Option<String>,
}

fn is_allowed_redirect_host(host: &str) -> bool {
    let lc = host.to_ascii_lowercase();
    lc == "github.com"
        || lc.ends_with(".github.com")
        || lc == "githubusercontent.com"
        || lc.ends_with(".githubusercontent.com")
}

fn http_client() -> Result<&'static reqwest::Client, String> {
    if let Some(c) = HTTP_CLIENT.get() {
        return Ok(c);
    }
    let ua = format!("XernityMultiple/{}", env!("CARGO_PKG_VERSION"));
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 10 {
            return attempt.error("Too many HTTP redirects while contacting GitHub.");
        }
        let url = attempt.url();
        if url.scheme() != "https" {
            return attempt.error("Refused non-HTTPS redirect during update.");
        }
        match url.host_str() {
            Some(host) if is_allowed_redirect_host(host) => attempt.follow(),
            _ => attempt.error("Refused redirect to untrusted host during update."),
        }
    });

    let client = reqwest::Client::builder()
        .user_agent(ua)
        .connect_timeout(Duration::from_secs(10))
        .redirect(redirect_policy)
        .build()
        .map_err(|e| format!("Updater HTTP client error: {}", e))?;

    let _ = HTTP_CLIENT.set(client);
    HTTP_CLIENT
        .get()
        .ok_or_else(|| "Updater HTTP client initialization failed.".to_string())
}

pub fn is_trusted_release_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c == '\0' || c.is_control()) {
        return false;
    }
    if !trimmed.starts_with(TRUSTED_RELEASE_PREFIX) {
        return false;
    }
    let Ok(parsed) = url::Url::parse(trimmed) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    if parsed.host_str().map(|h| h.to_ascii_lowercase()).as_deref() != Some("github.com") {
        return false;
    }
    let path = parsed.path();
    path.starts_with("/XerflyzDev/XernityMultiple/releases/") && !path.contains("..")
}

fn normalize_version(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string()
}

pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let cleaned = version.trim().trim_start_matches('v').trim_start_matches('V');
    let core = cleaned.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

async fn fetch_policy_json(client: &reqwest::Client) -> Result<RawUpdatePolicy, String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache_busted_url = format!("{}?t={}", POLICY_URL, ts);
    let resp = client
        .get(&cache_busted_url)
        .header(ACCEPT, "application/json")
        .header(CACHE_CONTROL, "no-cache")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Failed to fetch update policy: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Update policy request failed (HTTP {})",
            resp.status().as_u16()
        ));
    }

    let policy: RawUpdatePolicy = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse update-policy.json: {}", e))?;

    if !is_trusted_release_url(&policy.release_url)
        || !is_trusted_release_url(&policy.download_url)
        || !is_trusted_release_url(&policy.checksum_url)
    {
        return Err(
            "Update policy rejected: URLs must point to GitHub Releases for XerflyzDev/XernityMultiple."
                .to_string(),
        );
    }

    Ok(policy)
}

async fn fetch_latest_github_release(
    client: &reqwest::Client,
) -> Result<(String, String), String> {
    let current_version = env!("CARGO_PKG_VERSION");
    let resp = client
        .get(RELEASES_API_URL)
        .header(ACCEPT, "application/vnd.github+json")
        .header(CACHE_CONTROL, "no-cache")
        .header(USER_AGENT, format!("XernityMultiple/{}", current_version))
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Failed to check GitHub releases: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub release check failed (HTTP {})",
            resp.status().as_u16()
        ));
    }

    let rel: GitHubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GitHub release metadata: {}", e))?;

    let latest_version = normalize_version(&rel.tag_name);
    let release_url = rel
        .html_url
        .map(|u| u.trim().to_string())
        .filter(|u| is_trusted_release_url(u))
        .unwrap_or_else(|| DEFAULT_RELEASE_URL.to_string());

    Ok((latest_version, release_url))
}

pub async fn check_update_policy() -> Result<UpdateCheckResult, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let client = http_client()?;

    let policy_task = tokio::spawn(fetch_policy_json(client));
    let release_task = tokio::spawn(fetch_latest_github_release(client));
    let policy_res = policy_task
        .await
        .map_err(|e| format!("Policy check task failed: {}", e))
        .and_then(|r| r);
    let release_res = release_task
        .await
        .map_err(|e| format!("Release check task failed: {}", e))
        .and_then(|r| r);

    let (mut latest_version, min_version, mut release_url, mut download_url, mut checksum_url, message) =
        match (policy_res, release_res) {
            (Ok(policy), Ok((gh_ver, gh_url))) => {
                let policy_latest = normalize_version(&policy.latest_version);
                let policy_min = normalize_version(&policy.min_version);
                let msg = if policy.message.trim().is_empty() {
                    DEFAULT_MESSAGE.to_string()
                } else {
                    policy.message.trim().to_string()
                };

                let gh_is_newer = match (parse_semver(&gh_ver), parse_semver(&policy_latest)) {
                    (Some(g), Some(p)) => g > p,
                    _ => false,
                };

                if gh_is_newer {
                    (
                        gh_ver,
                        policy_min,
                        gh_url,
                        DEFAULT_DOWNLOAD_URL.to_string(),
                        DEFAULT_CHECKSUM_URL.to_string(),
                        msg,
                    )
                } else {
                    (
                        policy_latest,
                        policy_min,
                        policy.release_url.trim().to_string(),
                        policy.download_url.trim().to_string(),
                        policy.checksum_url.trim().to_string(),
                        msg,
                    )
                }
            }
            (Ok(policy), Err(_)) => {
                let msg = if policy.message.trim().is_empty() {
                    DEFAULT_MESSAGE.to_string()
                } else {
                    policy.message.trim().to_string()
                };
                (
                    normalize_version(&policy.latest_version),
                    normalize_version(&policy.min_version),
                    policy.release_url.trim().to_string(),
                    policy.download_url.trim().to_string(),
                    policy.checksum_url.trim().to_string(),
                    msg,
                )
            }
            (Err(_), Ok((gh_ver, gh_url))) => (
                gh_ver,
                "0.0.0".to_string(),
                gh_url,
                DEFAULT_DOWNLOAD_URL.to_string(),
                DEFAULT_CHECKSUM_URL.to_string(),
                DEFAULT_MESSAGE.to_string(),
            ),
            (Err(policy_err), Err(release_err)) => {
                return Err(format!(
                    "Unable to reach GitHub for updates ({}; {})",
                    policy_err, release_err
                ));
            }
        };

    // Final defense-in-depth URL validation before returning to UI
    if !is_trusted_release_url(&release_url) {
        release_url = DEFAULT_RELEASE_URL.to_string();
    }
    if !is_trusted_release_url(&download_url) {
        download_url = DEFAULT_DOWNLOAD_URL.to_string();
    }
    if !is_trusted_release_url(&checksum_url) {
        checksum_url = DEFAULT_CHECKSUM_URL.to_string();
    }

    let current_sem = parse_semver(&current_version);
    let min_sem = parse_semver(&min_version);
    let latest_sem = parse_semver(&latest_version);

    // Ensure latest_version is never lower than min_version
    if let (Some(m), Some(l)) = (min_sem, latest_sem) {
        if m > l {
            latest_version = min_version.clone();
        }
    }

    let force_update = match (current_sem, min_sem) {
        (Some(cur), Some(min)) => cur < min,
        _ => false,
    };

    let has_update = match (current_sem, parse_semver(&latest_version)) {
        (Some(cur), Some(lat)) => cur < lat,
        _ => false,
    } || force_update;

    Ok(UpdateCheckResult {
        current_version,
        latest_version,
        min_version,
        has_update,
        force_update,
        release_url,
        download_url,
        checksum_url,
        message,
    })
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    percent: u8,
    message: &str,
) {
    let _ = app.emit(
        "update-progress",
        UpdateProgressEvent {
            stage: stage.to_string(),
            downloaded_bytes,
            total_bytes,
            percent,
            message: message.to_string(),
        },
    );
}

fn with_extra_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn parse_expected_sha256(checksums_text: &str) -> Result<String, String> {
    for raw_line in checksums_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash_token) = parts.next() else {
            continue;
        };
        let Some(raw_file) = parts.next() else {
            continue;
        };

        let file_clean = raw_file.trim_start_matches('*');
        let file_name = file_clean
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(file_clean);

        if file_name.eq_ignore_ascii_case("XernityMultiple.exe") {
            if hash_token.len() == 64 && hash_token.chars().all(|c| c.is_ascii_hexdigit()) {
                return Ok(hash_token.to_ascii_lowercase());
            } else {
                return Err(
                    "Invalid SHA-256 format in SHA256SUMS.txt for XernityMultiple.exe."
                        .to_string(),
                );
            }
        }
    }

    Err("SHA256SUMS.txt does not contain a valid SHA-256 checksum for XernityMultiple.exe."
        .to_string())
}

pub async fn install_update(
    app: AppHandle,
    download_url: String,
    checksum_url: String,
) -> Result<(), String> {
    if !is_trusted_release_url(&download_url) {
        return Err(
            "Refused to download update: download URL must start with https://github.com/XerflyzDev/XernityMultiple/releases/."
                .to_string(),
        );
    }
    if !is_trusted_release_url(&checksum_url) {
        return Err(
            "Refused to verify update: checksum URL must start with https://github.com/XerflyzDev/XernityMultiple/releases/."
                .to_string(),
        );
    }

    if UPDATE_IN_PROGRESS
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("An update installation is already in progress.".to_string());
    }
    let _guard = UpdateInstallGuard;

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to locate current executable: {}", e))?;
    let new_exe = with_extra_suffix(&current_exe, ".new");
    let old_exe = with_extra_suffix(&current_exe, ".old");

    let client = http_client()?;

    // 1. Download and parse SHA256SUMS.txt first
    emit_progress(
        &app,
        "verifying",
        0,
        None,
        0,
        "Fetching SHA-256 checksum manifest...",
    );

    let checksum_resp = client
        .get(checksum_url.trim())
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| {
            let msg = format!("Failed to download SHA256SUMS.txt: {}", e);
            emit_progress(&app, "error", 0, None, 0, &msg);
            msg
        })?;

    if !checksum_resp.status().is_success() {
        let msg = format!(
            "Failed to download SHA256SUMS.txt (HTTP {}).",
            checksum_resp.status().as_u16()
        );
        emit_progress(&app, "error", 0, None, 0, &msg);
        return Err(msg);
    }

    let checksum_text = checksum_resp.text().await.map_err(|e| {
        let msg = format!("Failed to read SHA256SUMS.txt: {}", e);
        emit_progress(&app, "error", 0, None, 0, &msg);
        msg
    })?;

    let expected_hex = parse_expected_sha256(&checksum_text).map_err(|e| {
        emit_progress(&app, "error", 0, None, 0, &e);
        e
    })?;

    // 2. Stream binary download to <current_exe>.new while computing SHA-256 incrementally
    emit_progress(
        &app,
        "downloading",
        0,
        None,
        0,
        "Downloading XernityMultiple.exe...",
    );

    let mut download_resp = client
        .get(download_url.trim())
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|e| {
            let msg = format!("Failed to download update binary: {}", e);
            emit_progress(&app, "error", 0, None, 0, &msg);
            msg
        })?;

    if !download_resp.status().is_success() {
        let msg = format!(
            "Update download failed (HTTP {}).",
            download_resp.status().as_u16()
        );
        emit_progress(&app, "error", 0, None, 0, &msg);
        return Err(msg);
    }

    let total_bytes = download_resp.content_length();
    if let Some(total) = total_bytes {
        if total == 0 || total > MAX_DOWNLOAD_BYTES {
            let msg = format!("Unexpected update file size ({} bytes).", total);
            emit_progress(&app, "error", 0, total_bytes, 0, &msg);
            return Err(msg);
        }
    }

    let mut out_file = File::create(&new_exe).map_err(|e| {
        let msg = format!(
            "Cannot write update file next to executable (folder may be read-only): {}",
            e
        );
        emit_progress(&app, "error", 0, total_bytes, 0, &msg);
        msg
    })?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();
    let mut last_percent: u8 = 0;

    let stream_res: Result<(), String> = async {
        while let Some(chunk) = download_resp
            .chunk()
            .await
            .map_err(|e| format!("Network error while downloading update: {}", e))?
        {
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_DOWNLOAD_BYTES {
                return Err("Update download exceeded maximum allowed file size.".to_string());
            }

            out_file
                .write_all(&chunk)
                .map_err(|e| format!("Failed writing update file to disk: {}", e))?;
            hasher.update(&chunk);

            let percent = total_bytes
                .filter(|&t| t > 0)
                .map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8)
                .unwrap_or(0);

            let reached_end = total_bytes.map(|t| downloaded >= t).unwrap_or(false);
            if reached_end
                || last_emit.elapsed() >= Duration::from_millis(200)
                || percent >= last_percent.saturating_add(2)
            {
                emit_progress(
                    &app,
                    "downloading",
                    downloaded,
                    total_bytes,
                    percent,
                    "Downloading XernityMultiple.exe...",
                );
                last_emit = Instant::now();
                last_percent = percent;
            }
        }

        if downloaded == 0 {
            return Err("Downloaded update binary is empty.".to_string());
        }

        out_file
            .flush()
            .and_then(|_| out_file.sync_all())
            .map_err(|e| format!("Failed to flush update binary to disk: {}", e))?;
        Ok(())
    }
    .await;

    // Close file handle before verification/rename/cleanup
    drop(out_file);

    if let Err(err_msg) = stream_res {
        let _ = fs::remove_file(&new_exe);
        emit_progress(&app, "error", downloaded, total_bytes, 0, &err_msg);
        return Err(err_msg);
    }

    // 3. Constant-time SHA-256 verification
    emit_progress(
        &app,
        "verifying",
        downloaded,
        total_bytes,
        100,
        "Verifying SHA-256 checksum...",
    );

    let digest = hasher.finalize();
    let mut computed_hex = String::with_capacity(64);
    for b in digest.iter() {
        let _ = write!(&mut computed_hex, "{:02x}", b);
    }

    let hash_matches: bool = computed_hex
        .as_bytes()
        .ct_eq(expected_hex.as_bytes())
        .into();

    if !hash_matches {
        let _ = fs::remove_file(&new_exe);
        let msg = "Security verification failed: SHA-256 checksum mismatch. The downloaded file was deleted.".to_string();
        emit_progress(&app, "error", downloaded, total_bytes, 0, &msg);
        return Err(msg);
    }

    // 4. Atomic Windows portable self-replace (zero .bat/PowerShell scripts)
    emit_progress(
        &app,
        "installing",
        downloaded,
        total_bytes,
        100,
        "Replacing executable...",
    );

    if old_exe.exists() {
        let _ = fs::remove_file(&old_exe);
    }

    if let Err(e) = fs::rename(&current_exe, &old_exe) {
        let _ = fs::remove_file(&new_exe);
        let msg = format!(
            "Failed to stage current executable for replacement (check folder permissions): {}",
            e
        );
        emit_progress(&app, "error", downloaded, total_bytes, 0, &msg);
        return Err(msg);
    }

    if let Err(e) = fs::rename(&new_exe, &current_exe) {
        // Roll back immediately so the user is never left without an executable
        let _ = fs::rename(&old_exe, &current_exe);
        let _ = fs::remove_file(&new_exe);
        let msg = format!(
            "Failed to install new executable (rolled back cleanly): {}",
            e
        );
        emit_progress(&app, "error", downloaded, total_bytes, 0, &msg);
        return Err(msg);
    }

    // 5. Spawn updated executable with XERNITY_WAIT_PID and exit cleanly
    if let Err(e) = std::process::Command::new(&current_exe)
        .env(WAIT_PID_ENV, std::process::id().to_string())
        .spawn()
    {
        let msg = format!(
            "Update installed, but automatic restart failed ({}). Please reopen XernityMultiple manually.",
            e
        );
        emit_progress(&app, "error", downloaded, total_bytes, 100, &msg);
        return Err(msg);
    }

    emit_progress(
        &app,
        "restarting",
        downloaded,
        total_bytes,
        100,
        "Update verified! Restarting XernityMultiple...",
    );

    tokio::time::sleep(Duration::from_millis(250)).await;
    app.exit(0);
    Ok(())
}

/// Runs at the very beginning of `run()`, BEFORE single-instance mutex acquisition.
/// Waits for the previous process PID (if launched by self-updater) and cleans up
/// leftover `.old` / `.new` update files silently.
pub fn handle_post_update_startup() {
    if let Ok(wait_pid_str) = std::env::var(WAIT_PID_ENV) {
        // Prevent child processes spawned later from inheriting the handoff variable
        std::env::remove_var(WAIT_PID_ENV);

        if let Ok(old_pid) = wait_pid_str.trim().parse::<u32>() {
            if old_pid > 0 && old_pid != std::process::id() {
                wait_for_pid_exit(old_pid, Duration::from_secs(5));
                // Give Windows a brief moment to release mutexes & WebView2 locks cleanly
                std::thread::sleep(Duration::from_millis(150));
            }
        }
    }

    if let Ok(current_exe) = std::env::current_exe() {
        let old_exe = with_extra_suffix(&current_exe, ".old");
        let new_exe = with_extra_suffix(&current_exe, ".new");

        for attempt in 0..5 {
            if !old_exe.exists() {
                break;
            }
            if fs::remove_file(&old_exe).is_ok() {
                break;
            }
            if attempt < 4 {
                std::thread::sleep(Duration::from_millis(150));
            }
        }

        if new_exe.exists() {
            let _ = fs::remove_file(&new_exe);
        }
    }
}

#[cfg(windows)]
fn wait_for_pid_exit(pid: u32, max_wait: Duration) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            if !handle.is_invalid() {
                let timeout_ms = max_wait.as_millis().min(u32::MAX as u128) as u32;
                let _ = WaitForSingleObject(handle, timeout_ms);
                let _ = CloseHandle(handle);
            }
        }
    }
}

#[cfg(not(windows))]
fn wait_for_pid_exit(_pid: u32, _max_wait: Duration) {
    std::thread::sleep(Duration::from_millis(1500));
}
