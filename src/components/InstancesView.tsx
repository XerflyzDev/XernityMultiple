import React, { useEffect, useState } from "react";
import {
  LayoutGrid,
  Columns2,
  Layers,
  Minimize2,
  XOctagon,
  RefreshCw,
  Eye,
  X,
  Pencil,
  Check,
  AppWindow,
  Monitor,
  RotateCcw,
  WifiOff,
  Sparkles,
  Maximize2,
  Timer,
  Loader2,
} from "lucide-react";
import type {
  AutoCloseStatus,
  MonitorInfo,
  RobloxInstanceInfo,
  WatchdogSummary,
} from "../types";

interface InstancesViewProps {
  instances: RobloxInstanceInfo[];
  watchdogSummary: WatchdogSummary | null;
  autoCloseStatus: AutoCloseStatus | null;
  monitors: MonitorInfo[];
  selectedMonitor: number;
  onSelectMonitor: (idx: number) => void;
  onRefresh: () => void;
  onArrange: (mode: string, customCols?: number, monitorIndex?: number) => void;
  onToggleAutoRejoin: (pid: number, enabled: boolean) => void;
  onFocus: (hwnd: number) => void;
  onMinimize: (hwnd: number) => void;
  onRename: (hwnd: number, title: string) => Promise<void>;
  onCloseOne: (pid: number) => void;
  onMinimizeAll: () => void;
  onCloseAll: () => void;
  onTrimMemory: () => Promise<void>;
  trimmingMemory: boolean;
  onResizeWindows: (width: number, height: number) => Promise<void>;
  resizingWindows: boolean;
  onSetAutoCloseTimer: (minutes: number) => Promise<void>;
}

const RESIZE_PRESETS: { label: string; width: number; height: number }[] = [
  { label: "800×450", width: 800, height: 450 },
  { label: "640×360", width: 640, height: 360 },
  { label: "1024×576", width: 1024, height: 576 },
];

