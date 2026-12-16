import React, { useEffect, useRef, useState } from "react";
import {
  Save,
  Shield,
  CheckCircle2,
  Download,
  Upload,
  Lock,
  Unlock,
  Keyboard,
  Radio,
  RefreshCw,
} from "lucide-react";
import type {
  AppLockStatus,
  AppSettings,
  DiscordRpcStatus,
  MonitorInfo,
} from "../types";

interface SettingsViewProps {
  settings: AppSettings;
  monitors: MonitorInfo[];
  appLock: AppLockStatus;
  discordStatus: DiscordRpcStatus | null;
  onSave: (s: AppSettings) => Promise<void>;
  onReconnectDiscordRpc: () => Promise<void>;
  onConfigureAppLock: (
    enable: boolean,
    currentPassword?: string,
    newPassword?: string
  ) => Promise<void>;
  onExportBackup: (password: string) => Promise<void>;
  onImportBackup: (vaultJson: string, password: string) => Promise<void>;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  settings,
  monitors,
  appLock,
  discordStatus,
  onSave,
  onReconnectDiscordRpc,
  onConfigureAppLock,
  onExportBackup,
  onImportBackup,
}) => {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [reconnectingRpc, setReconnectingRpc] = useState(false);
  const [saving, setSaving] = useState(false);
  const [savedNotice, setSavedNotice] = useState(false);

  // Encrypted Vault Backup / Restore state
  const [exportPwd, setExportPwd] = useState("");
  const [exporting, setExporting] = useState(false);
  const [importPwd, setImportPwd] = useState("");
  const [importFileText, setImportFileText] = useState<string | null>(null);
  const [importFileName, setImportFileName] = useState<string>("");
  const [importing, setImporting] = useState(false);
  const vaultFileRef = useRef<HTMLInputElement | null>(null);

  // Master Password App Lock state
  const [curLockPwd, setCurLockPwd] = useState("");
  const [newLockPwd, setNewLockPwd] = useState("");
  const [updatingLock, setUpdatingLock] = useState(false);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await onSave(draft);
      setSavedNotice(true);
      setTimeout(() => setSavedNotice(false), 2200);
    } finally {
      setSaving(false);
    }
  };

  const handleReconnectDiscord = async () => {
    setReconnectingRpc(true);
    try {
      await onReconnectDiscordRpc();
    } finally {
      setReconnectingRpc(false);
    }
  };

  const handleExport = async (e: React.FormEvent) => {
    e.preventDefault();
    if (exportPwd.length < 8) return;
    setExporting(true);
    try {
      await onExportBackup(exportPwd);
      setExportPwd("");
    } finally {
      setExporting(false);
    }
  };

  const handlePickVault = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setImportFileName(file.name);
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        setImportFileText(reader.result);
      }
    };
    reader.readAsText(file);
    e.target.value = "";
  };

  const handleImport = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!importFileText || !importPwd) return;
    setImporting(true);
    try {
      await onImportBackup(importFileText, importPwd);
      setImportPwd("");
      setImportFileText(null);
      setImportFileName("");
    } finally {
      setImporting(false);
    }
  };

  const handleEnableOrUpdateLock = async (e: React.FormEvent) => {
    e.preventDefault();
    setUpdatingLock(true);
    try {
      await onConfigureAppLock(true, curLockPwd || undefined, newLockPwd);
      setCurLockPwd("");
      setNewLockPwd("");
    } finally {
      setUpdatingLock(false);
    }
  };

  const handleDisableLock = async () => {
    setUpdatingLock(true);
    try {
      await onConfigureAppLock(false, curLockPwd, undefined);
      setCurLockPwd("");
      setNewLockPwd("");
    } finally {
      setUpdatingLock(false);
    }
  };

  return (
    <div className="flex flex-col h-full min-h-0">
      <header className="h-14 px-5 border-b border-border bg-background flex items-center justify-between shrink-0">
        <h1 className="text-[15px] font-semibold tracking-[-0.025em] text-foreground">
          Settings
        </h1>
        {savedNotice && (
          <span className="inline-flex items-center gap-1.5 text-[12px] text-emerald-500">
            <CheckCircle2 className="w-3.5 h-3.5" /> Settings saved
          </span>
        )}
      </header>

      <div className="flex-1 overflow-y-auto p-6">
        <div className="max-w-2xl space-y-8 pb-8">
          {/* Core Engine & Automation Form */}
          <form onSubmit={handleSave} className="space-y-6">
            <section className="space-y-3">
              <h2 className="text-[13.5px] font-semibold text-foreground tracking-[-0.015em]">
                Multi-Instance & Watchdog
              </h2>

              <div className="rounded-lg border border-border bg-card divide-y divide-border">
                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Enable Multi-Roblox on startup
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Holds <code className="font-mono text-foreground">ROBLOX_singletonEvent</code>{" "}
                      and <code className="font-mono text-foreground">ROBLOX_singletonMutex</code>{" "}
                      so multiple Roblox Player windows can run simultaneously.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.multiRobloxEnabled}
                    onChange={(e) =>
                      setDraft({ ...draft, multiRobloxEnabled: e.target.checked })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Auto-close singleton handles before each launch
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Clears active singleton handles inside existing{" "}
                      <code className="font-mono">RobloxPlayerBeta.exe</code> processes before
                      launching the next account.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.autoCloseSingletonHandles}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        autoCloseSingletonHandles: e.target.checked,
                      })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Auto-tag Roblox window titles (@username — Roblox)
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Automatically detects the newly spawned client PID and renames its
                      title bar to match the launched account.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.autoTagWindowTitle}
                    onChange={(e) =>
                      setDraft({ ...draft, autoTagWindowTitle: e.target.checked })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Enable Auto-Rejoin Watchdog by default
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Monitors launched clients every 6 seconds and automatically relaunches
                      them into the same server if they crash or disconnect.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.autoRejoinEnabled}
                    onChange={(e) =>
                      setDraft({ ...draft, autoRejoinEnabled: e.target.checked })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Detect disconnects, Error 277/279/267, AFK 20-min kicks & frozen windows
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Uses read-only Roblox log tailing, Roblox Presence verification, and
                      Win32 hung-window checks to recover clients stuck on disconnect prompts
                      or network outages.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.autoRejoinOnDisconnect}
                    onChange={(e) =>
                      setDraft({ ...draft, autoRejoinOnDisconnect: e.target.checked })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Auto-arrange windows (Auto Grid) after Auto-Rejoin
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Automatically re-tiles Roblox windows on your default monitor once a
                      rejoined client opens its window.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.autoArrangeAfterRejoin}
                    onChange={(e) =>
                      setDraft({ ...draft, autoArrangeAfterRejoin: e.target.checked })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Fallback to public server if target Job ID closes
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      After 2 unsuccessful attempts to rejoin a specific Server Job ID,
                      automatically falls back to a public server in the same Place ID.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.rejoinFallbackPublic}
                    onChange={(e) =>
                      setDraft({ ...draft, rejoinFallbackPublic: e.target.checked })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>
              </div>
            </section>

            {/* Launch, Desktop & Tray */}
            <section className="space-y-3">
              <h2 className="text-[13.5px] font-semibold text-foreground tracking-[-0.015em]">
                Launch, Tray & Hotkeys
              </h2>

              <div className="rounded-lg border border-border bg-card divide-y divide-border">
                <div className="p-4 flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Default Batch Launch Delay (ms)
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Staggers multi-account launches to avoid CPU spikes (Recommended: 3000–5000 ms).
                    </div>
                  </div>
                  <input
                    type="number"
                    min={0}
                    max={60000}
                    step={500}
                    value={draft.launchDelayMs}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        launchDelayMs: Math.max(0, Number(e.target.value) || 0),
                      })
                    }
                    className="w-28 h-9 px-2.5 rounded-md bg-background border border-input font-mono tabular-nums text-[12.5px] text-foreground"
                  />
                </div>

                {monitors.length > 0 && (
                  <div className="p-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-[13px] font-medium text-foreground">
                        Default Tiling Monitor
                      </div>
                      <div className="text-[12px] text-muted-foreground mt-0.5">
                        Target display used by System Tray and global hotkeys when arranging windows.
                      </div>
                    </div>
                    <select
                      value={draft.preferredMonitorIndex}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          preferredMonitorIndex: Number(e.target.value),
                        })
                      }
                      className="h-9 px-2.5 rounded-md bg-background border border-input text-[12.5px] text-foreground"
                    >
                      {monitors.map((m) => (
                        <option key={m.index} value={m.index}>
                          {m.name}
                        </option>
                      ))}
                    </select>
                  </div>
                )}

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Minimize to System Tray on Close
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Clicking the window close button hides XernityMultiple to the taskbar tray
                      so Multi-Roblox and Watchdog keep running in the background.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.minimizeToTray}
                    onChange={(e) =>
                      setDraft({ ...draft, minimizeToTray: e.target.checked })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-foreground flex items-center gap-1.5">
                      <Keyboard className="w-3.5 h-3.5" />
                      Global Windows Hotkeys
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-1 flex flex-wrap gap-2">
                      <span>
                        <code className="px-1.5 py-0.5 rounded bg-secondary border border-border font-mono text-[11px] text-foreground">
                          Ctrl+Shift+G
                        </code>{" "}
                        Auto Grid
                      </span>
                      <span>
                        <code className="px-1.5 py-0.5 rounded bg-secondary border border-border font-mono text-[11px] text-foreground">
                          Ctrl+Shift+M
                        </code>{" "}
                        Minimize All
                      </span>
                      <span>
                        <code className="px-1.5 py-0.5 rounded bg-secondary border border-border font-mono text-[11px] text-foreground">
                          Ctrl+Shift+U
                        </code>{" "}
                        Unlock Clients
                      </span>
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.globalHotkeysEnabled}
                    onChange={(e) =>
                      setDraft({ ...draft, globalHotkeysEnabled: e.target.checked })
                    }
                    className="w-4 h-4 accent-foreground shrink-0"
                  />
                </label>
              </div>
            </section>

            <div>
              <button
                type="submit"
                disabled={saving}
                className="h-9 px-4 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[13px] font-medium inline-flex items-center gap-2 transition-opacity disabled:opacity-45"
              >
                <Save className="w-4 h-4" />
                {saving ? "Saving..." : "Save Settings"}
              </button>
            </div>
          </form>

          {/* Discord Rich Presence (Built-In, Read-Only) */}
          <section className="space-y-3 pt-2 border-t border-border">
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-[13.5px] font-semibold text-foreground tracking-[-0.015em] flex items-center gap-2">
                <Radio className="w-4 h-4" />
                Discord Rich Presence
              </h2>
              <div className="flex items-center gap-1.5">
                <span className="text-[11px] px-2 py-0.5 rounded-md border bg-secondary border-border text-muted-foreground inline-flex items-center gap-1">
                  <Lock className="w-3 h-3" />
                  Built-in · Locked
                </span>
                <span
                  className={`text-[11.5px] px-2 py-0.5 rounded-md border ${
                    discordStatus?.connected
                      ? "bg-emerald-500/15 border-emerald-500/35 text-emerald-500"
                      : discordStatus?.state === "error"
                      ? "bg-destructive/10 border-destructive/40 text-destructive"
                      : "bg-amber-500/15 border-amber-500/35 text-amber-500"
                  }`}
                >
                  {discordStatus?.connected
                    ? "Connected to Discord"
                    : discordStatus?.state === "error"
                    ? "Connection Error"
                    : "Waiting for Discord..."}
                </span>
              </div>
            </div>

            <div className="rounded-lg border border-border bg-card p-4 space-y-3.5">
              <div>
                <div className="text-[13px] font-medium text-foreground">
                  Always-On Built-In Presence
                </div>
                <p className="text-[12px] text-muted-foreground mt-0.5 leading-relaxed">
                  Discord Rich Presence is built into XernityMultiple and locked to the official
                  presence configuration. It automatically displays your live session without
                  sharing Roblox usernames, User IDs, or private server codes.
                </p>
              </div>

              <div className="rounded-md bg-background border border-border p-3 flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <div className="text-[11px] font-medium text-muted-foreground flex items-center gap-1.5">
                    <span
                      className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                        discordStatus?.connected
                          ? "bg-emerald-500"
                          : discordStatus?.state === "error"
                          ? "bg-destructive"
                          : "bg-amber-500"
                      }`}
                    />
                    <span className="truncate">
                      Live Status · {discordStatus?.message || "Waiting for Discord Desktop..."}
                    </span>
                  </div>
                  <div className="mt-1.5 text-[12.5px] font-semibold text-foreground truncate">
                    {discordStatus?.detailsPreview || "Roblox Multi-Instance Manager"}
                  </div>
                  <div className="text-[12px] text-muted-foreground truncate">
                    {discordStatus?.statePreview || "0 clients active · Multi-Roblox ON"}
                  </div>
                </div>
                <button
                  type="button"
                  disabled={reconnectingRpc}
                  onClick={handleReconnectDiscord}
                  className="h-8 px-2.5 rounded-md bg-secondary hover:bg-accent border border-border text-[11.5px] text-secondary-foreground flex items-center gap-1.5 shrink-0 transition-colors disabled:opacity-45"
                >
                  <RefreshCw className={`w-3.5 h-3.5 ${reconnectingRpc ? "animate-spin" : ""}`} />
                  {reconnectingRpc ? "Reconnecting..." : "Reconnect"}
                </button>
              </div>

              <div className="text-[11.5px] text-muted-foreground flex items-center gap-1.5">
                <Lock className="w-3 h-3 shrink-0" />
                <span>Managed automatically by XernityMultiple — cannot be edited or disabled.</span>
              </div>
            </div>
          </section>

          {/* Master Password App Lock */}
          <section className="space-y-3 pt-2 border-t border-border">
            <div className="flex items-center justify-between">
              <h2 className="text-[13.5px] font-semibold text-foreground tracking-[-0.015em] flex items-center gap-2">
                {appLock.enabled ? (
                  <Lock className="w-4 h-4 text-emerald-500" />
                ) : (
                  <Unlock className="w-4 h-4 text-muted-foreground" />
                )}
                App Lock (Master Password)
              </h2>
              <span
                className={`text-[11.5px] px-2 py-0.5 rounded-md border ${
                  appLock.enabled
                    ? "bg-emerald-500/15 border-emerald-500/35 text-emerald-500"
                    : "bg-secondary border-border text-muted-foreground"
                }`}
              >
                {appLock.enabled ? "Enabled" : "Disabled"}
              </span>
            </div>

            <form
              onSubmit={handleEnableOrUpdateLock}
              className="rounded-lg border border-border bg-card p-4 space-y-3"
            >
              <p className="text-[12px] text-muted-foreground">
                Require a Master Password (PBKDF2-HMAC-SHA256) whenever XernityMultiple opens.
              </p>

              <div className="grid grid-cols-2 gap-3">
                {appLock.enabled && (
                  <div>
                    <label className="block text-[11.5px] text-muted-foreground mb-1">
                      Current Password
                    </label>
                    <input
                      type="password"
                      value={curLockPwd}
                      onChange={(e) => setCurLockPwd(e.target.value)}
                      placeholder="Current master password"
                      className="w-full h-9 px-2.5 rounded-md bg-background border border-input text-[12.5px] text-foreground"
                    />
                  </div>
                )}
                <div>
                  <label className="block text-[11.5px] text-muted-foreground mb-1">
                    {appLock.enabled ? "New Password" : "Set Master Password"}
                  </label>
                  <input
                    type="password"
                    value={newLockPwd}
                    onChange={(e) => setNewLockPwd(e.target.value)}
                    placeholder="At least 8 characters"
                    className="w-full h-9 px-2.5 rounded-md bg-background border border-input text-[12.5px] text-foreground"
                  />
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="submit"
                  disabled={updatingLock || newLockPwd.length < 8}
                  className="h-8 px-3.5 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[12px] font-medium disabled:opacity-40"
                >
                  {appLock.enabled ? "Update Password" : "Enable App Lock"}
                </button>
                {appLock.enabled && (
                  <button
                    type="button"
                    disabled={updatingLock || !curLockPwd}
                    onClick={handleDisableLock}
                    className="h-8 px-3.5 rounded-md bg-destructive/10 hover:bg-destructive hover:text-destructive-foreground border border-destructive/35 text-destructive text-[12px] font-medium disabled:opacity-40"
                  >
                    Disable Lock
                  </button>
                )}
              </div>
            </form>
          </section>

          {/* Encrypted Vault Backup & Restore */}
          <section className="space-y-3 pt-2 border-t border-border">
            <h2 className="text-[13.5px] font-semibold text-foreground tracking-[-0.015em]">
              Encrypted Backup & Restore (.xvault)
            </h2>

            <div className="grid grid-cols-2 gap-3">
              <form
                onSubmit={handleExport}
                className="rounded-lg border border-border bg-card p-4 space-y-3"
              >
                <div className="text-[13px] font-medium text-foreground flex items-center gap-1.5">
                  <Download className="w-4 h-4" />
                  Export Encrypted Backup
                </div>
                <p className="text-[11.5px] text-muted-foreground">
                  Exports all accounts & presets protected with AES-256-GCM so you can safely
                  migrate to another PC.
                </p>
                <input
                  type="password"
                  value={exportPwd}
                  onChange={(e) => setExportPwd(e.target.value)}
                  placeholder="Backup encryption password (8+ chars)"
                  className="w-full h-8 px-2.5 rounded-md bg-background border border-input text-[12px] text-foreground"
                />
                <button
                  type="submit"
                  disabled={exporting || exportPwd.length < 8}
                  className="w-full h-8 rounded-md bg-secondary hover:bg-primary hover:text-primary-foreground border border-border text-secondary-foreground text-[12px] font-medium transition-colors disabled:opacity-40"
                >
                  {exporting ? "Encrypting..." : "Download .xvault File"}
                </button>
              </form>

              <form
                onSubmit={handleImport}
                className="rounded-lg border border-border bg-card p-4 space-y-3"
              >
                <div className="text-[13px] font-medium text-foreground flex items-center gap-1.5">
                  <Upload className="w-4 h-4" />
                  Restore from Backup
                </div>
                <p className="text-[11.5px] text-muted-foreground">
                  Select a <code className="font-mono">.xvault</code> file and enter its
                  password to merge accounts & presets locally.
                </p>
                <input
                  ref={vaultFileRef}
                  type="file"
                  accept=".xvault,.json"
                  onChange={handlePickVault}
                  className="hidden"
                />
                <div className="flex gap-1.5">
                  <button
                    type="button"
                    onClick={() => vaultFileRef.current?.click()}
                    className="h-8 px-2.5 rounded-md bg-secondary hover:bg-accent border border-border text-[11.5px] text-secondary-foreground shrink-0"
                  >
                    Choose File
                  </button>
                  <input
                    type="password"
                    value={importPwd}
                    onChange={(e) => setImportPwd(e.target.value)}
                    placeholder={importFileName || "Backup password"}
                    className="w-full h-8 px-2.5 rounded-md bg-background border border-input text-[12px] text-foreground"
                  />
                </div>
                <button
                  type="submit"
                  disabled={importing || !importFileText || !importPwd}
                  className="w-full h-8 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[12px] font-medium transition-opacity disabled:opacity-40"
                >
                  {importing ? "Restoring..." : "Decrypt & Import"}
                </button>
              </form>
            </div>
          </section>

          {/* Local Security Info */}
          <section className="rounded-lg border border-border bg-surface-subtle p-4 flex items-start gap-3">
            <Shield className="w-4 h-4 text-foreground shrink-0 mt-0.5" />
            <div className="text-[12.5px] text-muted-foreground leading-relaxed">
              <div className="font-semibold text-foreground">
                Local Windows DPAPI Encryption
              </div>
              <p className="mt-1">
                All <code className="font-mono text-foreground">.ROBLOSECURITY</code> tokens are
                encrypted via Windows <code className="font-mono">CryptProtectData</code> before
                being written to{" "}
                <code className="font-mono">%APPDATA%\XernityMultiple\store.json</code>. No
                FastFlags or Roblox client memory modifications are performed.
              </p>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
};
