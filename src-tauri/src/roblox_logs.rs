use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MAX_READ_BYTES: usize = 256 * 1024;
const NEW_LOG_MAX_AGE: Duration = Duration::from_secs(90);

/// Resolves `%LOCALAPPDATA%\Roblox\logs` via `dirs::data_local_dir()`.
pub fn logs_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("Roblox").join("logs"))
}

fn is_player_log_path(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.contains("_player_") && lower.ends_with(".log")
}

/// Lists all current `*_Player_*.log` (including `*_Player_*_last.log`) files in `logs_dir()`.
pub fn snapshot_player_logs() -> HashSet<PathBuf> {
    let mut result = HashSet::new();
    let Some(dir) = logs_dir() else {
        return result;
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return result;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if is_player_log_path(&path) && path.is_file() {
            result.insert(path);
        }
    }
    result
}

/// Finds the newest unclaimed `*_Player_*.log` file not present in `known_before`
/// (and not already in `claimed_logs`), modified within the last 90 seconds.
pub fn find_new_player_log(
    known_before: &HashSet<PathBuf>,
    claimed_logs: &HashSet<PathBuf>,
) -> Option<PathBuf> {
    let dir = logs_dir()?;
    let entries = fs::read_dir(dir).ok()?;

    let mut best: Option<(SystemTime, PathBuf)> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        if !is_player_log_path(&path) {
            continue;
        }
        if known_before.contains(&path) || claimed_logs.contains(&path) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(modified) = meta.modified() else {
            continue;
        };

        let within_window = match modified.elapsed() {
            Ok(age) => age <= NEW_LOG_MAX_AGE,
            // Slightly future mtime due to clock skew — still accept as newly created
            Err(_) => true,
        };
        if !within_window {
            continue;
        }

        let is_newer = match &best {
            None => true,
            Some((prev_time, _)) => modified > *prev_time,
        };
        if is_newer {
            best = Some((modified, path));
        }
    }

    best.map(|(_, p)| p)
}

/// Returns `true` if a disconnect reason indicates Error 273 (same account launched elsewhere).
pub fn is_same_account_error(reason: &str) -> bool {
    reason.contains("273") || reason.to_ascii_lowercase().contains("same account")
}

/// Inspects newly appended bytes in a Roblox Player log file (read-only) starting at `*offset`.
/// Caps each read at 256 KB, advances `*offset`, and returns a confirmed disconnect/kick reason
/// without matching normal server teleports.
pub fn check_log_for_disconnect(path: &Path, offset: &mut u64) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();

    if len < *offset {
        *offset = 0;
    }
    if len == *offset {
        return None;
    }

    file.seek(SeekFrom::Start(*offset)).ok()?;

    let remaining = (len - *offset) as usize;
    let to_read = remaining.min(MAX_READ_BYTES);
    let mut buf = vec![0u8; to_read];
    let bytes_read = file.read(&mut buf).ok()?;
    if bytes_read == 0 {
        return None;
    }

    // If we hit the 256 KB cap and there's a newline, back up to the last complete line
    // so we never split a disconnect marker across chunk boundaries.
    let usable_len = if bytes_read == MAX_READ_BYTES && remaining > MAX_READ_BYTES {
        buf[..bytes_read]
            .iter()
            .rposition(|&b| b == b'\n')
            .map(|pos| pos + 1)
            .unwrap_or(bytes_read)
    } else {
        bytes_read
    };

    *offset = offset.saturating_add(usable_len as u64);

    let text = String::from_utf8_lossy(&buf[..usable_len]);
    let mut specific_match: Option<String> = None;
    let mut generic_match: Option<String> = None;

    for line in text.lines() {
        let lower = line.to_ascii_lowercase();

        // Priority 1: Error 273 (same account launched elsewhere) — stop immediately so we never fight the user's other device
        if lower.contains("errorcode: 273")
            || lower.contains("errorcode:273")
            || lower.contains("reason: 273")
            || lower.contains("reason:273")
            || lower.contains("same account launched")
        {
            return Some("Same account launched elsewhere (Error 273)".to_string());
        }

        if specific_match.is_none() {
            if lower.contains("idle for 20 minutes") || lower.contains("kicked due to inactivity") {
                specific_match = Some("AFK 20-min kick (Error 278)".to_string());
            } else if lower.contains("you were kicked")
                || lower.contains("you have been kicked")
                || lower.contains("errorcode: 267")
                || lower.contains("errorcode:267")
                || lower.contains("reason: 267")
                || lower.contains("reason:267")
            {
                specific_match = Some("Kicked from server (Error 267)".to_string());
            } else if lower.contains("errorcode: 277")
                || lower.contains("errorcode:277")
                || lower.contains("reason: 277")
                || lower.contains("reason:277")
                || lower.contains("lost connection with reason")
                || lower.contains("connection lost")
            {
                specific_match = Some("Network disconnected (Error 277)".to_string());
            } else if lower.contains("errorcode: 279")
                || lower.contains("errorcode:279")
                || lower.contains("reason: 279")
                || lower.contains("reason:279")
                || lower.contains("failed to connect to the game")
            {
                specific_match = Some("Failed to connect (Error 279)".to_string());
            }
        }

        if generic_match.is_none()
            && (lower.contains("errorcode: 266")
                || lower.contains("errorcode:266")
                || lower.contains("errorcode: 278")
                || lower.contains("errorcode:278")
                || lower.contains("errorcode: 529")
                || lower.contains("errorcode:529")
                || lower.contains("reason: 266")
                || lower.contains("reason:266")
                || lower.contains("reason: 278")
                || lower.contains("reason:278")
                || lower.contains("reason: 529")
                || lower.contains("reason:529"))
        {
            generic_match = Some("Disconnected from Roblox server".to_string());
        }
    }

    specific_match.or(generic_match)
}