function formatCountdown(sec: number): string {
  const clamped = Math.max(0, Math.floor(sec));
  const h = Math.floor(clamped / 3600);
  const m = Math.floor((clamped % 3600) / 60);
  const s = clamped % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

function formatUptime(sec: number): string {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export const InstancesView: React.FC<InstancesViewProps> = ({
  instances,
  watchdogSummary,
  autoCloseStatus,
  monitors,
  selectedMonitor,
  onSelectMonitor,
  onRefresh,
  onArrange,
  onToggleAutoRejoin,
  onFocus,
  onMinimize,
  onRename,
  onCloseOne,
  onMinimizeAll,
  onCloseAll,
  onTrimMemory,
  trimmingMemory,
  onResizeWindows,
  resizingWindows,
  onSetAutoCloseTimer,
}) => {
  const [renamingHwnd, setRenamingHwnd] = useState<number | null>(null);
  const [titleDraft, setTitleDraft] = useState("");
  const [customCols, setCustomCols] = useState(2);
  const [confirmCloseAll, setConfirmCloseAll] = useState(false);
  const [resizePresetIdx, setResizePresetIdx] = useState(0);
  const [autoCloseChoice, setAutoCloseChoice] = useState<string>("0");

  useEffect(() => {
    if (!autoCloseStatus?.active) {
      setAutoCloseChoice("0");
    }
  }, [autoCloseStatus?.active]);

  useEffect(() => {
    if (instances.length === 0 && confirmCloseAll) {
      setConfirmCloseAll(false);
    }
  }, [instances.length, confirmCloseAll]);

  const totalRamMb = instances.reduce((acc, i) => acc + i.memoryMb, 0);

  const commitRename = async (hwnd: number) => {
    if (titleDraft.trim()) {
      await onRename(hwnd, titleDraft.trim());
    }
    setRenamingHwnd(null);
  };

  return (
    <div className="flex flex-col h-full min-h-0">
      {/* Header */}
      <header className="h-14 px-5 border-b border-border bg-background flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3">
          <h1 className="text-[15px] font-semibold tracking-[-0.025em] text-foreground">
            Active Instances
          </h1>
          <span className="px-2 py-0.5 rounded-md bg-secondary border border-border font-mono tabular-nums text-[11.5px] text-secondary-foreground">
            {instances.length} running ·{" "}
            {totalRamMb >= 1024
              ? `${(totalRamMb / 1024).toFixed(2)} GB`
              : `${totalRamMb.toFixed(0)} MB`}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={instances.length === 0 || trimmingMemory}
            onClick={onTrimMemory}
            className="h-8 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-[12px] font-medium text-foreground flex items-center gap-1.5 transition-colors disabled:opacity-40"
            title="Safely trim working set memory across active Roblox clients (EmptyWorkingSet)"
          >
            {trimmingMemory ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Sparkles className="w-3.5 h-3.5" />
            )}
            {trimmingMemory ? "Cleaning..." : "Clean RAM"}
          </button>
          <button
            type="button"
            onClick={onRefresh}
            className="h-8 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-[12px] text-foreground flex items-center gap-1.5 transition-colors"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Refresh
          </button>
          <button
            type="button"
            disabled={instances.length === 0}
            onClick={onMinimizeAll}
            className="h-8 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-[12px] text-foreground flex items-center gap-1.5 transition-colors disabled:opacity-40"
          >
            <Minimize2 className="w-3.5 h-3.5" />
            Minimize All
          </button>
          {confirmCloseAll ? (
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => {
                  setConfirmCloseAll(false);
                  onCloseAll();
                }}
                className="h-8 px-3 rounded-md bg-destructive hover:opacity-90 text-destructive-foreground text-[12px] font-medium flex items-center gap-1.5 transition-opacity"
              >
                <XOctagon className="w-3.5 h-3.5" />
                Confirm Terminate ({instances.length})
              </button>
              <button
                type="button"
                onClick={() => setConfirmCloseAll(false)}
                className="h-8 px-2.5 rounded-md bg-secondary hover:bg-accent border border-border text-[12px] text-secondary-foreground transition-colors"
              >
                Cancel
              </button>
            </div>
          ) : (
            <button
              type="button"
              disabled={instances.length === 0}
              onClick={() => setConfirmCloseAll(true)}
              className="h-8 px-3 rounded-md bg-destructive/10 hover:bg-destructive hover:text-destructive-foreground border border-destructive/35 text-[12px] font-medium text-destructive flex items-center gap-1.5 transition-colors disabled:opacity-40"
            >
              <XOctagon className="w-3.5 h-3.5" />
              Terminate All
            </button>
          )}
        </div>
      </header>

      {/* Window Tiling + Multi-Monitor + Resize + Auto-Close Strip */}
      <div className="px-5 py-3 border-b border-border bg-surface-subtle space-y-2.5 shrink-0">
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-2 flex-wrap">
            {monitors.length > 0 && (
              <div className="flex items-center gap-1.5 mr-1">
                <Monitor className="w-3.5 h-3.5 text-muted-foreground" />
                <select
                  value={selectedMonitor}
                  onChange={(e) => onSelectMonitor(Number(e.target.value))}
                  className="h-7 px-2 rounded-md bg-card border border-input text-[11.5px] text-foreground"
                  title="Target monitor for window tiling"
                >
                  {monitors.map((m) => (
                    <option key={m.index} value={m.index}>
                      {m.name}
                    </option>
                  ))}
                </select>
              </div>
            )}

            <button
              type="button"
              disabled={instances.length === 0}
              onClick={() => onArrange("auto", undefined, selectedMonitor)}
              className="h-7 px-2.5 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[12px] font-medium flex items-center gap-1.5 disabled:opacity-35"
              title="Shortcut: Ctrl+Shift+G"
            >
              <LayoutGrid className="w-3.5 h-3.5" />
              Auto Grid
            </button>
            <button
              type="button"
              disabled={instances.length === 0}
              onClick={() => onArrange("grid_2x2", undefined, selectedMonitor)}
              className="h-7 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-foreground text-[12px] disabled:opacity-40"
            >
              2×2
            </button>
            <button
              type="button"
              disabled={instances.length === 0}
              onClick={() => onArrange("grid_3x2", undefined, selectedMonitor)}
              className="h-7 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-foreground text-[12px] disabled:opacity-40"
            >
              3×2
            </button>
            <button
              type="button"
              disabled={instances.length === 0}
              onClick={() => onArrange("side_by_side", undefined, selectedMonitor)}
              className="h-7 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-foreground text-[12px] flex items-center gap-1 disabled:opacity-40"
            >
              <Columns2 className="w-3.5 h-3.5" />
              Side by Side
            </button>
            <button
              type="button"
              disabled={instances.length === 0}
              onClick={() => onArrange("cascade", undefined, selectedMonitor)}
              className="h-7 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-foreground text-[12px] flex items-center gap-1 disabled:opacity-40"
            >
              <Layers className="w-3.5 h-3.5" />
              Cascade
            </button>
          </div>

          <div className="flex items-center gap-1.5">
            <span className="text-[11.5px] text-muted-foreground">Cols:</span>
            <input
              type="number"
              min={1}
              max={8}
              value={customCols}
              onChange={(e) =>
                setCustomCols(Math.max(1, Math.min(8, Number(e.target.value) || 1)))
              }
              className="w-12 h-7 px-2 rounded-md bg-card border border-input font-mono tabular-nums text-[12px] text-foreground"
            />
            <button
              type="button"
              disabled={instances.length === 0}
              onClick={() => onArrange("custom", customCols, selectedMonitor)}
              className="h-7 px-2.5 rounded-md bg-secondary hover:bg-accent border border-border text-[11.5px] text-secondary-foreground disabled:opacity-40"
            >
              Apply
            </button>
          </div>
        </div>

        {/* Resize Quick Selector & Auto-Close Timer */}
        <div className="pt-2.5 border-t border-border/60 flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-1.5">
            <Maximize2 className="w-3.5 h-3.5 text-muted-foreground" />
            <span className="text-[11.5px] text-muted-foreground">Resize:</span>
            <select
              value={resizePresetIdx}
              onChange={(e) => setResizePresetIdx(Number(e.target.value))}
              className="h-7 px-2 rounded-md bg-card border border-input font-mono text-[11.5px] text-foreground"
              title="Target window dimensions for active Roblox clients"
            >
              {RESIZE_PRESETS.map((preset, idx) => (
                <option key={preset.label} value={idx}>
                  {preset.label}
                </option>
              ))}
            </select>
            <button
              type="button"
              disabled={instances.length === 0 || resizingWindows}
              onClick={() => {
                const p = RESIZE_PRESETS[resizePresetIdx] ?? RESIZE_PRESETS[0];
                onResizeWindows(p.width, p.height);
              }}
              className="h-7 px-2.5 rounded-md bg-secondary hover:bg-accent border border-border text-[11.5px] font-medium text-secondary-foreground disabled:opacity-40 transition-colors"
            >
              {resizingWindows ? "Resizing..." : "Apply Resize"}
            </button>
          </div>

          <div className="flex items-center gap-2">
            <Timer className="w-3.5 h-3.5 text-muted-foreground" />
            <span className="text-[11.5px] text-muted-foreground">Auto Close:</span>
            <select
              value={
                autoCloseStatus?.active
                  ? autoCloseChoice === "0"
                    ? "active"
                    : autoCloseChoice
                  : "0"
              }
              onChange={(e) => {
                const mins = Number(e.target.value);
                if (!Number.isNaN(mins)) {
                  setAutoCloseChoice(String(mins));
                  onSetAutoCloseTimer(mins);
                }
              }}
              className="h-7 px-2 rounded-md bg-card border border-input text-[11.5px] text-foreground"
              title="Automatically terminate all Roblox instances after a set duration"
            >
              <option value="0">Off</option>
              {autoCloseStatus?.active && autoCloseChoice === "0" && (
                <option value="active" disabled>
                  Active
                </option>
              )}
              <option value="60">1h</option>
              <option value="120">2h</option>
              <option value="240">4h</option>
              <option value="480">8h</option>
            </select>
            {autoCloseStatus?.active && (
              <span
                className="inline-flex items-center gap-1.5 h-7 px-2.5 rounded-md bg-amber-500/15 border border-amber-500/35 font-mono tabular-nums text-[11.5px] font-medium text-amber-500"
                title="Remaining time until all Roblox clients are closed"
              >
                <span className="w-1.5 h-1.5 rounded-full bg-amber-500" />
                {formatCountdown(autoCloseStatus.remainingSec)}
              </span>
            )}
          </div>
        </div>
      </div>

      {/* Watchdog Offline / Rejoin Queue Banner */}
      {watchdogSummary &&
        (watchdogSummary.waitingForNetworkCount > 0 || watchdogSummary.networkOffline) && (
          <div
            className={`px-5 py-2.5 border-b border-border flex items-center justify-between gap-3 shrink-0 text-[12.5px] ${
              watchdogSummary.networkOffline
                ? "bg-amber-500/10 text-amber-500"
                : "bg-secondary/60 text-foreground"
            }`}
          >
            <div className="flex items-center gap-2.5 min-w-0">
              {watchdogSummary.networkOffline ? (
                <WifiOff className="w-4 h-4 shrink-0 text-amber-500" />
              ) : (
                <RotateCcw className="w-3.5 h-3.5 shrink-0 animate-spin text-muted-foreground" />
              )}
              <span className="truncate">
                {watchdogSummary.networkOffline
                  ? watchdogSummary.waitingForNetworkCount > 0
                    ? `Network offline — waiting for internet to rejoin ${watchdogSummary.waitingForNetworkCount} queued client(s): ${watchdogSummary.queuedUsernames
                        .map((u) => `@${u}`)
                        .join(", ")}`
                    : "Network offline — waiting for internet connection..."
                  : `Rejoining ${watchdogSummary.waitingForNetworkCount} queued client(s): ${watchdogSummary.queuedUsernames
                      .map((u) => `@${u}`)
                      .join(", ")}...`}
              </span>
            </div>
            <button
              type="button"
              onClick={onCloseAll}
              className="h-6 px-2 rounded-md bg-card hover:bg-secondary border border-border text-[11px] font-medium text-foreground shrink-0 transition-colors"
              title="Clear queued rejoins and stop Watchdog for active clients"
            >
              Cancel Queue
            </button>
          </div>
        )}

      {/* Instances List */}
      <div className="flex-1 min-h-0 overflow-y-auto">
        {instances.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center px-6 text-center">
            <div className="w-11 h-11 rounded-lg bg-card border border-border flex items-center justify-center mb-4">
              <AppWindow className="w-5 h-5 text-muted-foreground" />
            </div>
            <h2 className="text-[15px] font-semibold text-foreground tracking-[-0.02em]">
              No Roblox windows detected
            </h2>
            <p className="mt-1.5 max-w-sm text-[13px] text-muted-foreground">
              Launch accounts from the Accounts tab. Running{" "}
              <code className="font-mono text-[12px] text-foreground">RobloxPlayerBeta.exe</code>{" "}
              clients appear here automatically with auto-tagged window titles and Auto-Rejoin guard.
            </p>
          </div>
        ) : (
          <table className="w-full border-collapse text-left">
            <thead className="sticky top-0 z-10 bg-surface-subtle border-b border-border text-[11.5px] font-medium text-muted-foreground">
              <tr>
                <th className="py-2.5 pl-5 pr-2">Window / Account</th>
                <th className="py-2.5 px-2 w-20">PID</th>
                <th className="py-2.5 px-2 w-24">Memory</th>
                <th className="py-2.5 px-2 w-20">Uptime</th>
                <th className="py-2.5 px-2 w-32">Auto-Rejoin</th>
                <th className="py-2.5 px-2 w-24">State</th>
                <th className="py-2.5 pl-2 pr-5 w-44 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border text-[13px]">
              {instances.map((inst) => {
                const isEditing = renamingHwnd === inst.hwnd && inst.hwnd !== 0;
                return (
                  <tr key={inst.pid} className="hover:bg-muted/40 transition-colors">
                    <td className="py-2.5 pl-5 pr-2 font-medium text-foreground">
                      {isEditing ? (
                        <div className="flex items-center gap-1.5">
                          <input
                            type="text"
                            value={titleDraft}
                            onChange={(e) => setTitleDraft(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") commitRename(inst.hwnd);
                              if (e.key === "Escape") setRenamingHwnd(null);
                            }}
                            className="h-7 px-2 rounded-md bg-background border border-ring text-[12.5px] text-foreground w-56"
                            autoFocus
                          />
                          <button
                            type="button"
                            onClick={() => commitRename(inst.hwnd)}
                            className="h-7 w-7 rounded-md bg-primary text-primary-foreground flex items-center justify-center"
                          >
                            <Check className="w-3.5 h-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => setRenamingHwnd(null)}
                            className="h-7 w-7 rounded-md bg-secondary text-secondary-foreground flex items-center justify-center"
                          >
                            <X className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      ) : (
                        <div className="min-w-0">
                          <div className="truncate max-w-[260px]">{inst.title}</div>
                          {inst.username && (
                            <div className="text-[11px] text-muted-foreground font-mono">
                              @{inst.username}
                              {inst.relaunchCount > 0 && (
                                <span className="ml-1.5 text-amber-500">
                                  · rejoined ×{inst.relaunchCount}
                                </span>
                              )}
                            </div>
                          )}
                          {inst.statusNote && (
                            <div
                              className="text-[11px] text-muted-foreground/85 truncate max-w-[260px] mt-0.5"
                              title={inst.statusNote}
                            >
                              {inst.statusNote}
                            </div>
                          )}
                        </div>
                      )}
                    </td>
                    <td className="py-2.5 px-2 font-mono tabular-nums text-[12px] text-muted-foreground">
                      {inst.pid}
                    </td>
                    <td className="py-2.5 px-2 font-mono tabular-nums text-[12px] text-foreground">
                      {inst.memoryMb.toFixed(1)} MB
                    </td>
                    <td className="py-2.5 px-2 font-mono tabular-nums text-[12px] text-muted-foreground">
                      {formatUptime(inst.uptimeSec)}
                    </td>
                    <td className="py-2.5 px-2">
                      {inst.accountId ? (
                        <button
                          type="button"
                          onClick={() => onToggleAutoRejoin(inst.pid, !inst.autoRejoin)}
                          className={`h-6 px-2 rounded-md text-[11px] font-medium inline-flex items-center gap-1 border transition-colors ${
                            inst.autoRejoin
                              ? "bg-emerald-500/15 border-emerald-500/40 text-emerald-500"
                              : "bg-card border-border text-muted-foreground hover:text-foreground"
                          }`}
                        >
                          <RotateCcw className="w-3 h-3" />
                          {inst.autoRejoin ? "Guarded" : "Off"}
                        </button>
                      ) : (
                        <span className="text-[11.5px] text-muted-foreground">External</span>
                      )}
                    </td>
                    <td className="py-2.5 px-2">
                      {inst.hwnd === 0 ? (
                        <span className="text-[11.5px] text-amber-500">Starting</span>
                      ) : inst.isMinimized ? (
                        <span className="text-[11.5px] text-muted-foreground">Minimized</span>
                      ) : (
                        <span className="text-[11.5px] text-emerald-500">Visible</span>
                      )}
                    </td>
                    <td className="py-2.5 pl-2 pr-5 text-right">
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          disabled={inst.hwnd === 0}
                          onClick={() => onFocus(inst.hwnd)}
                          className="h-7 px-2 rounded-md bg-secondary hover:bg-primary hover:text-primary-foreground text-secondary-foreground border border-border text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors disabled:opacity-35"
                          title="Bring window to front"
                        >
                          <Eye className="w-3 h-3" />
                          Focus
                        </button>
                        <button
                          type="button"
                          disabled={inst.hwnd === 0}
                          onClick={() => {
                            setRenamingHwnd(inst.hwnd);
                            setTitleDraft(inst.title);
                          }}
                          className="h-7 w-7 rounded-md hover:bg-secondary text-muted-foreground hover:text-foreground inline-flex items-center justify-center disabled:opacity-35"
                          title="Rename window title"
                        >
                          <Pencil className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          disabled={inst.hwnd === 0}
                          onClick={() => onMinimize(inst.hwnd)}
                          className="h-7 w-7 rounded-md hover:bg-secondary text-muted-foreground hover:text-foreground inline-flex items-center justify-center disabled:opacity-35"
                          title="Minimize window"
                        >
                          <Minimize2 className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => onCloseOne(inst.pid)}
                          className="h-7 w-7 rounded-md hover:bg-destructive/15 text-muted-foreground hover:text-destructive inline-flex items-center justify-center"
                          title="Terminate process (disables Auto-Rejoin for this window)"
                        >
                          <X className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};
