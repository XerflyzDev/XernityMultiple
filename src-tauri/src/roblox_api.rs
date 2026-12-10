use rand::Rng;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE, COOKIE, ORIGIN, REFERER, USER_AGENT};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const RBX_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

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

fn build_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(RBX_UA)
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))
}

fn cookie_header(cookie: &str) -> Result<HeaderValue, String> {
    HeaderValue::from_str(&format!(".ROBLOSECURITY={}", cookie))
        .map_err(|_| "Cookie contains invalid characters".to_string())
}

pub async fn validate_cookie(raw_cookie: &str) -> Result<AuthenticatedUser, String> {
    let cookie = sanitize_cookie(raw_cookie);
    if cookie.len() < 30 {
        return Err("Cookie looks too short to be a valid .ROBLOSECURITY token".to_string());
    }

    let client = build_client()?;
    let mut headers = HeaderMap::new();
    headers.insert(COOKIE, cookie_header(&cookie)?);

    let resp = client
        .get("https://users.roblox.com/v1/users/authenticated")
        .headers(headers)
        .send()
        .await
        .map_err(|e| format!("Network error contacting Roblox: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Invalid or expired cookie (HTTP {})",
            resp.status().as_u16()
        ));
    }

    #[derive(Deserialize)]
    struct AuthResp {
        id: u64,
        name: String,
        #[serde(rename = "displayName")]
        display_name: String,
    }

    let info: AuthResp = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse Roblox user response: {}", e))?;

    let avatar_url = fetch_avatar_headshot(&client, info.id).await.ok().flatten();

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
    let client = build_client()?;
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

pub async fn get_auth_ticket(cookie: &str) -> Result<String, String> {
    let client = build_client()?;
    let url = "https://auth.roblox.com/v1/authentication-ticket";

    let mut headers = HeaderMap::new();
    headers.insert(COOKIE, cookie_header(cookie)?);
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
        .map_err(|e| format!("Auth ticket network error: {}", e))?;

    if let Some(ticket) = first.headers().get("rbx-authentication-ticket") {
        if let Ok(t) = ticket.to_str() {
            if !t.is_empty() {
                return Ok(t.to_string());
            }
        }
    }

    let csrf = first
        .headers()
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            format!(
                "Failed to obtain CSRF token (HTTP {}). Cookie may be expired.",
                first.status().as_u16()
            )
        })?;

    headers.insert(
        "x-csrf-token",
        HeaderValue::from_str(&csrf).map_err(|_| "Invalid CSRF token".to_string())?,
    );

    let second = client
        .post(url)
        .headers(headers)
        .body("")
        .send()
        .await
        .map_err(|e| format!("Auth ticket step 2 error: {}", e))?;

    if !second.status().is_success() {
        return Err(format!(
            "Roblox rejected auth ticket request (HTTP {}). Re-login may be required.",
            second.status().as_u16()
        ));
    }

    let ticket = second
        .headers()
        .get("rbx-authentication-ticket")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Roblox did not return an authentication ticket".to_string())?;

    Ok(ticket)
}

