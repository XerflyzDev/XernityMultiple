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
  ExternalLink,
  RefreshCw,
} from "lucide-react";
import type {
  AppLockStatus,
  AppSettings,
  DiscordRpcConfig,
  DiscordRpcStatus,
  MonitorInfo,
} from "../types";

interface SettingsViewProps {
  settings: AppSettings;
  monitors: MonitorInfo[];
  appLock: AppLockStatus;
  discordConfig: DiscordRpcConfig;
  discordStatus: DiscordRpcStatus | null;
  onSave: (s: AppSettings) => Promise<void>;
  onSaveDiscordRpc: (cfg: DiscordRpcConfig) => Promise<void>;
  onReconnectDiscordRpc: () => Promise<void>;
  onOpenExternal: (url: string) => void;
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
  discordConfig,
  discordStatus,
  onSave,
  onSaveDiscordRpc,
  onReconnectDiscordRpc,
  onOpenExternal,
  onConfigureAppLock,
  onExportBackup,
  onImportBackup,
}) => {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [rpcDraft, setRpcDraft] = useState<DiscordRpcConfig>(discordConfig);
  const [savingRpc, setSavingRpc] = useState(false);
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

  useEffect(() => {
    setRpcDraft(discordConfig);
  }, [discordConfig]);

  const handleSaveDiscord = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingRpc(true);
    try {
      await onSaveDiscordRpc(rpcDraft);
    } finally {
      setSavingRpc(false);
    }
  };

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

  const handleExport = async (e: React.FormEvent) => {
    e.preventDefault();
    if (exportPwd.length < 4) return;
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
      <header className="h-14 px-5 border-b border-[#1E2433] bg-[#0D1017] flex items-center justify-between shrink-0">
        <h1 className="text-[15px] font-semibold tracking-[-0.02em] text-[#F8FAFC]">
          Settings
        </h1>
        {savedNotice && (
          <span className="inline-flex items-center gap-1.5 text-[12px] text-emerald-400">
            <CheckCircle2 className="w-3.5 h-3.5" /> Settings saved
          </span>
        )}
      </header>

      <div className="flex-1 overflow-y-auto p-6">
        <div className="max-w-2xl space-y-8 pb-8">
          {/* Core Engine & Automation Form */}
          <form onSubmit={handleSave} className="space-y-6">
            <section className="space-y-3">
              <h2 className="text-[13.5px] font-semibold text-[#F1F5F9]">
                Multi-Instance & Watchdog
              </h2>

              <div className="rounded-lg border border-[#1E2433] bg-[#0F131C] divide-y divide-[#1A2030]">
                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-[#E6EAF2]">
                      Enable Multi-Roblox on startup
                    </div>
                    <div className="text-[12px] text-[#8490A7] mt-0.5">
                      Holds <code className="font-mono text-cyan-300/90">ROBLOX_singletonEvent</code>{" "}
                      and <code className="font-mono text-cyan-300/90">ROBLOX_singletonMutex</code>{" "}
                      so multiple Roblox Player windows can run simultaneously.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.multiRobloxEnabled}
                    onChange={(e) =>
                      setDraft({ ...draft, multiRobloxEnabled: e.target.checked })
                    }
                    className="w-4 h-4 accent-cyan-400 shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-[#E6EAF2]">
                      Auto-close singleton handles before each launch
                    </div>
                    <div className="text-[12px] text-[#8490A7] mt-0.5">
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
                    className="w-4 h-4 accent-cyan-400 shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-[#E6EAF2]">
                      Auto-tag Roblox window titles (@username — Roblox)
                    </div>
                    <div className="text-[12px] text-[#8490A7] mt-0.5">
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
                    className="w-4 h-4 accent-cyan-400 shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-[#E6EAF2]">
                      Enable Auto-Rejoin Watchdog by default
                    </div>
                    <div className="text-[12px] text-[#8490A7] mt-0.5">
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
                    className="w-4 h-4 accent-cyan-400 shrink-0"
                  />
                </label>
              </div>
            </section>

            {/* Launch, Desktop & Tray */}
            <section className="space-y-3">
              <h2 className="text-[13.5px] font-semibold text-[#F1F5F9]">
                Launch, Tray & Hotkeys
              </h2>

              <div className="rounded-lg border border-[#1E2433] bg-[#0F131C] divide-y divide-[#1A2030]">
                <div className="p-4 flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[13px] font-medium text-[#E6EAF2]">
                      Default Batch Launch Delay (ms)
                    </div>
                    <div className="text-[12px] text-[#8490A7] mt-0.5">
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
                    className="w-28 h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] font-mono tabular-nums text-[12.5px] text-[#F1F5F9]"
                  />
                </div>

                {monitors.length > 0 && (
                  <div className="p-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-[13px] font-medium text-[#E6EAF2]">
                        Default Tiling Monitor
                      </div>
                      <div className="text-[12px] text-[#8490A7] mt-0.5">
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
                      className="h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] text-[12.5px] text-[#F1F5F9]"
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
                    <div className="text-[13px] font-medium text-[#E6EAF2]">
                      Minimize to System Tray on Close
                    </div>
                    <div className="text-[12px] text-[#8490A7] mt-0.5">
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
                    className="w-4 h-4 accent-cyan-400 shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-[#E6EAF2] flex items-center gap-1.5">
                      <Keyboard className="w-3.5 h-3.5 text-cyan-400" />
                      Global Windows Hotkeys
                    </div>
                    <div className="text-[12px] text-[#8490A7] mt-1 flex flex-wrap gap-2">
                      <span>
                        <code className="px-1.5 py-0.5 rounded bg-[#182030] font-mono text-[11px] text-cyan-300">
                          Ctrl+Shift+G
                        </code>{" "}
                        Auto Grid
                      </span>
                      <span>
                        <code className="px-1.5 py-0.5 rounded bg-[#182030] font-mono text-[11px] text-cyan-300">
                          Ctrl+Shift+M
                        </code>{" "}
                        Minimize All
                      </span>
                      <span>
                        <code className="px-1.5 py-0.5 rounded bg-[#182030] font-mono text-[11px] text-cyan-300">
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
                    className="w-4 h-4 accent-cyan-400 shrink-0"
                  />
                </label>

                <label className="p-4 flex items-center justify-between gap-4 cursor-pointer">
                  <div>
                    <div className="text-[13px] font-medium text-[#E6EAF2]">
                      Randomize Browser Tracker ID
                    </div>
                    <div className="text-[12px] text-[#8490A7] mt-0.5">
                      Generates a fresh unique tracker ID per launched client session.
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={draft.randomizeBrowserTracker}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        randomizeBrowserTracker: e.target.checked,
                      })
                    }
                    className="w-4 h-4 accent-cyan-400 shrink-0"
                  />
                </label>
              </div>
            </section>

            <div>
              <button
                type="submit"
                disabled={saving}
                className="h-9 px-4 rounded-md bg-cyan-500 hover:bg-cyan-400 text-[#071018] text-[13px] font-semibold inline-flex items-center gap-2 disabled:opacity-50"
              >
                <Save className="w-4 h-4" />
                {saving ? "Saving..." : "Save Settings"}
              </button>
            </div>
          </form>

          {/* Discord Rich Presence */}
          <section className="space-y-3 pt-2 border-t border-[#1E2433]">
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-[13.5px] font-semibold text-[#F1F5F9] flex items-center gap-2">
                <Radio className="w-4 h-4 text-[#818CF8]" />
                Discord Rich Presence (RPC)
              </h2>
              <span
                className={`text-[11.5px] px-2 py-0.5 rounded border ${
                  discordStatus?.connected
                    ? "bg-indigo-500/15 border-indigo-400/40 text-indigo-200"
                    : discordStatus?.state === "error"
                    ? "bg-rose-500/15 border-rose-500/40 text-rose-300"
                    : discordStatus?.enabled
                    ? "bg-amber-500/15 border-amber-500/35 text-amber-200"
                    : "bg-[#141925] border-[#252D3F] text-[#8894AC]"
                }`}
              >
                {discordStatus?.connected
                  ? "Connected to Discord"
                  : discordStatus?.state === "missing_client_id"
                  ? "Client ID Required"
                  : discordStatus?.state === "error"
                  ? "Connection Error"
                  : discordStatus?.enabled
                  ? "Waiting for Discord..."
                  : "Disabled"}
              </span>
            </div>

            <form
              onSubmit={handleSaveDiscord}
              className="rounded-lg border border-[#1E2433] bg-[#0F131C] p-4 space-y-4"
            >
              <label className="flex items-center justify-between gap-4 cursor-pointer">
                <div>
                  <div className="text-[13px] font-medium text-[#E6EAF2]">
                    Enable Discord Rich Presence
                  </div>
                  <div className="text-[12px] text-[#8490A7] mt-0.5">
                    Displays your live XernityMultiple session on your Discord profile (never
                    shares Roblox usernames, User IDs, or private server codes).
                  </div>
                </div>
                <input
                  type="checkbox"
                  checked={rpcDraft.enabled}
                  onChange={(e) => setRpcDraft({ ...rpcDraft, enabled: e.target.checked })}
                  className="w-4 h-4 accent-indigo-400 shrink-0"
                />
              </label>

              <div>
                <div className="flex items-center justify-between mb-1">
                  <label className="text-[12px] font-medium text-[#A6B2C7]">
                    Discord Application Client ID
                  </label>
                  <button
                    type="button"
                    onClick={() =>
                      onOpenExternal("https://discord.com/developers/applications")
                    }
                    className="text-[11.5px] text-indigo-300 hover:text-indigo-200 inline-flex items-center gap-1"
                  >
                    Open Discord Developer Portal
                    <ExternalLink className="w-3 h-3" />
                  </button>
                </div>
                <input
                  type="text"
                  value={rpcDraft.clientId}
                  onChange={(e) => setRpcDraft({ ...rpcDraft, clientId: e.target.value })}
                  placeholder="e.g. 1234567890123456789"
                  className="w-full h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] font-mono text-[12.5px] text-[#F1F5F9] placeholder:text-[#525E75]"
                />
                <p className="mt-1 text-[11.5px] text-[#7D89A0]">
                  Create an app named <strong>XernityMultiple</strong> in Discord Developer Portal
                  and paste its numeric <strong>Application ID</strong> here.
                </p>
              </div>

              <div className="grid grid-cols-2 gap-2.5 text-[12.5px] text-[#CBD5E1]">
                <label className="flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={rpcDraft.showInstanceCount}
                    onChange={(e) =>
                      setRpcDraft({ ...rpcDraft, showInstanceCount: e.target.checked })
                    }
                    className="w-3.5 h-3.5 accent-indigo-400"
                  />
                  Show active Roblox client count
                </label>
                <label className="flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={rpcDraft.showGameName}
                    onChange={(e) =>
                      setRpcDraft({ ...rpcDraft, showGameName: e.target.checked })
                    }
                    className="w-3.5 h-3.5 accent-indigo-400"
                  />
                  Show current game name & icon
                </label>
                <label className="flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={rpcDraft.showElapsedTime}
                    onChange={(e) =>
                      setRpcDraft({ ...rpcDraft, showElapsedTime: e.target.checked })
                    }
                    className="w-3.5 h-3.5 accent-indigo-400"
                  />
                  Show elapsed session timer
                </label>
                <label className="flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={rpcDraft.showGithubButton}
                    onChange={(e) =>
                      setRpcDraft({ ...rpcDraft, showGithubButton: e.target.checked })
                    }
                    className="w-3.5 h-3.5 accent-indigo-400"
                  />
                  Show GitHub button on profile
                </label>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11.5px] text-[#A6B2C7] mb-1">
                    Custom Details (Optional)
                  </label>
                  <input
                    type="text"
                    value={rpcDraft.customDetails}
                    onChange={(e) =>
                      setRpcDraft({ ...rpcDraft, customDetails: e.target.value })
                    }
                    placeholder="Auto (e.g. Playing Blox Fruits)"
                    className="w-full h-8 px-2.5 rounded bg-[#0B0E15] border border-[#252D3F] text-[12px] text-[#F1F5F9] placeholder:text-[#525E75]"
                  />
                </div>
                <div>
                  <label className="block text-[11.5px] text-[#A6B2C7] mb-1">
                    Custom State (Optional)
                  </label>
                  <input
                    type="text"
                    value={rpcDraft.customState}
                    onChange={(e) =>
                      setRpcDraft({ ...rpcDraft, customState: e.target.value })
                    }
                    placeholder="Auto (e.g. 3 clients · Multi-Roblox ON)"
                    className="w-full h-8 px-2.5 rounded bg-[#0B0E15] border border-[#252D3F] text-[12px] text-[#F1F5F9] placeholder:text-[#525E75]"
                  />
                </div>
              </div>

              {/* Live Presence Preview */}
              {discordStatus && (
                <div className="rounded-md bg-[#0B0E15] border border-[#232B3E] p-3 flex items-center justify-between gap-3">
                  <div className="min-w-0">
                    <div className="text-[11px] font-medium text-[#7D89A0]">
                      Live Discord Status · {discordStatus.message}
                    </div>
                    <div className="mt-1 text-[12.5px] font-semibold text-[#F1F5F9] truncate">
                      {discordStatus.detailsPreview || "Roblox Multi-Instance Manager"}
                    </div>
                    <div className="text-[12px] text-[#9AA6BD] truncate">
                      {discordStatus.statePreview || "Multi-Roblox ON"}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={onReconnectDiscordRpc}
                    className="h-8 px-2.5 rounded bg-[#161D2C] hover:bg-[#1F293F] border border-[#2A354D] text-[11.5px] text-[#D4DCEB] flex items-center gap-1.5 shrink-0"
                  >
                    <RefreshCw className="w-3.5 h-3.5 text-indigo-300" />
                    Reconnect
                  </button>
                </div>
              )}

              <div>
                <button
                  type="submit"
                  disabled={savingRpc}
                  className="h-8 px-3.5 rounded-md bg-indigo-500 hover:bg-indigo-400 text-[#070B14] text-[12.5px] font-semibold inline-flex items-center gap-1.5 disabled:opacity-50"
                >
                  <Save className="w-3.5 h-3.5" />
                  {savingRpc ? "Applying..." : "Save Discord RPC"}
                </button>
              </div>
            </form>
          </section>

          {/* Master Password App Lock */}
          <section className="space-y-3 pt-2 border-t border-[#1E2433]">
            <div className="flex items-center justify-between">
              <h2 className="text-[13.5px] font-semibold text-[#F1F5F9] flex items-center gap-2">
                {appLock.enabled ? (
                  <Lock className="w-4 h-4 text-emerald-400" />
                ) : (
                  <Unlock className="w-4 h-4 text-[#8490A7]" />
                )}
                App Lock (Master Password)
              </h2>
              <span
                className={`text-[11.5px] px-2 py-0.5 rounded border ${
                  appLock.enabled
                    ? "bg-emerald-500/15 border-emerald-500/35 text-emerald-300"
                    : "bg-[#141925] border-[#252D3F] text-[#8894AC]"
                }`}
              >
                {appLock.enabled ? "Enabled" : "Disabled"}
              </span>
            </div>

            <form
              onSubmit={handleEnableOrUpdateLock}
              className="rounded-lg border border-[#1E2433] bg-[#0F131C] p-4 space-y-3"
            >
              <p className="text-[12px] text-[#8894AC]">
                Require a Master Password (PBKDF2-HMAC-SHA256) whenever XernityMultiple opens.
              </p>

              <div className="grid grid-cols-2 gap-3">
                {appLock.enabled && (
                  <div>
                    <label className="block text-[11.5px] text-[#A6B2C7] mb-1">
                      Current Password
                    </label>
                    <input
                      type="password"
                      value={curLockPwd}
                      onChange={(e) => setCurLockPwd(e.target.value)}
                      placeholder="Current master password"
                      className="w-full h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] text-[12.5px] text-[#F1F5F9]"
                    />
                  </div>
                )}
                <div>
                  <label className="block text-[11.5px] text-[#A6B2C7] mb-1">
                    {appLock.enabled ? "New Password" : "Set Master Password"}
                  </label>
                  <input
                    type="password"
                    value={newLockPwd}
                    onChange={(e) => setNewLockPwd(e.target.value)}
                    placeholder="At least 4 characters"
                    className="w-full h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] text-[12.5px] text-[#F1F5F9]"
                  />
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="submit"
                  disabled={updatingLock || newLockPwd.length < 4}
                  className="h-8 px-3.5 rounded-md bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-500/40 text-cyan-200 text-[12px] font-medium disabled:opacity-45"
                >
                  {appLock.enabled ? "Update Password" : "Enable App Lock"}
                </button>
                {appLock.enabled && (
                  <button
                    type="button"
                    disabled={updatingLock || !curLockPwd}
                    onClick={handleDisableLock}
                    className="h-8 px-3.5 rounded-md bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/35 text-rose-300 text-[12px] font-medium disabled:opacity-45"
                  >
                    Disable Lock
                  </button>
                )}
              </div>
            </form>
          </section>

          {/* Encrypted Vault Backup & Restore */}
          <section className="space-y-3 pt-2 border-t border-[#1E2433]">
            <h2 className="text-[13.5px] font-semibold text-[#F1F5F9]">
              Encrypted Backup & Restore (.xvault)
            </h2>

            <div className="grid grid-cols-2 gap-3">
              <form
                onSubmit={handleExport}
                className="rounded-lg border border-[#1E2433] bg-[#0F131C] p-4 space-y-3"
              >
                <div className="text-[13px] font-medium text-[#E6EAF2] flex items-center gap-1.5">
                  <Download className="w-4 h-4 text-cyan-400" />
                  Export Encrypted Backup
                </div>
                <p className="text-[11.5px] text-[#8490A7]">
                  Exports all accounts & presets protected with AES-256-GCM so you can safely
                  migrate to another PC.
                </p>
                <input
                  type="password"
                  value={exportPwd}
                  onChange={(e) => setExportPwd(e.target.value)}
                  placeholder="Backup encryption password (4+ chars)"
                  className="w-full h-8 px-2.5 rounded bg-[#0B0E15] border border-[#252D3F] text-[12px] text-[#F1F5F9]"
                />
                <button
                  type="submit"
                  disabled={exporting || exportPwd.length < 4}
                  className="w-full h-8 rounded bg-[#182234] hover:bg-cyan-500 hover:text-[#071018] border border-cyan-500/35 text-cyan-200 text-[12px] font-medium transition-colors disabled:opacity-45"
                >
                  {exporting ? "Encrypting..." : "Download .xvault File"}
                </button>
              </form>

              <form
                onSubmit={handleImport}
                className="rounded-lg border border-[#1E2433] bg-[#0F131C] p-4 space-y-3"
              >
                <div className="text-[13px] font-medium text-[#E6EAF2] flex items-center gap-1.5">
                  <Upload className="w-4 h-4 text-cyan-400" />
                  Restore from Backup
                </div>
                <p className="text-[11.5px] text-[#8490A7]">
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
                    className="h-8 px-2.5 rounded bg-[#161D2C] hover:bg-[#1E283D] border border-[#2A354D] text-[11.5px] text-[#D4DCEB] shrink-0"
                  >
                    Choose File
                  </button>
                  <input
                    type="password"
                    value={importPwd}
                    onChange={(e) => setImportPwd(e.target.value)}
                    placeholder={importFileName || "Backup password"}
                    className="w-full h-8 px-2.5 rounded bg-[#0B0E15] border border-[#252D3F] text-[12px] text-[#F1F5F9]"
                  />
                </div>
                <button
                  type="submit"
                  disabled={importing || !importFileText || !importPwd}
                  className="w-full h-8 rounded bg-[#182234] hover:bg-emerald-500 hover:text-[#071018] border border-emerald-500/35 text-emerald-200 text-[12px] font-medium transition-colors disabled:opacity-45"
                >
                  {importing ? "Restoring..." : "Decrypt & Import"}
                </button>
              </form>
            </div>
          </section>

          {/* Local Security Info */}
          <section className="rounded-lg border border-cyan-500/25 bg-[#0D1821] p-4 flex items-start gap-3">
            <Shield className="w-4 h-4 text-cyan-400 shrink-0 mt-0.5" />
            <div className="text-[12.5px] text-[#B8CDE0] leading-relaxed">
              <div className="font-semibold text-[#F1F5F9]">
                Local Windows DPAPI Encryption
              </div>
              <p className="mt-1">
                All <code className="font-mono text-cyan-300">.ROBLOSECURITY</code> tokens are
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
