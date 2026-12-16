use rand::Rng;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE, COOKIE, ORIGIN, REFERER, USER_AGENT};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const RBX_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> Result<&'static reqwest::Client, String> {
    if let Some(c) = HTTP_CLIENT.get() {
        return Ok(c);
    }
    let client = reqwest::Client::builder()
        .user_agent(RBX_UA)
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;
    let _ = HTTP_CLIENT.set(client);
    HTTP_CLIENT
        .get()
        .ok_or_else(|| "HTTP client initialization failed".to_string())
}

/// Quick 5-second connectivity probe to Roblox. Returns `true` if any HTTP response arrives
/// (DNS + TCP + TLS to Roblox is alive), or `false` on network/DNS/timeout error.
pub async fn check_roblox_connectivity() -> bool {
    let Ok(client) = http_client() else {
        return false;
    };
    client
        .get("https://users.roblox.com/v1/users/1")
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .is_ok()
}

#[derive(Debug, Clone)]
pub enum ApiError {
    AuthFailed(String),
    Transient(String),
}

impl ApiError {
    pub fn is_auth_failure(&self) -> bool {
        matches!(self, ApiError::AuthFailed(_))
    }

    pub fn into_message(self) -> String {
        match self {
            ApiError::AuthFailed(m) | ApiError::Transient(m) => m,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::AuthFailed(m) | ApiError::Transient(m) => write!(f, "{}", m),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthenticatedUser {
    pub id: u64,
    pub name: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPresenceItem {
    pub user_id: u64,
    pub user_presence_type: u32,
    pub last_location: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceInfo {
    pub place_id: String,
    pub universe_id: u64,
    pub name: String,
    pub creator_name: String,
    pub playing: u64,
    pub max_players: u64,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicServerItem {
    pub id: String,
    pub playing: u32,
    pub max_players: u32,
    pub ping: Option<u32>,
    pub fps: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerListPage {
    pub servers: Vec<PublicServerItem>,
    pub next_page_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedShareLink {
    pub place_id: String,
    pub link_code: Option<String>,
    pub access_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
}

/// Returns `true` only if `url` parses as `https://` with host `thumbnails.roblox.com`
/// or a subdomain of `.rbxcdn.com`, with no credentials or control characters.
pub fn is_valid_roblox_asset_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c == '\0' || c.is_control()) {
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
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_lc = host.to_ascii_lowercase();
    host_lc == "thumbnails.roblox.com"
        || (host_lc.ends_with(".rbxcdn.com") && host_lc.len() > ".rbxcdn.com".len())
}

/// Keeps `Some(url)` only when it passes `is_valid_roblox_asset_url`, stripping invalid URLs to `None`.
pub fn sanitize_asset_url(url: Option<String>) -> Option<String> {
    url.and_then(|u| {
        let trimmed = u.trim().to_string();
        if is_valid_roblox_asset_url(&trimmed) {
            Some(trimmed)
        } else {
            None
        }
    })
}

/// Extracts a clean `.ROBLOSECURITY` cookie from single-line or bulk formats such as:
/// - `_|WARNING:-DO-NOT-SHARE-THIS...`
/// - `.ROBLOSECURITY=_|WARNING:...`
/// - `username:password:_|WARNING:...`
/// - `username:_|WARNING:...`
pub fn sanitize_cookie(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    if let Some(idx) = trimmed.find("_|WARNING:") {
        let rest = &trimmed[idx..];
        let end = rest
            .find(|c: char| c.is_whitespace() || c == ';' || c == '"' || c == '\'')
            .unwrap_or(rest.len());
        return rest[..end].to_string();
    }
    let mut s = trimmed.to_string();
    if let Some(rest) = s.strip_prefix(".ROBLOSECURITY=") {
        s = rest.trim().to_string();
    }
    if let Some(idx) = s.find(';') {
        s = s[..idx].trim().to_string();
    }
    s
}

fn cookie_header(cookie: &str) -> Result<HeaderValue, String> {
    HeaderValue::from_str(&format!(".ROBLOSECURITY={}", cookie))
        .map_err(|_| "Cookie contains invalid characters".to_string())
}

fn is_valid_auth_ticket(ticket: &str) -> bool {
    !ticket.is_empty()
        && ticket.len() <= 2048
        && !ticket
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '+')
}

fn is_valid_link_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 128
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn extract_link_code_from_url(parsed: &url::Url) -> Option<String> {
    for (k, v) in parsed.query_pairs() {
        if k.eq_ignore_ascii_case("privateServerLinkCode") || k.eq_ignore_ascii_case("linkCode") {
            let trimmed = v.trim();
            if is_valid_link_code(trimmed) {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub async fn validate_cookie(raw_cookie: &str) -> Result<AuthenticatedUser, ApiError> {
    let cookie = sanitize_cookie(raw_cookie);
    if cookie.len() < 30 {
        return Err(ApiError::AuthFailed(
            "Cookie looks too short to be a valid .ROBLOSECURITY token".to_string(),
        ));
    }

    let client = http_client().map_err(ApiError::Transient)?;
    let mut headers = HeaderMap::new();
    headers.insert(COOKIE, cookie_header(&cookie).map_err(ApiError::AuthFailed)?);

    let resp = client
        .get("https://users.roblox.com/v1/users/authenticated")
        .headers(headers)
        .send()
        .await
        .map_err(|e| ApiError::Transient(format!("Network error contacting Roblox: {}", e)))?;

    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        return Err(ApiError::AuthFailed(format!(
            "Invalid or expired cookie (HTTP {})",
            status
        )));
    }
    if !resp.status().is_success() {
        return Err(ApiError::Transient(format!(
            "Roblox authentication check temporarily unavailable (HTTP {})",
            status
        )));
    }

    #[derive(Deserialize)]
    struct AuthResp {
        id: u64,
        name: String,
        #[serde(rename = "displayName")]
        display_name: String,
    }

    let info: AuthResp = resp.json().await.map_err(|e| {
        ApiError::Transient(format!("Failed to parse Roblox user response: {}", e))
    })?;

    let avatar_url = sanitize_asset_url(fetch_avatar_headshot(client, info.id).await.ok().flatten());

    Ok(AuthenticatedUser {
        id: info.id,
        name: info.name,
        display_name: info.display_name,
        avatar_url,
    })
}

async fn fetch_avatar_headshot(
    client: &reqwest::Client,
    user_id: u64,
) -> Result<Option<String>, String> {
    let url = format!(
        "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={}&size=150x150&format=Png&isCircular=false",
        user_id
    );
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Ok(None);
    }

    #[derive(Deserialize)]
    struct ThumbItem {
        #[serde(rename = "imageUrl")]
        image_url: Option<String>,
    }
    #[derive(Deserialize)]
    struct ThumbResp {
        data: Vec<ThumbItem>,
    }

    let parsed: ThumbResp = resp.json().await.map_err(|e| e.to_string())?;
    Ok(parsed.data.into_iter().next().and_then(|d| d.image_url))
}

pub async fn fetch_presences(
    user_ids: &[u64],
    cookie: Option<&str>,
) -> Result<Vec<UserPresenceItem>, String> {
    if user_ids.is_empty() {
        return Ok(Vec::new());
    }
    let client = http_client()?;
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    if let Some(c) = cookie {
        if let Ok(hv) = cookie_header(c) {
            headers.insert(COOKIE, hv);
        }
    }

    let body = serde_json::json!({ "userIds": user_ids });
    let resp = client
        .post("https://presence.roblox.com/v1/presence/users")
        .headers(headers)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Presence request failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Presence API HTTP {}", resp.status().as_u16()));
    }

    #[derive(Deserialize)]
    struct RawPresence {
        #[serde(rename = "userId")]
        user_id: u64,
        #[serde(rename = "userPresenceType")]
        user_presence_type: u32,
        #[serde(rename = "lastLocation")]
        last_location: Option<String>,
    }
    #[derive(Deserialize)]
    struct PresenceResp {
        #[serde(rename = "userPresences")]
        user_presences: Vec<RawPresence>,
    }

    let parsed: PresenceResp = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse presence: {}", e))?;

    Ok(parsed
        .user_presences
        .into_iter()
        .map(|p| UserPresenceItem {
            user_id: p.user_id,
            user_presence_type: p.user_presence_type,
            last_location: p.last_location,
        })
        .collect())
}

pub async fn get_auth_ticket(cookie: &str) -> Result<String, ApiError> {
    let client = http_client().map_err(ApiError::Transient)?;
    let url = "https://auth.roblox.com/v1/authentication-ticket";

    let mut headers = HeaderMap::new();
    headers.insert(COOKIE, cookie_header(cookie).map_err(ApiError::AuthFailed)?);
    headers.insert(REFERER, HeaderValue::from_static("https://www.roblox.com/"));
    headers.insert(ORIGIN, HeaderValue::from_static("https://www.roblox.com"));
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(USER_AGENT, HeaderValue::from_static("Roblox/WinInet"));

    let first = client
        .post(url)
        .headers(headers.clone())
        .body("")
        .send()
        .await
        .map_err(|e| ApiError::Transient(format!("Auth ticket network error: {}", e)))?;

    if let Some(ticket) = first.headers().get("rbx-authentication-ticket") {
        if let Ok(t) = ticket.to_str() {
            if is_valid_auth_ticket(t) {
                return Ok(t.to_string());
            }
        }
    }

    let first_status = first.status().as_u16();
    let csrf = match first
        .headers()
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
    {
        Some(token) if !token.is_empty() => token,
        _ => {
            if first_status == 401 || first_status == 403 {
                return Err(ApiError::AuthFailed(format!(
                    "Failed to obtain CSRF token (HTTP {}). Cookie is invalid or expired.",
                    first_status
                )));
            }
            return Err(ApiError::Transient(format!(
                "Failed to obtain CSRF token (HTTP {}).",
                first_status
            )));
        }
    };

    headers.insert(
        "x-csrf-token",
        HeaderValue::from_str(&csrf)
            .map_err(|_| ApiError::Transient("Invalid CSRF token".to_string()))?,
    );

    let second = client
        .post(url)
        .headers(headers)
        .body("")
        .send()
        .await
        .map_err(|e| ApiError::Transient(format!("Auth ticket step 2 error: {}", e)))?;

    let second_status = second.status().as_u16();
    if second_status == 401 || second_status == 403 {
        return Err(ApiError::AuthFailed(format!(
            "Roblox rejected auth ticket request (HTTP {}). Re-login required.",
            second_status
        )));
    }
    if !second.status().is_success() {
        return Err(ApiError::Transient(format!(
            "Auth ticket temporarily unavailable (HTTP {}).",
            second_status
        )));
    }

    let ticket = second
        .headers()
        .get("rbx-authentication-ticket")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .filter(|s| is_valid_auth_ticket(s))
        .ok_or_else(|| {
            ApiError::Transient(
                "Roblox did not return a valid authentication ticket".to_string(),
            )
        })?;

    Ok(ticket)
}

/// Checks if a URL is a modern Roblox share link (`https://www.roblox.com/share?code=...&type=Server`)
/// on a `roblox.com` host with an allowlisted `linkType`, and extracts `(code, type)`.
pub fn extract_share_code(input: &str) -> Option<(String, String)> {
    let trimmed = input.trim();
    let parsed = url::Url::parse(trimmed).ok()?;
    if parsed.scheme() != "https" {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "roblox.com" && !host.ends_with(".roblox.com") {
        return None;
    }
    let path = parsed.path().to_ascii_lowercase();
    if !path.starts_with("/share") {
        return None;
    }
    let mut code = None;
    let mut link_type = "Server".to_string();
    for (k, v) in parsed.query_pairs() {
        if k.eq_ignore_ascii_case("code") {
            let trimmed_v = v.trim();
            if is_valid_link_code(trimmed_v) {
                code = Some(trimmed_v.to_string());
            }
        } else if k.eq_ignore_ascii_case("type") && !v.trim().is_empty() {
            let canonical = match v.trim().to_ascii_lowercase().as_str() {
                "server" => "Server",
                "experiencedetails" => "ExperienceDetails",
                "experience" => "Experience",
                _ => return None,
            };
            link_type = canonical.to_string();
        }
    }
    code.map(|c| (c, link_type))
}

/// Resolves a modern `https://www.roblox.com/share?code=...&type=Server` link into
/// `placeId` + `linkCode` using Roblox's official sharelinks API.
pub async fn resolve_share_link(
    raw_url: &str,
    cookie: &str,
) -> Result<ResolvedShareLink, String> {
    let (code, link_type) = extract_share_code(raw_url)
        .ok_or_else(|| "Not a valid https://www.roblox.com/share?code=... link".to_string())?;

    let client = http_client()?;
    let endpoint = "https://apis.roblox.com/sharelinks/v1/resolve-link";
    let body = serde_json::json!({
        "linkId": code,
        "linkType": link_type
    });

    let mut headers = HeaderMap::new();
    headers.insert(COOKIE, cookie_header(cookie)?);
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(ORIGIN, HeaderValue::from_static("https://www.roblox.com"));
    headers.insert(REFERER, HeaderValue::from_static("https://www.roblox.com/"));

    let first = client
        .post(endpoint)
        .headers(headers.clone())
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Share link network error: {}", e))?;

    let resp = if first.status().as_u16() == 403 {
        if let Some(csrf) = first
            .headers()
            .get("x-csrf-token")
            .and_then(|v| v.to_str().ok())
        {
            headers.insert(
                "x-csrf-token",
                HeaderValue::from_str(csrf).map_err(|_| "Invalid CSRF token".to_string())?,
            );
            client
                .post(endpoint)
                .headers(headers)
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("Share link resolve step 2 error: {}", e))?
        } else {
            first
        }
    } else {
        first
    };

    if !resp.status().is_success() {
        return Err(format!(
            "Failed to resolve Roblox share link (HTTP {}). Make sure you have at least one valid account signed in.",
            resp.status().as_u16()
        ));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse share link response: {}", e))?;

    // Check privateServerInviteData first
    if let Some(ps) = json.get("privateServerInviteData") {
        let place_id = ps
            .get("placeId")
            .and_then(|v| {
                v.as_u64()
                    .map(|n| n.to_string())
                    .or_else(|| v.as_str().map(|s| s.to_string()))
            })
            .filter(|s| !s.is_empty() && s.parse::<u64>().is_ok())
            .ok_or_else(|| "Share link resolved without a valid placeId".to_string())?;

        let link_code = ps
            .get("linkCode")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| is_valid_link_code(s));

        let access_code = ps
            .get("privateServerAccessCode")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| is_valid_link_code(s));

        return Ok(ResolvedShareLink {
            place_id,
            link_code,
            access_code,
        });
    }

    // Fallback: experienceInviteData
    if let Some(exp) = json.get("experienceInviteData") {
        if let Some(place_id) = exp
            .get("placeId")
            .and_then(|v| {
                v.as_u64()
                    .map(|n| n.to_string())
                    .or_else(|| v.as_str().map(|s| s.to_string()))
            })
            .filter(|s| !s.is_empty() && s.parse::<u64>().is_ok())
        {
            return Ok(ResolvedShareLink {
                place_id,
                link_code: None,
                access_code: None,
            });
        }
    }

    Err("Share link did not contain Private Server or Experience data.".to_string())
}

#[derive(Debug, Clone)]
pub struct ParsedLaunchTarget {
    pub place_id: String,
    pub job_id: Option<String>,
    pub link_code: Option<String>,
}

pub fn parse_launch_target(
    place_input: &str,
    job_input: Option<&str>,
    private_link_input: Option<&str>,
) -> Result<ParsedLaunchTarget, String> {
    let mut place_id = extract_place_id(place_input);
    let mut link_code: Option<String> = None;

    if let Some(priv_raw) = private_link_input {
        let trimmed = priv_raw.trim();
        if !trimmed.is_empty() {
            if place_id.is_none() {
                place_id = extract_place_id(trimmed);
            }
            if let Ok(parsed) = url::Url::parse(trimmed) {
                link_code = extract_link_code_from_url(&parsed);
            } else if is_valid_link_code(trimmed) {
                link_code = Some(trimmed.to_string());
            } else {
                return Err("Invalid private server link or code format.".to_string());
            }
        }
    }

    if link_code.is_none() {
        if let Ok(parsed) = url::Url::parse(place_input.trim()) {
            link_code = extract_link_code_from_url(&parsed);
        }
    }

    let final_place_id = place_id.ok_or_else(|| {
        "Please enter a valid Place ID (digits) or a Roblox game / private server URL.".to_string()
    })?;

    let job_id = match job_input.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw_job) => {
            if uuid::Uuid::parse_str(raw_job).is_err() {
                return Err("Invalid Server Job ID (expected a valid UUID).".to_string());
            }
            Some(raw_job.to_string())
        }
        None => None,
    };

    Ok(ParsedLaunchTarget {
        place_id: final_place_id,
        job_id,
        link_code,
    })
}

fn extract_place_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().all(|c| c.is_ascii_digit()) && trimmed.parse::<u64>().is_ok() {
        return Some(trimmed.to_string());
    }
    if let Ok(parsed) = url::Url::parse(trimmed) {
        if let Some(mut segs) = parsed.path_segments() {
            while let Some(seg) = segs.next() {
                if seg.eq_ignore_ascii_case("games") || seg.eq_ignore_ascii_case("places") {
                    if let Some(id_seg) = segs.next() {
                        if !id_seg.is_empty()
                            && id_seg.chars().all(|c| c.is_ascii_digit())
                            && id_seg.parse::<u64>().is_ok()
                        {
                            return Some(id_seg.to_string());
                        }
                    }
                }
            }
        }
        for (k, v) in parsed.query_pairs() {
            if k.eq_ignore_ascii_case("placeId")
                && !v.is_empty()
                && v.chars().all(|c| c.is_ascii_digit())
                && v.parse::<u64>().is_ok()
            {
                return Some(v.to_string());
            }
        }
    }
    None
}

pub fn build_roblox_launch_uri(
    auth_ticket: &str,
    target: &ParsedLaunchTarget,
) -> Result<String, String> {
    if !is_valid_auth_ticket(auth_ticket) {
        return Err("Refused to build launch URI: invalid authentication ticket.".to_string());
    }
    if target.place_id.is_empty() || target.place_id.parse::<u64>().is_err() {
        return Err("Refused to build launch URI: invalid Place ID.".to_string());
    }

    let launch_time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let btid: u64 = rand::thread_rng().gen_range(100_000_000_000u64..999_999_999_999u64);

    let place_launcher_url = if let Some(ref code) = target.link_code {
        if !is_valid_link_code(code) {
            return Err("Refused to build launch URI: invalid link code.".to_string());
        }
        format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestPrivateGame&browserTrackerId={}&placeId={}&linkCode={}",
            btid,
            target.place_id,
            urlencoding::encode(code)
        )
    } else if let Some(ref job) = target.job_id {
        if uuid::Uuid::parse_str(job).is_err() {
            return Err("Refused to build launch URI: invalid Job ID.".to_string());
        }
        format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestGameJob&browserTrackerId={}&placeId={}&gameId={}&isPlayTogetherGame=false",
            btid,
            target.place_id,
            urlencoding::encode(job)
        )
    } else {
        format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestGame&browserTrackerId={}&placeId={}&isPlayTogetherGame=false",
            btid, target.place_id
        )
    };

