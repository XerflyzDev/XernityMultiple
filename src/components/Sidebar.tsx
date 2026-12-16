import React from "react";
import {
  Users,
  AppWindow,
  Server,
  ScrollText,
  Settings,
  Unlock,
  ShieldCheck,
  ShieldOff,
  Lock,
  Sun,
  Moon,
  ArrowUpRight,
  RefreshCw,
} from "lucide-react";
import type {
  AutoCloseStatus,
  DiscordRpcStatus,
  MultiRobloxStatus,
  QueueStatus,
  UpdateCheckResult,
  WatchdogSummary,
} from "../types";

function formatCountdown(sec: number): string {
  const clamped = Math.max(0, Math.floor(sec));
  const h = Math.floor(clamped / 3600);
  const m = Math.floor((clamped % 3600) / 60);
  const s = clamped % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export type NavTab = "accounts" | "instances" | "servers" | "logs" | "settings";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  appVersion: string;
  updateInfo: UpdateCheckResult | null;
  checkingUpdates: boolean;
  onCheckForUpdates: () => void;
  onOpenUpdateModal: () => void;
  multiStatus: MultiRobloxStatus | null;
  onToggleMulti: (enabled: boolean) => void;
  onSweepHandles: () => void;
  accountCount: number;
  selectedCount: number;
  instanceCount: number;
  alertCount: number;
  rejoinCount: number;
  watchdogSummary: WatchdogSummary | null;
  queueStatus: QueueStatus | null;
  autoCloseStatus: AutoCloseStatus | null;
  totalMemoryMb: number;
  sweeping: boolean;
  appLockEnabled: boolean;
  onLockNow: () => void;
  discordStatus: DiscordRpcStatus | null;
  theme: "dark" | "light";
  onToggleTheme: () => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelectTab,
  appVersion,
  updateInfo,
  checkingUpdates,
  onCheckForUpdates,
  onOpenUpdateModal,
  multiStatus,
  onToggleMulti,
  onSweepHandles,
  accountCount,
  selectedCount,
  instanceCount,
  alertCount,
  rejoinCount,
  watchdogSummary,
  queueStatus,
  autoCloseStatus,
  totalMemoryMb,
  sweeping,
  appLockEnabled,
  onLockNow,
  discordStatus,
  theme,
  onToggleTheme,
}) => {
  const isMultiOn = multiStatus?.enabled ?? false;

  const navItems: {
    id: NavTab;
    label: string;
    icon: React.ReactNode;
    badge?: string | number;
    badgeAlert?: boolean;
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
      id: "logs",
      label: "Activity Logs",
      icon: <ScrollText className="w-4 h-4" />,
      badge: activeTab !== "logs" && alertCount > 0 ? alertCount : undefined,
      badgeAlert: activeTab !== "logs" && alertCount > 0,
    },
    {
      id: "settings",
      label: "Settings",
      icon: <Settings className="w-4 h-4" />,
    },
  ];

  return (
    <aside className="w-[236px] shrink-0 bg-sidebar border-r border-border flex flex-col justify-between select-none">
      <div>
        {/* Brand Header — Vercel Monochrome Precision */}
        <div className="h-14 px-4 flex items-center justify-between gap-2 border-b border-border">
          <div className="flex items-center gap-2.5 min-w-0">
            <svg
              width="24"
              height="24"
              viewBox="0 0 28 28"
              fill="none"
              xmlns="http://www.w3.org/2000/svg"
              className="shrink-0 text-foreground"
            >
              <rect
                x="1"
                y="1"
                width="26"
                height="26"
                rx="6"
                fill="currentColor"
                fillOpacity="0.08"
                stroke="currentColor"
                strokeOpacity="0.35"
                strokeWidth="1.5"
              />
              <rect x="6" y="6" width="9.5" height="9.5" rx="1.5" fill="currentColor" fillOpacity="0.28" />
              <rect x="9.25" y="9.25" width="9.5" height="9.5" rx="1.5" fill="currentColor" fillOpacity="0.58" />
              <rect x="12.5" y="12.5" width="9.5" height="9.5" rx="1.5" fill="currentColor" />
            </svg>
            <div className="min-w-0">
              <div className="text-[13.5px] font-semibold tracking-[-0.025em] text-foreground leading-tight truncate">
                XernityMultiple
              </div>
              <button
                type="button"
                onClick={onCheckForUpdates}
                disabled={checkingUpdates}
                className="mt-0.5 inline-flex items-center gap-1 text-[11px] text-muted-foreground hover:text-foreground leading-tight font-mono transition-colors disabled:opacity-60"
                title="Click to check for updates"
              >
                <span>{appVersion.startsWith("v") ? appVersion : `v${appVersion}`}</span>
                <RefreshCw
                  className={`w-2.5 h-2.5 ${
                    checkingUpdates ? "animate-spin text-foreground" : "opacity-65"
                  }`}
                />
              </button>
            </div>
          </div>

          <div className="flex items-center gap-1 shrink-0">
            <button
              type="button"
              onClick={onToggleTheme}
              className="h-7 w-7 rounded-md bg-transparent hover:bg-secondary text-muted-foreground hover:text-foreground border border-border flex items-center justify-center transition-colors"
              title={theme === "dark" ? "Switch to Vercel Light" : "Switch to Vercel Dark"}
            >
              {theme === "dark" ? (
                <Sun className="w-3.5 h-3.5" />
              ) : (
                <Moon className="w-3.5 h-3.5" />
              )}
            </button>
            {appLockEnabled && (
              <button
                type="button"
                onClick={onLockNow}
                className="h-7 w-7 rounded-md bg-transparent hover:bg-secondary text-muted-foreground hover:text-foreground border border-border flex items-center justify-center transition-colors"
                title="Lock XernityMultiple now"
              >
                <Lock className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        </div>

        {/* Prominent Green Update Button */}
        {updateInfo?.hasUpdate && (
          <div className="px-3 pt-2.5">
            <button
              type="button"
              onClick={onOpenUpdateModal}
              className="w-full px-2.5 py-1.5 rounded-md bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/40 text-[11.5px] font-medium text-emerald-600 dark:text-emerald-400 flex items-center justify-between gap-1.5 transition-colors"
              title={`Install XernityMultiple ${
                updateInfo.latestVersion.startsWith("v")
                  ? updateInfo.latestVersion
                  : `v${updateInfo.latestVersion}`
              }`}
            >
              <span className="flex items-center gap-1.5 min-w-0">
                <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0" />
                <span className="truncate font-mono">
                  Update{" "}
                  {updateInfo.latestVersion.startsWith("v")
                    ? updateInfo.latestVersion
                    : `v${updateInfo.latestVersion}`}
                </span>
              </span>
              <ArrowUpRight className="w-3.5 h-3.5 shrink-0" />
            </button>
          </div>
        )}

        {/* Multi-Roblox Engine Control */}
        <div className="p-3 border-b border-border">
          <div className="rounded-lg border border-border bg-card p-3 transition-colors">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 min-w-0">
                {isMultiOn ? (
                  <ShieldCheck className="w-4 h-4 text-foreground shrink-0" />
                ) : (
                  <ShieldOff className="w-4 h-4 text-muted-foreground shrink-0" />
                )}
                <span className="text-[12.5px] font-medium text-foreground truncate">
                  Multi-Roblox
                </span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={isMultiOn}
                onClick={() => onToggleMulti(!isMultiOn)}
                className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors ${
                  isMultiOn
                    ? "bg-primary border-primary"
                    : "bg-muted border-border"
                }`}
              >
                <span
                  className={`inline-block h-3.5 w-3.5 transform rounded-full transition-transform ${
                    isMultiOn
                      ? "translate-x-[17px] bg-primary-foreground"
                      : "translate-x-[2px] bg-muted-foreground"
                  }`}
                />
              </button>
            </div>

            <div
              className="mt-2 flex items-center gap-1.5 text-[11px]"
              title={multiStatus?.message ?? undefined}
            >
              <span
                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                  !isMultiOn
                    ? "bg-muted-foreground/50"
                    : multiStatus?.eventHeld
                    ? "bg-emerald-500"
                    : "bg-amber-500"
                }`}
              />
              <span className="text-muted-foreground truncate">
                {!isMultiOn
                  ? "Single-instance mode"
                  : multiStatus?.eventHeld
                  ? "Singleton Event blocked & Mutex locked"
                  : "Event held by Roblox — click Unlock"}
              </span>
            </div>

            <button
              type="button"
              onClick={onSweepHandles}
              disabled={sweeping}
              className="mt-2.5 w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-md text-[11.5px] font-medium bg-secondary hover:bg-accent text-secondary-foreground border border-border transition-colors disabled:opacity-45"
              title="Close ROBLOX_singletonEvent handles in already-running Roblox windows (Ctrl+Shift+U)"
            >
              <Unlock className="w-3.5 h-3.5" />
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
                    ? "bg-secondary text-foreground border border-border"
                    : "text-muted-foreground hover:text-foreground hover:bg-muted/70 border border-transparent"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <span className={active ? "text-foreground" : "text-muted-foreground"}>
                    {item.icon}
                  </span>
                  {item.label}
                </span>
                {item.badge !== undefined && (
                  <span
                    className={`px-1.5 py-0.5 text-[11px] font-mono tabular-nums rounded ${
                      active
                        ? "bg-primary text-primary-foreground"
                        : item.badgeAlert
                        ? "bg-amber-500/15 text-amber-600 dark:text-amber-400 border border-amber-500/30"
                        : "bg-muted text-muted-foreground"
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
      <div className="p-3.5 border-t border-border bg-surface-subtle text-[11.5px] space-y-1.5">
        <div className="flex items-center justify-between text-muted-foreground">
          <span>Selected accounts</span>
          <span className="font-mono tabular-nums text-foreground">
            {selectedCount} / {accountCount}
          </span>
        </div>
        <div className="flex items-center justify-between text-muted-foreground">
          <span>Active clients</span>
          <span className="font-mono tabular-nums text-foreground flex items-center gap-1.5">
            {instanceCount > 0 && (
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />
            )}
            {instanceCount} running
          </span>
        </div>
        {rejoinCount > 0 && (
          <div className="flex items-center justify-between text-muted-foreground">
            <span>Watchdog active</span>
            <span className="font-mono tabular-nums text-foreground">
              {rejoinCount} guarded
            </span>
          </div>
        )}
        {queueStatus?.running && (
          <div className="flex items-center justify-between text-muted-foreground">
            <span>Queue</span>
            <span className="font-mono tabular-nums text-emerald-500 flex items-center gap-1.5">
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0" />
              {queueStatus.activeAccountIds.length} active · {queueStatus.queuedAccountIds.length} queued
            </span>
          </div>
        )}
        {autoCloseStatus?.active && (
          <div className="flex items-center justify-between text-muted-foreground">
            <span>Auto-Close</span>
            <span className="font-mono tabular-nums text-amber-500">
              {formatCountdown(autoCloseStatus.remainingSec)}
            </span>
          </div>
        )}
        {watchdogSummary?.networkOffline && (
          <div className="flex items-center justify-between text-muted-foreground">
            <span>Network</span>
            <span className="font-medium text-amber-500 flex items-center gap-1.5">
              <span className="w-1.5 h-1.5 rounded-full bg-amber-500" />
              Waiting for Net
            </span>
          </div>
        )}
        {discordStatus && (
          <div className="flex items-center justify-between text-muted-foreground">
            <span>Discord RPC</span>
            <span className="font-medium text-foreground flex items-center gap-1.5">
              <span
                className={`w-1.5 h-1.5 rounded-full ${
                  discordStatus.connected
                    ? "bg-emerald-500"
                    : discordStatus.state === "error"
                    ? "bg-destructive"
                    : "bg-amber-500"
                }`}
              />
              {discordStatus.connected
                ? "Connected"
                : discordStatus.state === "error"
                ? "Error"
                : "Waiting"}
            </span>
          </div>
        )}
        <div className="flex items-center justify-between text-muted-foreground">
          <span>Roblox RAM</span>
          <span className="font-mono tabular-nums text-foreground">
            {totalMemoryMb >= 1024
              ? `${(totalMemoryMb / 1024).toFixed(2)} GB`
              : `${totalMemoryMb.toFixed(0)} MB`}
          </span>
        </div>
      </div>
    </aside>
  );
};
