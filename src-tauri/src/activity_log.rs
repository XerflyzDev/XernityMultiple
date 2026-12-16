use crate::storage;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

const MAX_IN_MEMORY_ENTRIES: usize = 500;
const RETAIN_ON_DISK_ENTRIES: usize = 300;
const MAX_LOG_FILE_BYTES: u64 = 1_048_576; // 1 MiB

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: u64,
    pub timestamp: DateTime<Utc>,
    pub level: String,    // "info" | "success" | "warn" | "error"
    pub category: String, // "launch" | "disconnect" | "rejoin" | "queue" | "memory" | "account" | "system"
    pub username: Option<String>,
    pub place_id: Option<String>,
    pub message: String,
}

pub struct ActivityLogger {
    entries: Mutex<VecDeque<LogEntry>>,
    next_id: AtomicU64,
    file_path: PathBuf,
}

impl ActivityLogger {
    pub fn new() -> Self {
        let file_path = storage::data_dir().join("activity.log.jsonl");
        let mut loaded: VecDeque<LogEntry> = VecDeque::with_capacity(RETAIN_ON_DISK_ENTRIES);
        let mut max_id: u64 = 0;

        if file_path.exists() {
            if let Ok(content) = fs::read_to_string(&file_path) {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Ok(entry) = serde_json::from_str::<LogEntry>(trimmed) {
                        if entry.id > max_id {
                            max_id = entry.id;
                        }
                        if loaded.len() >= RETAIN_ON_DISK_ENTRIES {
                            loaded.pop_front();
                        }
                        loaded.push_back(entry);
                    }
                }
            }
        }

        Self {
            entries: Mutex::new(loaded),
            next_id: AtomicU64::new(max_id.saturating_add(1)),
            file_path,
        }
    }

    pub fn record(
        &self,
        app: Option<&AppHandle>,
        level: &str,
        category: &str,
        username: Option<String>,
        place_id: Option<String>,
        message: impl Into<String>,
    ) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let clean_username = username
            .map(|u| u.trim().trim_start_matches('@').to_string())
            .filter(|u| !u.is_empty());
        let clean_place_id = place_id
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());

        let entry = LogEntry {
            id,
            timestamp: Utc::now(),
            level: level.to_string(),
            category: category.to_string(),
            username: clean_username,
            place_id: clean_place_id,
            message: message.into(),
        };

        {
            let mut guard = self.entries.lock().unwrap();
            if guard.len() >= MAX_IN_MEMORY_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(entry.clone());
            self.append_and_rotate_locked(&guard, &entry);
        }

        if let Some(handle) = app {
            let _ = handle.emit("activity-log", &entry);
        }
    }

    fn append_and_rotate_locked(&self, entries: &VecDeque<LogEntry>, entry: &LogEntry) {
        if let Some(parent) = self.file_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        if let Ok(serialized) = serde_json::to_string(entry) {
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.file_path)
            {
                let _ = writeln!(file, "{}", serialized);
            }
        }

        // Keep disk footprint bounded: if file exceeds 1 MiB, rewrite keeping latest 300 entries
        if let Ok(meta) = fs::metadata(&self.file_path) {
            if meta.len() > MAX_LOG_FILE_BYTES {
                let skip = entries.len().saturating_sub(RETAIN_ON_DISK_ENTRIES);
                let mut buf = String::new();
                for item in entries.iter().skip(skip) {
                    if let Ok(line) = serde_json::to_string(item) {
                        buf.push_str(&line);
                        buf.push('\n');
                    }
                }
                let tmp_path = self.file_path.with_extension("jsonl.tmp");
                if fs::write(&tmp_path, buf).is_ok() {
                    if fs::rename(&tmp_path, &self.file_path).is_err() {
                        // Windows fallback if destination is briefly held
                        let _ = fs::copy(&tmp_path, &self.file_path);
                        let _ = fs::remove_file(&tmp_path);
                    }
                }
            }
        }
    }

    pub fn list(&self, limit: usize) -> Vec<LogEntry> {
        let cap = limit.clamp(1, MAX_IN_MEMORY_ENTRIES);
        let guard = self.entries.lock().unwrap();
        guard.iter().rev().take(cap).cloned().collect()
    }

    pub fn clear(&self) -> Result<(), String> {
        let mut guard = self.entries.lock().unwrap();
        guard.clear();
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to prepare log directory: {}", e))?;
        }
        fs::write(&self.file_path, "")
            .map_err(|e| format!("Failed to truncate activity log: {}", e))?;
        Ok(())
    }

    pub fn export_text(&self) -> String {
        let guard = self.entries.lock().unwrap();
        let mut out = String::new();
        for entry in guard.iter() {
            let ts = entry.timestamp.format("%Y-%m-%d %H:%M:%S UTC");
            let level = entry.level.to_ascii_uppercase();
            let category = entry.category.to_ascii_uppercase();
            if let Some(ref user) = entry.username {
                out.push_str(&format!(
                    "[{}] [{}] [{}] (@{}) {}\n",
                    ts, level, category, user, entry.message
                ));
            } else {
                out.push_str(&format!(
                    "[{}] [{}] [{}] {}\n",
                    ts, level, category, entry.message
                ));
            }
        }
        out
    }
}