    let encoded_launcher = urlencoding::encode(&place_launcher_url);

    Ok(format!(
        "roblox-player:1+launchmode:play+gameinfo:{}+launchtime:{}+placelauncherurl:{}+browsertrackerid:{}+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp",
        auth_ticket, launch_time, encoded_launcher, btid
    ))
}

pub async fn get_place_info(place_input: &str) -> Result<PlaceInfo, String> {
    let place_id = extract_place_id(place_input)
        .ok_or_else(|| "Invalid Place ID or game URL".to_string())?;
    let client = http_client()?;

    let uni_resp = client
        .get(format!(
            "https://apis.roblox.com/universes/v1/places/{}/universe",
            place_id
        ))
        .send()
        .await
        .map_err(|e| format!("Failed to resolve universe: {}", e))?;

    if !uni_resp.status().is_success() {
        return Err(format!(
            "Place {} not found (HTTP {})",
            place_id,
            uni_resp.status().as_u16()
        ));
    }

    #[derive(Deserialize)]
    struct UniResp {
        #[serde(rename = "universeId")]
        universe_id: Option<u64>,
    }
    let uni: UniResp = uni_resp.json().await.map_err(|e| e.to_string())?;
    let universe_id = uni
        .universe_id
        .ok_or_else(|| "Universe ID not found for this place".to_string())?;

    let game_resp = client
        .get(format!(
            "https://games.roblox.com/v1/games?universeIds={}",
            universe_id
        ))
        .send()
        .await
        .map_err(|e| format!("Failed to fetch game details: {}", e))?;

    #[derive(Deserialize)]
    struct Creator {
        name: String,
    }
    #[derive(Deserialize)]
    struct GameItem {
        name: String,
        creator: Creator,
        playing: Option<u64>,
        #[serde(rename = "maxPlayers")]
        max_players: Option<u64>,
    }
    #[derive(Deserialize)]
    struct GamesResp {
        data: Vec<GameItem>,
    }

    let games: GamesResp = game_resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse game info: {}", e))?;
    let game = games
        .data
        .into_iter()
        .next()
        .ok_or_else(|| "Game metadata unavailable".to_string())?;

    let icon_url = sanitize_asset_url(
        async {
            let r = client
                .get(format!(
                    "https://thumbnails.roblox.com/v1/games/icons?universeIds={}&size=150x150&format=Png&isCircular=false",
                    universe_id
                ))
                .send()
                .await
                .ok()?;
            #[derive(Deserialize)]
            struct IconItem {
                #[serde(rename = "imageUrl")]
                image_url: Option<String>,
            }
            #[derive(Deserialize)]
            struct IconsResp {
                data: Vec<IconItem>,
            }
            let parsed: IconsResp = r.json().await.ok()?;
            parsed.data.into_iter().next().and_then(|x| x.image_url)
        }
        .await,
    );

    Ok(PlaceInfo {
        place_id,
        universe_id,
        name: game.name,
        creator_name: game.creator.name,
        playing: game.playing.unwrap_or(0),
        max_players: game.max_players.unwrap_or(0),
        icon_url,
    })
}

