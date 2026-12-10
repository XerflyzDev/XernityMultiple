# XernityMultiple

A lightweight, native Windows **Roblox Multi-Instance & Account Manager** built with **Tauri v2 (Rust + Win32 API)** and **React**.

> Clean & safe by design: XernityMultiple does **not** modify FastFlags (`ClientAppSettings.json`) or inject into Roblox client memory.

## Features

- **Dual-Mode Multi-Roblox Engine**
  - Holds `ROBLOX_singletonEvent` and `ROBLOX_singletonMutex` on startup so multiple Roblox Player windows can run simultaneously.
  - Includes an active **Unlock Running Clients** handle sweeper (`NtQuerySystemInformation` + `DuplicateHandle`) that closes singleton handles in already-running `RobloxPlayerBeta.exe` processes.
- **Account Manager + Local Windows DPAPI Encryption**
  - **Built-in Isolated Browser Login**: Opens a clean WebView2 session, automatically captures `.ROBLOSECURITY` once signed in, and closes cleanly.
  - **Single & Bulk Import**: Paste a single cookie or bulk-import multi-line lists / `.txt` files (supports raw `_|WARNING:...`, `user:cookie`, `user:pass:cookie`).
  - **Encrypted Vault Backup / Restore (`.xvault`)**: Migrate accounts and presets safely between PCs using password-protected AES-256-GCM + PBKDF2-HMAC-SHA256 encryption.
  - **App Lock (Master Password)**: Optional salted PBKDF2-HMAC-SHA256 lock screen on startup or on demand.
- **Batch Launcher, Watchdog & Modern Share Links**
  - Launch one or many selected accounts into any **Place ID**, **Game URL**, **Server Job ID**, **Private Server Link**, or modern **`roblox.com/share?code=...&type=Server`** invite link.
  - **Auto-Tag Window Titles**: Automatically detects newly spawned client PIDs and labels each window `@username — Roblox`.
  - **Auto-Rejoin Watchdog**: Monitors launched sessions and automatically relaunches any client that disconnects or exits unexpectedly.
  - Built-in **Public Server Browser** and **Saved Game Presets**.
- **Multi-Monitor Window Manager, System Tray & Global Hotkeys**
  - Live telemetry for all `RobloxPlayerBeta.exe` processes (PID, RAM MB, uptime, state, account link).
  - Tile windows across **any connected monitor** (**Auto Grid**, **2×2**, **3×2**, **Side-by-Side**, **Cascade**, or custom columns).
  - Native **Windows System Tray** with Minimize-to-Tray on close.
  - System-wide Windows Hotkeys:
    - `Ctrl + Shift + G` — Arrange Roblox windows (Auto Grid)
    - `Ctrl + Shift + M` — Minimize all Roblox windows
    - `Ctrl + Shift + U` — Unlock running Roblox clients
- **Discord Rich Presence (Native Windows IPC)**
  - Zero-dependency Windows Named Pipe Discord RPC client with automatic reconnect and live preview.
  - Shows active Roblox client count, current game title & icon, elapsed timer, and optional GitHub link button—without ever leaking Roblox usernames, User IDs, or private server codes.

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
