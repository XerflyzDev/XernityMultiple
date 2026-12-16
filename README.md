# XernityMultiple

A lightweight, native Windows **Roblox Multi-Instance & Account Manager** built with **Tauri v2 (Rust + Win32 API)** and **React**, styled in a crisp **Vercel monochrome Dark & Light theme** with bundled offline Geist typography.

> Clean & safe by design: XernityMultiple does **not** modify FastFlags (`ClientAppSettings.json`) or inject into Roblox client memory.

## Features (v1.8.0)

- **Live Activity & Event Logs**
  - **Persistent Overnight Event Feed**: Records launches (with mode), disconnects (Error 277/278/267/279/273, hung windows, presence drops, RAM limit restarts, unexpected exits), Auto-Rejoin recoveries & network outages, Queue Runner activity, RAM cleanups, and account status changes to a bounded `activity.log.jsonl` file (auto-rotates above 1 MB, keeping the latest 300 entries across restarts) without ever logging cookies, auth tickets, passwords, or private server link codes.
  - **Live Filtering, Unread Alert Badge & `.txt` Export**: Stream events live into the **Activity Logs** tab with compact summary stats, category pills (`Launch`, `Disconnect`, `Rejoin`, `Queue`, `Memory`, `Account`, `System`), a **Warn & Error only** toggle, instant `@username` / Place ID / message search, unread sidebar alert counter, 2-click clear confirmation, and 1-click `.txt` export.
- **Queue Runner, Per-Account Map Targets & Smart Server**
  - **Queue Runner (Max Concurrent + Auto-Backfill)**: Launch large batches of accounts while keeping at most `Max` (`1–30`) Roblox windows open at once. Live `Queued` / `Running` badges and Sidebar telemetry track active slots; marking an account **Finished** stops its client and automatically backfills the next queued account while skipping Finished & Banned accounts.
  - **Per-Account Map Targets**: Assign an optional Place ID, Server Job ID, or Private Server link directly to individual accounts (with 1-click **Copy from Launcher** & **Clear**), then toggle **Per-Account** on the Launch Bar so each account launches into its own map.
  - **Smart Server Selection**: Enable **Smart Server** on the Launch Bar to automatically pick a low-ping, low-player public server without manually browsing server lists.
- **AFK Performance, Safe RAM Management & Quick Mode Presets**
  - **Safe RAM Cleanup (`EmptyWorkingSet`)**: 1-click **Clean RAM** in Instances or scheduled periodic working-set trimming without touching Roblox client memory, plus optional **RAM Limit Auto-Restart** to recover leaking overnight clients.
  - **Auto-Minimize, Quick Resize & Auto-Close Timer**: Automatically minimize or resize (`640×360`, `800×450`, `1024×576`, or custom) Roblox windows to minimize GPU usage, and arm an **Auto-Close Timer** (`1h / 2h / 4h / 8h`) with live `hh:mm:ss` countdown in Instances and Sidebar.
  - **1-Click Quick Mode Presets**: Instantly configure Settings for **AFK Overnight** or **Active Multi-Window** farming.
- **Full AFK, Disconnect & Network-Recovery Auto-Rejoin Engine**
  - **Read-Only Roblox Log Tailing**: Safely tails `%LOCALAPPDATA%\Roblox\logs\*_Player_*.log` (read-only, zero FastFlags or memory injection) to detect **AFK 20-min kicks (Error 278)**, **server kicks (Error 267)**, **network drops (Error 277)**, **failed connections (Error 279)**, and generic disconnects (`266/278/529`), while automatically pausing on **Error 273** (same account launched elsewhere) so it never fights your other device.
  - **Win32 Hung-Window & Presence Backup**: Detects frozen ("Not Responding") Roblox windows via Win32 `IsHungAppWindow` (18s sustained) and runs batched Roblox Presence API verification (~30s) to recover stuck clients automatically.
  - **Internet Outage Recovery Queue**: Probes Roblox connectivity during outages, keeps disconnected guarded sessions queued without burning retry counts, shows live offline/rejoining banners in the UI and Sidebar, and smoothly rejoins once internet returns (with staggered launches, optional **Auto Grid** re-tiling, and optional public-server fallback when a target Job ID closes).

- **Automatic Place ID History & Quick Map Picker**
  - Automatically remembers every looked-up or launched Place ID (game name, icon, launch count, and last Job ID / Private Server link) with background metadata enrichment.
  - Switch between previously played maps in **1 click** via the Launch Bar quick-pick chips, searchable **All Maps** popover (with pin/unpin, delete, and Clear Unpinned), or the **Recent Maps** selector in the Public Server Browser.
- **Force Update Policy & 1-Click Verified Self-Updater**
  - **1-Click In-App Updater**: Click the Sidebar `Update vX.Y.Z` button (or **Update Now** on a forced update screen) to download `XernityMultiple.exe` directly from GitHub Releases with live progress, constant-time **SHA-256 verification** (`subtle::ConstantTimeEq`) against `SHA256SUMS.txt`, atomic zero-script Windows `.exe` self-replacement, and automatic clean restart + `.old` cleanup.
  - **Strict URL & Redirect Guard**: Refuses any policy, download, or checksum URL outside `https://github.com/XerflyzDev/XernityMultiple/releases/` and enforces HTTPS-only GitHub redirects.
  - **Force Update Enforcement (Offline-Safe)**: Checks `update-policy.json` on startup (and stays fully usable offline if GitHub is unreachable). When `currentVersion < minVersion`, both the UI (non-dismissible **Update Required** screen) and Rust backend block launching or account changes until updated.