pub async fn get_public_servers(
    place_input: &str,
    cursor: Option<String>,
    sort_order: Option<String>,
    exclude_full: Option<bool>,
) -> Result<ServerListPage, String> {
    let place_id = extract_place_id(place_input)
        .ok_or_else(|| "Invalid Place ID".to_string())?;
    let client = http_client()?;

    let order = match sort_order.as_deref().map(str::trim) {
        Some(s) if s.eq_ignore_ascii_case("asc") => "Asc",
        _ => "Desc",
    };
    let exclude = exclude_full.unwrap_or(false);

    let mut url = format!(
        "https://games.roblox.com/v1/games/{}/servers/Public?sortOrder={}&limit=25",
        place_id, order
    );
    if exclude {
        url.push_str("&excludeFullGames=true");
    }
    if let Some(c) = cursor {
        if !c.is_empty() {
            url.push_str(&format!("&cursor={}", urlencoding::encode(&c)));
        }
    }

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Failed to load servers: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Server list unavailable (HTTP {})",
            resp.status().as_u16()
        ));
    }

    #[derive(Deserialize)]
    struct RawServer {
        id: String,
        playing: Option<u32>,
        #[serde(rename = "maxPlayers")]
        max_players: Option<u32>,
        ping: Option<u32>,
        fps: Option<f64>,
    }
    #[derive(Deserialize)]
    struct RawResp {
        #[serde(rename = "nextPageCursor")]
        next_page_cursor: Option<String>,
        data: Vec<RawServer>,
    }

    let parsed: RawResp = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse server list: {}", e))?;

    let servers = parsed
        .data
        .into_iter()
        .map(|s| PublicServerItem {
            id: s.id,
            playing: s.playing.unwrap_or(0),
            max_players: s.max_players.unwrap_or(0),
            ping: s.ping,
            fps: s.fps,
        })
        .filter(|s| !exclude || s.max_players == 0 || s.playing < s.max_players)
        .collect();

    Ok(ServerListPage {
        next_page_cursor: parsed.next_page_cursor,
        servers,
    })
}

