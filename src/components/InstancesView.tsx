import React, { useState } from "react";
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
} from "lucide-react";
import type { MonitorInfo, RobloxInstanceInfo } from "../types";

interface InstancesViewProps {
  instances: RobloxInstanceInfo[];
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
}) => {
  const [renamingHwnd, setRenamingHwnd] = useState<number | null>(null);
  const [titleDraft, setTitleDraft] = useState("");
  const [customCols, setCustomCols] = useState(2);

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
      <header className="h-14 px-5 border-b border-[#1E2433] bg-[#0D1017] flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3">
          <h1 className="text-[15px] font-semibold tracking-[-0.02em] text-[#F8FAFC]">
            Active Roblox Instances
          </h1>
          <span className="px-2 py-0.5 rounded bg-[#151C2B] border border-[#252E42] font-mono tabular-nums text-[11.5px] text-cyan-300">
            {instances.length} running ·{" "}
            {totalRamMb >= 1024
              ? `${(totalRamMb / 1024).toFixed(2)} GB`
              : `${totalRamMb.toFixed(0)} MB`}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onRefresh}
            className="h-8 px-2.5 rounded-md bg-[#141925] hover:bg-[#1B2233] border border-[#252D3F] text-[12px] text-[#CBD5E1] flex items-center gap-1.5"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Refresh
          </button>
          <button
            type="button"
            disabled={instances.length === 0}
            onClick={onMinimizeAll}
            className="h-8 px-2.5 rounded-md bg-[#141925] hover:bg-[#1B2233] border border-[#252D3F] text-[12px] text-[#CBD5E1] flex items-center gap-1.5 disabled:opacity-40"
          >
            <Minimize2 className="w-3.5 h-3.5" />
            Minimize All
          </button>
          <button
            type="button"
            disabled={instances.length === 0}
            onClick={onCloseAll}
            className="h-8 px-3 rounded-md bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/35 text-[12px] font-medium text-rose-300 flex items-center gap-1.5 disabled:opacity-40"
          >
            <XOctagon className="w-3.5 h-3.5" />
            Terminate All
          </button>
        </div>
      </header>

      {/* Window Tiling + Multi-Monitor Strip */}
      <div className="px-5 py-3 border-b border-[#1E2433] bg-[#0F131C] flex items-center justify-between gap-3 flex-wrap shrink-0">
        <div className="flex items-center gap-2 flex-wrap">
          {monitors.length > 0 && (
            <div className="flex items-center gap-1.5 mr-1">
              <Monitor className="w-3.5 h-3.5 text-cyan-400" />
              <select
                value={selectedMonitor}
                onChange={(e) => onSelectMonitor(Number(e.target.value))}
                className="h-7 px-2 rounded bg-[#121621] border border-[#252D3F] text-[11.5px] text-[#E6EAF2]"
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
            className="h-7 px-2.5 rounded bg-cyan-500/15 hover:bg-cyan-500/25 border border-cyan-500/35 text-cyan-200 text-[12px] font-medium flex items-center gap-1.5 disabled:opacity-40"
            title="Shortcut: Ctrl+Shift+G"
          >
            <LayoutGrid className="w-3.5 h-3.5" />
            Auto Grid
          </button>
          <button
            type="button"
            disabled={instances.length === 0}
            onClick={() => onArrange("grid_2x2", undefined, selectedMonitor)}
            className="h-7 px-2.5 rounded bg-[#141925] hover:bg-[#1D2537] border border-[#252D3F] text-[#D4DCEB] text-[12px] disabled:opacity-40"
          >
            2×2
          </button>
          <button
            type="button"
            disabled={instances.length === 0}
            onClick={() => onArrange("grid_3x2", undefined, selectedMonitor)}
            className="h-7 px-2.5 rounded bg-[#141925] hover:bg-[#1D2537] border border-[#252D3F] text-[#D4DCEB] text-[12px] disabled:opacity-40"
          >
            3×2
          </button>
          <button
            type="button"
            disabled={instances.length === 0}
            onClick={() => onArrange("side_by_side", undefined, selectedMonitor)}
            className="h-7 px-2.5 rounded bg-[#141925] hover:bg-[#1D2537] border border-[#252D3F] text-[#D4DCEB] text-[12px] flex items-center gap-1 disabled:opacity-40"
          >
            <Columns2 className="w-3.5 h-3.5" />
            Side by Side
          </button>
          <button
            type="button"
            disabled={instances.length === 0}
            onClick={() => onArrange("cascade", undefined, selectedMonitor)}
            className="h-7 px-2.5 rounded bg-[#141925] hover:bg-[#1D2537] border border-[#252D3F] text-[#D4DCEB] text-[12px] flex items-center gap-1 disabled:opacity-40"
          >
            <Layers className="w-3.5 h-3.5" />
            Cascade
          </button>
        </div>

        <div className="flex items-center gap-1.5">
          <span className="text-[11.5px] text-[#7D89A0]">Cols:</span>
          <input
            type="number"
            min={1}
            max={8}
            value={customCols}
            onChange={(e) =>
              setCustomCols(Math.max(1, Math.min(8, Number(e.target.value) || 1)))
            }
            className="w-12 h-7 px-2 rounded bg-[#121621] border border-[#252D3F] font-mono tabular-nums text-[12px] text-[#F1F5F9]"
          />
          <button
            type="button"
            disabled={instances.length === 0}
            onClick={() => onArrange("custom", customCols, selectedMonitor)}
            className="h-7 px-2.5 rounded bg-[#182030] hover:bg-[#222C42] border border-[#2A354D] text-[11.5px] text-[#E6EAF2] disabled:opacity-40"
          >
            Apply
          </button>
        </div>
      </div>

      {/* Instances List */}
      <div className="flex-1 min-h-0 overflow-y-auto">
        {instances.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center px-6 text-center">
            <div className="w-12 h-12 rounded-xl bg-[#131824] border border-[#252D3F] flex items-center justify-center mb-4">
              <AppWindow className="w-5 h-5 text-[#6E7A93]" />
            </div>
            <h2 className="text-[15px] font-semibold text-[#F1F5F9]">
              No Roblox windows detected
            </h2>
            <p className="mt-1.5 max-w-sm text-[13px] text-[#8490A7]">
              Launch accounts from the Accounts tab. Running{" "}
              <code className="font-mono text-[12px] text-cyan-300">RobloxPlayerBeta.exe</code>{" "}
              clients appear here automatically with auto-tagged window titles and Auto-Rejoin guard.
            </p>
          </div>
        ) : (
          <table className="w-full border-collapse text-left">
            <thead className="sticky top-0 z-10 bg-[#0F131C] border-b border-[#1E2433] text-[11.5px] font-medium text-[#7F8BA3]">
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
            <tbody className="divide-y divide-[#171C28] text-[13px]">
              {instances.map((inst) => {
                const isEditing = renamingHwnd === inst.hwnd && inst.hwnd !== 0;
                return (
                  <tr key={inst.pid} className="hover:bg-[#121723]">
                    <td className="py-2.5 pl-5 pr-2 font-medium text-[#F1F5F9]">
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
                            className="h-7 px-2 rounded bg-[#0B0E15] border border-cyan-500/60 text-[12.5px] text-[#F8FAFC] w-56"
                            autoFocus
                          />
                          <button
                            type="button"
                            onClick={() => commitRename(inst.hwnd)}
                            className="h-7 w-7 rounded bg-cyan-500 text-[#071018] flex items-center justify-center"
                          >
                            <Check className="w-3.5 h-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => setRenamingHwnd(null)}
                            className="h-7 w-7 rounded bg-[#182030] text-[#94A0B8] flex items-center justify-center"
                          >
                            <X className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      ) : (
                        <div className="min-w-0">
                          <div className="truncate max-w-[260px]">{inst.title}</div>
                          {inst.username && (
                            <div className="text-[11px] text-cyan-300/85 font-mono">
                              @{inst.username}
                              {inst.relaunchCount > 0 && (
                                <span className="ml-1.5 text-amber-300">
                                  · rejoined ×{inst.relaunchCount}
                                </span>
                              )}
                            </div>
                          )}
                        </div>
                      )}
                    </td>
                    <td className="py-2.5 px-2 font-mono tabular-nums text-[12px] text-[#9AA6BD]">
                      {inst.pid}
                    </td>
                    <td className="py-2.5 px-2 font-mono tabular-nums text-[12px] text-[#D4DCEB]">
                      {inst.memoryMb.toFixed(1)} MB
                    </td>
                    <td className="py-2.5 px-2 font-mono tabular-nums text-[12px] text-[#9AA6BD]">
                      {formatUptime(inst.uptimeSec)}
                    </td>
                    <td className="py-2.5 px-2">
                      {inst.accountId ? (
                        <button
                          type="button"
                          onClick={() => onToggleAutoRejoin(inst.pid, !inst.autoRejoin)}
                          className={`h-6 px-2 rounded text-[11px] font-medium inline-flex items-center gap-1 border transition-colors ${
                            inst.autoRejoin
                              ? "bg-emerald-500/15 border-emerald-500/40 text-emerald-300"
                              : "bg-[#141925] border-[#252D3F] text-[#8894AC] hover:text-[#E6EAF2]"
                          }`}
                        >
                          <RotateCcw className="w-3 h-3" />
                          {inst.autoRejoin ? "Guarded" : "Off"}
                        </button>
                      ) : (
                        <span className="text-[11.5px] text-[#556075]">External</span>
                      )}
                    </td>
                    <td className="py-2.5 px-2">
                      {inst.hwnd === 0 ? (
                        <span className="text-[11.5px] text-amber-300">Starting</span>
                      ) : inst.isMinimized ? (
                        <span className="text-[11.5px] text-[#8894AC]">Minimized</span>
                      ) : (
                        <span className="text-[11.5px] text-emerald-400">Visible</span>
                      )}
                    </td>
                    <td className="py-2.5 pl-2 pr-5 text-right">
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          disabled={inst.hwnd === 0}
                          onClick={() => onFocus(inst.hwnd)}
                          className="h-7 px-2 rounded bg-[#152430] hover:bg-cyan-500 hover:text-[#071018] text-cyan-300 border border-cyan-500/30 text-[11.5px] font-medium inline-flex items-center gap-1 disabled:opacity-35"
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
                          className="h-7 w-7 rounded hover:bg-[#1E2638] text-[#8692AA] hover:text-[#E6EAF2] inline-flex items-center justify-center disabled:opacity-35"
                          title="Rename window title"
                        >
                          <Pencil className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          disabled={inst.hwnd === 0}
                          onClick={() => onMinimize(inst.hwnd)}
                          className="h-7 w-7 rounded hover:bg-[#1E2638] text-[#8692AA] hover:text-[#E6EAF2] inline-flex items-center justify-center disabled:opacity-35"
                          title="Minimize window"
                        >
                          <Minimize2 className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => onCloseOne(inst.pid)}
                          className="h-7 w-7 rounded hover:bg-rose-500/15 text-[#8692AA] hover:text-rose-400 inline-flex items-center justify-center"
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
