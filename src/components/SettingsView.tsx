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
  Moon,
  LayoutGrid,
  Cpu,
  ArrowUpRight,
} from "lucide-react";
import type {
  AppLockStatus,
  AppSettings,
  DiscordRpcStatus,
  MonitorInfo,
  UpdateCheckResult,
} from "../types";

interface SettingsViewProps {
  settings: AppSettings;
  monitors: MonitorInfo[];
  appLock: AppLockStatus;
  discordStatus: DiscordRpcStatus | null;
  appVersion: string;
  updateInfo: UpdateCheckResult | null;
  checkingUpdates: boolean;
  onCheckForUpdates: () => Promise<void>;
  onOpenUpdateModal: () => void;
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
  appVersion,
  updateInfo,
  checkingUpdates,
  onCheckForUpdates,
  onOpenUpdateModal,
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
  const [presetNotice, setPresetNotice] = useState<string | null>(null);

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
      setPresetNotice(null);
      setSavedNotice(true);
      setTimeout(() => setSavedNotice(false), 2200);
    } finally {
      setSaving(false);
    }
  };

  const applyAfkOvernightPreset = () => {
    setDraft((prev) => ({
      ...prev,
      autoRejoinEnabled: true,
      autoRejoinOnDisconnect: true,
      autoMinimizeEnabled: true,
      autoMinimizeDelaySecs: 60,
      ramCleanupEnabled: true,
      ramCleanupIntervalMins: 10,
      ramLimitMb: 2500,
      autoResizeEnabled: true,
      windowWidth: 640,
      windowHeight: 360,
    }));
    setPresetNotice("AFK Overnight preset loaded — click Save Settings to apply.");
  };

  const applyActiveMultiWindowPreset = () => {
    setDraft((prev) => ({
      ...prev,
      autoArrangeAfterRejoin: true,
      autoMinimizeEnabled: false,
      autoResizeEnabled: false,
      ramCleanupEnabled: true,
      ramCleanupIntervalMins: 10,
      ramLimitMb: 0,
    }));
    setPresetNotice("Active Multi-Window preset loaded — click Save Settings to apply.");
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
            {/* Quick Mode Presets */}
            <section className="space-y-2.5">
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-[13.5px] font-semibold text-foreground tracking-[-0.015em]">
                  Quick Mode Presets
                </h2>
                {presetNotice && (
                  <span className="text-[11.5px] text-amber-500 font-medium">
                    {presetNotice}
                  </span>
                )}
              </div>
              <div className="grid grid-cols-2 gap-3">
                <button
                  type="button"
                  onClick={applyAfkOvernightPreset}
                  className="p-3.5 rounded-lg border border-border bg-card hover:bg-secondary text-left transition-colors group"
                >
                  <div className="flex items-center gap-2 text-[13px] font-medium text-foreground">
                    <Moon className="w-4 h-4 text-muted-foreground group-hover:text-foreground transition-colors" />
                    AFK Overnight
                  </div>
                  <p className="mt-1 text-[11.5px] text-muted-foreground leading-snug">
                    Auto-Rejoin + Auto-Minimize (60s), 640×360 resize, periodic RAM cleanup (10m),
                    and 2500 MB auto-restart guard.
                  </p>
                </button>
                <button
                  type="button"
                  onClick={applyActiveMultiWindowPreset}
                  className="p-3.5 rounded-lg border border-border bg-card hover:bg-secondary text-left transition-colors group"
                >
                  <div className="flex items-center gap-2 text-[13px] font-medium text-foreground">
                    <LayoutGrid className="w-4 h-4 text-muted-foreground group-hover:text-foreground transition-colors" />
                    Active Multi-Window
                  </div>
                  <p className="mt-1 text-[11.5px] text-muted-foreground leading-snug">
                    Auto-Arrange after rejoin, keeps windows visible without forced resize, with
                    periodic RAM cleanup enabled.
                  </p>
                </button>
              </div>
            </section>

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

            {/* AFK Performance & Queue */}
            <section className="space-y-3">
              <h2 className="text-[13.5px] font-semibold text-foreground tracking-[-0.015em] flex items-center gap-2">
                <Cpu className="w-4 h-4" />
                AFK Performance & Queue
              </h2>

              <div className="rounded-lg border border-border bg-card divide-y divide-border">
                <div className="p-4 flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      Default Max Concurrent Accounts
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Maximum number of Roblox clients kept running simultaneously by the Queue Runner (1–30).
                    </div>
                  </div>
                  <input
                    type="number"
                    min={1}
                    max={30}
                    value={draft.maxConcurrentAccounts}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        maxConcurrentAccounts: Math.max(
                          1,
                          Math.min(30, Number(e.target.value) || 1)
                        ),
                      })
                    }
                    className="w-24 h-9 px-2.5 rounded-md bg-background border border-input font-mono tabular-nums text-[12.5px] text-foreground"
                  />
                </div>

                <div className="p-4 flex items-center justify-between gap-4">
                  <label className="flex items-start gap-3 cursor-pointer flex-1">
                    <input
                      type="checkbox"
                      checked={draft.autoMinimizeEnabled}
                      onChange={(e) =>
                        setDraft({ ...draft, autoMinimizeEnabled: e.target.checked })
                      }
                      className="w-4 h-4 accent-foreground shrink-0 mt-0.5"
                    />
                    <div>
                      <div className="text-[13px] font-medium text-foreground">
                        Auto-Minimize Roblox windows after delay
                      </div>
                      <div className="text-[12px] text-muted-foreground mt-0.5">
                        Automatically minimizes newly launched Roblox clients after they finish loading to cut GPU load.
                      </div>
                    </div>
                  </label>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <input
                      type="number"
                      min={5}
                      max={3600}
                      step={5}
                      disabled={!draft.autoMinimizeEnabled}
                      value={draft.autoMinimizeDelaySecs}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          autoMinimizeDelaySecs: Math.max(5, Number(e.target.value) || 60),
                        })
                      }
                      className="w-20 h-9 px-2.5 rounded-md bg-background border border-input font-mono tabular-nums text-[12.5px] text-foreground disabled:opacity-45"
                    />
                    <span className="text-[11.5px] text-muted-foreground">sec</span>
                  </div>
                </div>

                <div className="p-4 flex items-center justify-between gap-4">
                  <label className="flex items-start gap-3 cursor-pointer flex-1">
                    <input
                      type="checkbox"
                      checked={draft.ramCleanupEnabled}
                      onChange={(e) =>
                        setDraft({ ...draft, ramCleanupEnabled: e.target.checked })
                      }
                      className="w-4 h-4 accent-foreground shrink-0 mt-0.5"
                    />
                    <div>
                      <div className="text-[13px] font-medium text-foreground">
                        Safe Periodic RAM Cleanup (EmptyWorkingSet)
                      </div>
                      <div className="text-[12px] text-muted-foreground mt-0.5">
                        Periodically trims unused Windows working-set pages from running Roblox clients without touching game memory.
                      </div>
                    </div>
                  </label>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <input
                      type="number"
                      min={1}
                      max={120}
                      disabled={!draft.ramCleanupEnabled}
                      value={draft.ramCleanupIntervalMins}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          ramCleanupIntervalMins: Math.max(1, Number(e.target.value) || 10),
                        })
                      }
                      className="w-20 h-9 px-2.5 rounded-md bg-background border border-input font-mono tabular-nums text-[12.5px] text-foreground disabled:opacity-45"
                    />
                    <span className="text-[11.5px] text-muted-foreground">min</span>
                  </div>
                </div>

                <div className="p-4 flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[13px] font-medium text-foreground">
                      RAM Limit Auto-Restart (MB, 0 = Off)
                    </div>
                    <div className="text-[12px] text-muted-foreground mt-0.5">
                      Automatically restarts a guarded Roblox client if its memory exceeds this threshold (prevents overnight memory leaks).
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <input
                      type="number"
                      min={0}
                      max={32000}
                      step={250}
                      value={draft.ramLimitMb}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          ramLimitMb: Math.max(0, Number(e.target.value) || 0),
                        })
                      }
                      className="w-24 h-9 px-2.5 rounded-md bg-background border border-input font-mono tabular-nums text-[12.5px] text-foreground"
                    />
                    <span className="text-[11.5px] text-muted-foreground">MB</span>
                  </div>
                </div>

                <div className="p-4 flex items-center justify-between gap-4">
                  <label className="flex items-start gap-3 cursor-pointer flex-1">
                    <input
                      type="checkbox"
                      checked={draft.autoResizeEnabled}
                      onChange={(e) =>
                        setDraft({ ...draft, autoResizeEnabled: e.target.checked })
                      }
                      className="w-4 h-4 accent-foreground shrink-0 mt-0.5"
                    />
                    <div>
                      <div className="text-[13px] font-medium text-foreground">
                        Auto-Resize new Roblox windows
                      </div>
                      <div className="text-[12px] text-muted-foreground mt-0.5">
                        Automatically resizes newly opened Roblox windows to compact dimensions for multi-instance farming.
                      </div>
                    </div>
                  </label>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <input
                      type="number"
                      min={320}
                      max={3840}
                      disabled={!draft.autoResizeEnabled}
                      value={draft.windowWidth}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          windowWidth: Math.max(320, Number(e.target.value) || 800),
                        })
                      }
                      className="w-20 h-9 px-2 rounded-md bg-background border border-input font-mono tabular-nums text-[12px] text-foreground disabled:opacity-45"
                      title="Window width (px)"
                    />
                    <span className="text-[11.5px] text-muted-foreground">×</span>
                    <input
                      type="number"
                      min={240}
                      max={2160}
                      disabled={!draft.autoResizeEnabled}
                      value={draft.windowHeight}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          windowHeight: Math.max(240, Number(e.target.value) || 450),
                        })
                      }
                      className="w-20 h-9 px-2 rounded-md bg-background border border-input font-mono tabular-nums text-[12px] text-foreground disabled:opacity-45"
                      title="Window height (px)"
                    />
                  </div>
                </div>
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

          {/* App Updates */}
          <section className="space-y-3 pt-2 border-t border-border">
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-[13.5px] font-semibold text-foreground tracking-[-0.015em] flex items-center gap-2">
                <ArrowUpRight className="w-4 h-4" />
                App Updates
              </h2>
              <span
                className={`text-[11.5px] px-2 py-0.5 rounded-md border font-mono ${
                  updateInfo?.hasUpdate
                    ? "bg-emerald-500/15 border-emerald-500/35 text-emerald-500"
                    : "bg-secondary border-border text-muted-foreground"
                }`}
              >
                {updateInfo?.hasUpdate
                  ? `Update ${
                      updateInfo.latestVersion.startsWith("v")
                        ? updateInfo.latestVersion
                        : `v${updateInfo.latestVersion}`
                    } available`
                  : updateInfo
                  ? "Up to date"
                  : "Not checked yet"}
              </span>
            </div>

            <div className="rounded-lg border border-border bg-card p-4 flex items-center justify-between gap-4">
              <div className="min-w-0 space-y-1">
                <div className="flex items-center gap-2.5 text-[12.5px]">
                  <span className="text-muted-foreground">
                    Current:{" "}
                    <span className="font-mono font-medium text-foreground">
                      {appVersion.startsWith("v") ? appVersion : `v${appVersion}`}
                    </span>
                  </span>
                  <span className="text-border">·</span>
                  <span className="text-muted-foreground">
                    Latest:{" "}
                    <span className="font-mono font-medium text-foreground">
                      {updateInfo
                        ? updateInfo.latestVersion.startsWith("v")
                          ? updateInfo.latestVersion
                          : `v${updateInfo.latestVersion}`
                        : "—"}
                    </span>
                  </span>
                </div>
                <p className="text-[11.5px] text-muted-foreground">
                  {updateInfo?.hasUpdate
                    ? updateInfo.message
                    : "Checks automatically on startup and every 15 minutes while online."}
                </p>
              </div>

              <div className="flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  disabled={checkingUpdates}
                  onClick={onCheckForUpdates}
                  className="h-8 px-3 rounded-md bg-secondary hover:bg-accent border border-border text-[12px] font-medium text-secondary-foreground inline-flex items-center gap-1.5 transition-colors disabled:opacity-45"
                >
                  <RefreshCw
                    className={`w-3.5 h-3.5 ${checkingUpdates ? "animate-spin" : ""}`}
                  />
                  {checkingUpdates ? "Checking..." : "Check for Updates"}
                </button>
                {updateInfo?.hasUpdate && (
                  <button
                    type="button"
                    onClick={onOpenUpdateModal}
                    className="h-8 px-3 rounded-md bg-emerald-600 hover:bg-emerald-500 text-white text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors"
                  >
                    <Download className="w-3.5 h-3.5" />
                    Install Update{" "}
                    {updateInfo.latestVersion.startsWith("v")
                      ? updateInfo.latestVersion
                      : `v${updateInfo.latestVersion}`}
                  </button>
                )}
              </div>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
};