/// Checks Roblox's public user profile endpoint to determine whether `user_id` is banned/terminated.
/// Returns `None` on network or transient errors so callers never overwrite ban state spuriously.
pub async fn check_user_is_banned(user_id: u64) -> Option<bool> {
    let client = http_client().ok()?;
    let resp = client
        .get(format!("https://users.roblox.com/v1/users/{}", user_id))
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }

    #[derive(Deserialize)]
    struct UserProfileResp {
        #[serde(rename = "isBanned")]
        is_banned: Option<bool>,
    }

    let parsed: UserProfileResp = resp.json().await.ok()?;
    parsed.is_banned
}

/// Picks the best public server for `place_input` by requesting ascending-population non-full servers,
/// filtering to `playing < max_players`, and sorting by lowest ping then lowest player count.
pub async fn pick_smart_server(place_input: &str) -> Result<PublicServerItem, String> {
    let page =
        get_public_servers(place_input, None, Some("Asc".to_string()), Some(true)).await?;
    let mut candidates: Vec<PublicServerItem> = page
        .servers
        .into_iter()
        .filter(|s| {
            s.max_players > 0
                && s.playing < s.max_players
                && uuid::Uuid::parse_str(&s.id).is_ok()
        })
        .collect();
    candidates.sort_by(|a, b| {
        a.ping
            .unwrap_or(999)
            .cmp(&b.ping.unwrap_or(999))
            .then_with(|| a.playing.cmp(&b.playing))
    });
    candidates
        .into_iter()
        .next()
        .ok_or_else(|| "No available public servers with open slots found.".to_string())
}
