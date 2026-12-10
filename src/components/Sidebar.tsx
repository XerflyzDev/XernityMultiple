import React from "react";
import {
  Users,
  AppWindow,
  Server,
  Settings,
  Unlock,
  ShieldCheck,
  ShieldOff,
  Lock,
} from "lucide-react";
import type { DiscordRpcStatus, MultiRobloxStatus } from "../types";

export type NavTab = "accounts" | "instances" | "servers" | "settings";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  multiStatus: MultiRobloxStatus | null;
  onToggleMulti: (enabled: boolean) => void;
  onSweepHandles: () => void;
  accountCount: number;
  selectedCount: number;
  instanceCount: number;
  rejoinCount: number;
  totalMemoryMb: number;
  sweeping: boolean;
  appLockEnabled: boolean;
  onLockNow: () => void;
  discordStatus: DiscordRpcStatus | null;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelectTab,
  multiStatus,
  onToggleMulti,
  onSweepHandles,
  accountCount,
  selectedCount,
  instanceCount,
  rejoinCount,
  totalMemoryMb,
  sweeping,
  appLockEnabled,
  onLockNow,
  discordStatus,
}) => {
  const isMultiOn = multiStatus?.enabled ?? false;

  const navItems: {
    id: NavTab;
    label: string;
    icon: React.ReactNode;
    badge?: string | number;
  }[] = [
    {
      id: "accounts",
      label: "Accounts",
      icon: <Users className="w-4 h-4" />,
      badge: accountCount > 0 ? accountCount : undefined,
    },
    {
      id: "instances",
      label: "Instances",
      icon: <AppWindow className="w-4 h-4" />,
      badge: instanceCount > 0 ? instanceCount : undefined,
    },
    {
      id: "servers",
      label: "Servers & Presets",
      icon: <Server className="w-4 h-4" />,
    },
    {
      id: "settings",
      label: "Settings",
      icon: <Settings className="w-4 h-4" />,
    },
  ];

  return (
    <aside className="w-[236px] shrink-0 bg-[#0D1017] border-r border-[#1E2433] flex flex-col justify-between select-none">
      <div>
        {/* Brand Header */}
        <div className="h-14 px-4 flex items-center justify-between gap-2 border-b border-[#1E2433]">
          <div className="flex items-center gap-2.5 min-w-0">
            <svg
              width="28"
              height="28"
              viewBox="0 0 28 28"
              fill="none"
              xmlns="http://www.w3.org/2000/svg"
              className="shrink-0"
            >
              <rect
                x="1"
                y="1"
                width="26"
                height="26"
                rx="6"
                fill="#111827"
                stroke="#22D3EE"
                strokeWidth="1.5"
              />
              <rect x="6" y="6" width="10" height="10" rx="1.5" fill="#0EA5E9" fillOpacity="0.55" />
              <rect x="9" y="9" width="10" height="10" rx="1.5" fill="#06B6D4" fillOpacity="0.82" />
              <rect x="12" y="12" width="10" height="10" rx="1.5" fill="#22D3EE" />
              <rect x="15.5" y="15.5" width="3.5" height="3.5" rx="0.5" fill="#0B0D12" />
            </svg>
            <div className="min-w-0">
              <div className="text-[14px] font-semibold tracking-[-0.02em] text-[#F1F5F9] leading-tight truncate">
                XernityMultiple
              </div>
              <div className="text-[11px] text-[#7D89A0] leading-tight">
                v1.2.0 · Win32
              </div>
            </div>
          </div>

          {appLockEnabled && (
            <button
              type="button"
              onClick={onLockNow}
              className="h-7 w-7 rounded-md bg-[#141925] hover:bg-[#1E273B] border border-[#252D3F] text-[#94A0B8] hover:text-cyan-300 flex items-center justify-center shrink-0"
              title="Lock XernityMultiple now"
            >
              <Lock className="w-3.5 h-3.5" />
            </button>
          )}
        </div>

        {/* Multi-Roblox Engine Control */}
        <div className="p-3 border-b border-[#1E2433]">
          <div
            className={`rounded-lg border p-3 transition-colors ${
              isMultiOn
                ? "bg-[#0F1E26] border-cyan-500/40"
                : "bg-[#121621] border-[#252D3F]"
            }`}
          >
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 min-w-0">
                {isMultiOn ? (
                  <ShieldCheck className="w-4 h-4 text-cyan-400 shrink-0" />
                ) : (
                  <ShieldOff className="w-4 h-4 text-[#7D89A0] shrink-0" />
                )}
                <span className="text-[12.5px] font-semibold text-[#F1F5F9] truncate">
                  Multi-Roblox
                </span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={isMultiOn}
                onClick={() => onToggleMulti(!isMultiOn)}
                className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors ${
                  isMultiOn ? "bg-cyan-500" : "bg-[#2A3347]"
                }`}
              >
                <span
                  className={`inline-block h-3.5 w-3.5 transform rounded-full bg-[#0B0D12] transition-transform ${
                    isMultiOn ? "translate-x-[18px]" : "translate-x-[3px]"
                  }`}
                />
              </button>
            </div>

            <div className="mt-2 flex items-center gap-1.5 text-[11px]">
              <span
                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                  isMultiOn ? "bg-emerald-400" : "bg-[#566074]"
                }`}
              />
              <span className={isMultiOn ? "text-cyan-200/90" : "text-[#8490A7]"}>
                {isMultiOn
                  ? "Singleton Event & Mutex locked"
                  : "Single-instance mode"}
              </span>
            </div>

            <button
              type="button"
              onClick={onSweepHandles}
              disabled={sweeping}
              className="mt-2.5 w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-md text-[11.5px] font-medium bg-[#182030] hover:bg-[#1F293D] text-[#D4DCEB] border border-[#2A344B] transition-colors disabled:opacity-50"
              title="Close ROBLOX_singletonEvent handles in already-running Roblox windows (Ctrl+Shift+U)"
            >
              <Unlock className="w-3.5 h-3.5 text-cyan-400" />
              {sweeping ? "Unlocking..." : "Unlock Running Clients"}
            </button>
          </div>
        </div>

        {/* Navigation Links */}
        <nav className="p-2 space-y-0.5">
          {navItems.map((item) => {
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onSelectTab(item.id)}
                className={`w-full flex items-center justify-between px-3 py-2 rounded-md text-[13px] font-medium transition-colors ${
                  active
                    ? "bg-[#172133] text-[#F8FAFC] border border-cyan-500/30"
                    : "text-[#94A0B8] hover:text-[#E6EAF2] hover:bg-[#131824] border border-transparent"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <span className={active ? "text-cyan-400" : "text-[#6D7991]"}>
                    {item.icon}
                  </span>
                  {item.label}
                </span>
                {item.badge !== undefined && (
                  <span
                    className={`px-1.5 py-0.5 text-[11px] font-mono tabular-nums rounded ${
                      active
                        ? "bg-cyan-500/20 text-cyan-300"
                        : "bg-[#1A2030] text-[#94A0B8]"
                    }`}
                  >
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Footer Live Telemetry */}
      <div className="p-3 border-t border-[#1E2433] bg-[#0B0E15] text-[11.5px] space-y-1.5">
        <div className="flex items-center justify-between text-[#8894AC]">
          <span>Selected accounts</span>
          <span className="font-mono tabular-nums text-[#E6EAF2]">
            {selectedCount} / {accountCount}
          </span>
        </div>
        <div className="flex items-center justify-between text-[#8894AC]">
          <span>Active clients</span>
          <span className="font-mono tabular-nums text-emerald-400">
            {instanceCount} running
          </span>
        </div>
        {rejoinCount > 0 && (
          <div className="flex items-center justify-between text-[#8894AC]">
            <span>Watchdog active</span>
            <span className="font-mono tabular-nums text-cyan-300">
              {rejoinCount} guarded
            </span>
          </div>
        )}
        {discordStatus?.enabled && (
          <div className="flex items-center justify-between text-[#8894AC]">
            <span>Discord RPC</span>
            <span
              className={`font-medium ${
                discordStatus.connected
                  ? "text-[#818CF8]"
                  : discordStatus.state === "error"
                  ? "text-rose-400"
                  : "text-amber-300"
              }`}
            >
              {discordStatus.connected
                ? "Connected"
                : discordStatus.state === "missing_client_id"
                ? "Needs ID"
                : discordStatus.state === "error"
                ? "Error"
                : "Waiting"}
            </span>
          </div>
        )}
        <div className="flex items-center justify-between text-[#8894AC]">
          <span>Roblox RAM</span>
          <span className="font-mono tabular-nums text-[#D4DCEB]">
            {totalMemoryMb >= 1024
              ? `${(totalMemoryMb / 1024).toFixed(2)} GB`
              : `${totalMemoryMb.toFixed(0)} MB`}
          </span>
        </div>
      </div>
    </aside>
  );
};