/// Checks if a URL is a modern Roblox share link (`roblox.com/share?code=...&type=Server`)
/// and extracts `(code, type)`.
pub fn extract_share_code(input: &str) -> Option<(String, String)> {
    let trimmed = input.trim();
    let parsed = url::Url::parse(trimmed).ok()?;
    let path = parsed.path().to_ascii_lowercase();
    if !path.starts_with("/share") {
        return None;
    }
    let mut code = None;
    let mut link_type = "Server".to_string();
    for (k, v) in parsed.query_pairs() {
        if k.eq_ignore_ascii_case("code") && !v.trim().is_empty() {
            code = Some(v.trim().to_string());
        } else if k.eq_ignore_ascii_case("type") && !v.trim().is_empty() {
            link_type = v.trim().to_string();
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
        .ok_or_else(|| "Not a valid roblox.com/share?code=... link".to_string())?;

    let client = build_client()?;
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
            .and_then(|v| v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().map(|s| s.to_string())))
            .ok_or_else(|| "Share link resolved without a placeId".to_string())?;

        let link_code = ps
            .get("linkCode")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty());

        let access_code = ps
            .get("privateServerAccessCode")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty());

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
            .and_then(|v| v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().map(|s| s.to_string())))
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
                for (k, v) in parsed.query_pairs() {
                    if k.eq_ignore_ascii_case("privateServerLinkCode")
                        || k.eq_ignore_ascii_case("linkCode")
                    {
                        if !v.trim().is_empty() {
                            link_code = Some(v.trim().to_string());
                            break;
                        }
                    }
                }
            } else if trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                link_code = Some(trimmed.to_string());
            }
        }
    }

    if link_code.is_none() {
        if let Ok(parsed) = url::Url::parse(place_input.trim()) {
            for (k, v) in parsed.query_pairs() {
                if k.eq_ignore_ascii_case("privateServerLinkCode")
                    || k.eq_ignore_ascii_case("linkCode")
                {
                    if !v.trim().is_empty() {
                        link_code = Some(v.trim().to_string());
                        break;
                    }
                }
            }
        }
    }

    let final_place_id = place_id.ok_or_else(|| {
        "Please enter a valid Place ID (digits) or a Roblox game / private server URL.".to_string()
    })?;

    let job_id = job_input
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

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
    if trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Some(trimmed.to_string());
    }
    if let Ok(parsed) = url::Url::parse(trimmed) {
        if let Some(mut segs) = parsed.path_segments() {
            while let Some(seg) = segs.next() {
                if seg.eq_ignore_ascii_case("games") || seg.eq_ignore_ascii_case("places") {
                    if let Some(id_seg) = segs.next() {
                        if !id_seg.is_empty() && id_seg.chars().all(|c| c.is_ascii_digit()) {
                            return Some(id_seg.to_string());
                        }
                    }
                }
            }
        }
        for (k, v) in parsed.query_pairs() {
            if k.eq_ignore_ascii_case("placeId") && v.chars().all(|c| c.is_ascii_digit()) {
                return Some(v.to_string());
            }
        }
    }
    None
}

pub fn build_roblox_launch_uri(
    auth_ticket: &str,
    target: &ParsedLaunchTarget,
    randomize_btid: bool,
) -> String {
    let launch_time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let btid: u64 = if randomize_btid {
        rand::thread_rng().gen_range(100_000_000_000u64..999_999_999_999u64)
    } else {
        55393295400
    };

    let place_launcher_url = if let Some(ref code) = target.link_code {
        format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestPrivateGame&browserTrackerId={}&placeId={}&linkCode={}",
            btid,
            target.place_id,
            urlencoding::encode(code)
        )
    } else if let Some(ref job) = target.job_id {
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

    format!(
        "roblox-player:1+launchmode:play+gameinfo:{}+launchtime:{}+placelauncherurl:{}+browsertrackerid:{}+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp",
        auth_ticket, launch_time, encoded_launcher, btid
    )
}

pub async fn get_place_info(place_input: &str) -> Result<PlaceInfo, String> {
    let place_id = extract_place_id(place_input)
        .ok_or_else(|| "Invalid Place ID or game URL".to_string())?;
    let client = build_client()?;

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

    let icon_url = async {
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
    .await;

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
) -> Result<ServerListPage, String> {
    let place_id = extract_place_id(place_input)
        .ok_or_else(|| "Invalid Place ID".to_string())?;
    let client = build_client()?;

    let mut url = format!(
        "https://games.roblox.com/v1/games/{}/servers/Public?sortOrder=Desc&limit=25",
        place_id
    );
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

    Ok(ServerListPage {
        next_page_cursor: parsed.next_page_cursor,
        servers: parsed
            .data
            .into_iter()
            .map(|s| PublicServerItem {
                id: s.id,
                playing: s.playing.unwrap_or(0),
                max_players: s.max_players.unwrap_or(0),
                ping: s.ping,
                fps: s.fps,
            })
            .collect(),
    })
}