- **Dual-Mode Multi-Roblox Engine & Pre-Flight Checks**
  - Holds `ROBLOX_singletonEvent` and `ROBLOX_singletonMutex` on startup so multiple Roblox Player windows can run simultaneously.
  - Active **Unlock Running Clients** handle sweeper (`NtQuerySystemInformation` + `DuplicateHandle`) closes singleton handles in already-running `RobloxPlayerBeta.exe` processes.
  - **Roblox Installation Pre-Flight Check**: Detects missing Roblox installations or active Roblox Player updates before launching so auth tickets aren't wasted.
- **Account Manager, DPAPI Encryption & Security Hardening**
  - **Strict CSP & Offline Fonts**: Ships with a strict WebView2 Content Security Policy and locally bundled Geist Sans / Geist Mono fonts (zero external font requests).
  - **Backend-Enforced App Lock**: Optional salted PBKDF2-HMAC-SHA256 Master Password (8+ chars) verified by the Rust backend before any IPC command executes or UI state hydrates.
  - **Built-in Isolated Browser Login**: Opens an incognito WebView2 session with Roblox navigation guards, captures `.ROBLOSECURITY` automatically, and closes cleanly.
  - **Single & Bulk Import**: Paste a single cookie or bulk-import multi-line lists / `.txt` files (supports raw `_|WARNING:...`, `user:cookie`, `user:pass:cookie`).
  - **Encrypted Vault Backup / Restore (`.xvault`)**: Migrate accounts and presets safely between PCs using password-protected AES-256-GCM + PBKDF2-HMAC-SHA256 encryption (8+ char password).
- **Batch Launcher, Watchdog & Public Server Browser**
  - Launch one or many selected accounts into any **Place ID**, **Game URL**, **Server Job ID**, **Private Server Link**, or **`roblox.com/share?code=...&type=Server`** link—with **Cancel Batch Launch**, retained per-account error summaries, and live **Running** indicators on active accounts.
  - **Auto-Tag Window Titles**: Automatically detects newly spawned client PIDs and labels each window `@username — Roblox`.
  - **Auto-Rejoin Watchdog**: Monitors launched sessions every 6 seconds and automatically recovers clients that crash, freeze, get AFK-kicked, lose internet, or disconnect.
  - Built-in **Public Server Browser** (sortable by Lowest/Highest Players with an **Exclude Full** filter) and **Saved Game Presets**.
- **Multi-Monitor Window Manager, System Tray & Global Hotkeys**
  - Live telemetry for verified `RobloxPlayerBeta.exe` processes (PID, RAM MB, uptime, state, account link) with confirmation before terminating all clients.
  - Tile windows across **any connected monitor** (**Auto Grid**, **2×2**, **3×2**, **Side-by-Side**, **Cascade**, or custom columns).
  - Native **Windows System Tray** with Minimize-to-Tray on close and **GitHub Release Update Checker** in the sidebar.
  - System-wide Windows Hotkeys:
    - `Ctrl + Shift + G` — Arrange Roblox windows (Auto Grid)
    - `Ctrl + Shift + M` — Minimize all Roblox windows
    - `Ctrl + Shift + U` — Unlock running Roblox clients
- **Immutable Built-In Discord Rich Presence (Native Windows IPC)**
  - Always-on, locked zero-dependency Windows Named Pipe Discord RPC client with automatic reconnect and live preview.
  - Displays active Roblox client count, current game title & icon, and elapsed timer without ever exposing Roblox usernames, User IDs, or private server codes.

## Development & Building

### Prerequisites
- Windows 10/11 (with WebView2 runtime)
- Node.js 20+
- Rust toolchain (`x86_64-pc-windows-msvc`) + Visual Studio C++ Build Tools

### Commands
```powershell
# Install frontend dependencies
npm install

# Run in development mode
npm run tauri dev

# Build standalone release executable
npm run tauri -- build --no-bundle
```
The compiled standalone executable is output to `src-tauri\target\release\xernity-multiple.exe`.

## Triggering a Force Update (Maintainer Guide)

XernityMultiple checks `https://raw.githubusercontent.com/XerflyzDev/XernityMultiple/main/update-policy.json` alongside GitHub `releases/latest` on startup.

1. Publish a GitHub Release containing `XernityMultiple.exe` and `SHA256SUMS.txt` (generated with the exact SHA-256 of `XernityMultiple.exe`).
2. Edit `update-policy.json` in the repository root and push to `main`:
   - Raise `"latestVersion"` to advertise an optional 1-click update in the Sidebar.
   - Raise `"minVersion"` to require all older clients (`currentVersion < minVersion`) to update via the full-screen **Update Required** flow before continuing.
   - Customize `"message"` to explain the security fix or release highlights.
