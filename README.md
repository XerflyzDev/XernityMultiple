# XernityMultiple

A lightweight, native Windows **Roblox Multi-Instance & Account Manager** built with **Tauri v2 (Rust + Win32 API)** and **React**, styled in a crisp **Vercel monochrome Dark & Light theme** with bundled offline Geist typography.

> Clean & safe by design: XernityMultiple does **not** modify FastFlags (`ClientAppSettings.json`) or inject into Roblox client memory.

## Features (v1.4.0)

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
  - **Auto-Rejoin Watchdog**: Monitors launched sessions and automatically relaunches any client that disconnects or exits unexpectedly.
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
