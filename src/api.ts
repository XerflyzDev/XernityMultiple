import { invoke } from "@tauri-apps/api/core";
import type {
  AccountPublic,
  AppLockStatus,
  AppSettings,
  AutoCloseStatus,
  BackupImportSummary,
  BulkImportResult,
  DiscordRpcStatus,
  GamePreset,
  LaunchProgressEvent,
  LaunchRequest,
  LogEntry,
  MemoryTrimResult,
  MonitorInfo,
  MultiRobloxStatus,
  PlaceInfo,
  QueueStartRequest,
  QueueStatus,
  RecentPlace,
  ReleaseUpdateInfo,
  ResolvedShareLink,
  RobloxInstallStatus,
  RobloxInstanceInfo,
  ServerListPage,
  UpdateCheckResult,
  WatchdogSummary,
} from "./types";

export const api = {
  // App Info, Pre-Flight & Update Checker
  getAppVersion: () => invoke<string>("get_app_version"),
  checkRobloxInstall: () => invoke<RobloxInstallStatus>("check_roblox_install"),
  checkUpdatePolicy: () => invoke<UpdateCheckResult>("check_update_policy"),
  installAppUpdate: (downloadUrl: string, checksumUrl: string) =>
    invoke<void>("install_app_update", { downloadUrl, checksumUrl }),
  checkLatestRelease: () => invoke<ReleaseUpdateInfo>("check_latest_release"),

  // App Lock
  getAppLockStatus: () => invoke<AppLockStatus>("get_app_lock_status"),
  unlockApp: (password: string) => invoke<boolean>("unlock_app", { password }),
  lockAppNow: () => invoke<void>("lock_app_now"),
  configureAppLock: (
    enable: boolean,
    currentPassword?: string | null,
    newPassword?: string | null
  ) =>
    invoke<AppLockStatus>("configure_app_lock", {
      enable,
      currentPassword: currentPassword || null,
      newPassword: newPassword || null,
    }),

  // Multi-Roblox engine
  getMultiRobloxStatus: () => invoke<MultiRobloxStatus>("get_multi_roblox_status"),
  toggleMultiRoblox: (enabled: boolean) =>
    invoke<MultiRobloxStatus>("toggle_multi_roblox", { enabled }),
  sweepSingletonHandles: () => invoke<number>("sweep_singleton_handles"),

  // Accounts
  listAccounts: () => invoke<AccountPublic[]>("list_accounts"),
  addAccountByCookie: (cookie: string, group?: string, notes?: string) =>
    invoke<AccountPublic>("add_account_by_cookie", {
      cookie,
      group: group || null,
      notes: notes || null,
    }),
  bulkImportCookies: (rawText: string, group?: string) =>
    invoke<BulkImportResult>("bulk_import_cookies", {
      rawText,
      group: group || null,
    }),
  openBrowserLogin: (group?: string) =>
    invoke<void>("open_browser_login", { group: group || null }),
  updateAccountMeta: (
    id: string,
    group: string,
    notes: string,
    assignedPlaceId?: string | null,
    assignedJobId?: string | null,
    assignedPrivateServerLink?: string | null
  ) =>
    invoke<AccountPublic>("update_account_meta", {
      id,
      group,
      notes,
      assignedPlaceId: assignedPlaceId || null,
      assignedJobId: assignedJobId || null,
      assignedPrivateServerLink: assignedPrivateServerLink || null,
    }),
  setAccountFinished: (id: string, finished: boolean) =>
    invoke<AccountPublic>("set_account_finished", { id, finished }),
  removeAccount: (id: string) => invoke<void>("remove_account", { id }),
  refreshAccountsStatus: () => invoke<AccountPublic[]>("refresh_accounts_status"),
  refreshAccountsPresence: () => invoke<AccountPublic[]>("refresh_accounts_presence"),

  // Backup / Restore
  exportEncryptedBackup: (password: string) =>
    invoke<string>("export_encrypted_backup", { password }),
  importEncryptedBackup: (vaultJson: string, password: string) =>
    invoke<BackupImportSummary>("import_encrypted_backup", { vaultJson, password }),

  // Game & Launcher
  fetchPlaceInfo: (placeId: string) => invoke<PlaceInfo>("fetch_place_info", { placeId }),
  fetchPublicServers: (
    placeId: string,
    cursor?: string | null,
    sortOrder?: "Asc" | "Desc" | null,
    excludeFull?: boolean | null
  ) =>
    invoke<ServerListPage>("fetch_public_servers", {
      placeId,
      cursor: cursor || null,
      sortOrder: sortOrder || null,
      excludeFull: excludeFull ?? null,
    }),
  resolveShareLink: (url: string) => invoke<ResolvedShareLink>("resolve_share_link", { url }),
  launchAccounts: (req: LaunchRequest) =>
    invoke<LaunchProgressEvent[]>("launch_accounts", { req }),
  cancelBatchLaunch: () => invoke<void>("cancel_batch_launch"),

  // Queue Runner
  startQueue: (req: QueueStartRequest) =>
    invoke<QueueStatus>("start_queue", { req }),
  stopQueue: () => invoke<QueueStatus>("stop_queue"),
  getQueueStatus: () => invoke<QueueStatus>("get_queue_status"),

  // Discord Rich Presence (read-only built-in status & reconnect)
  getDiscordRpcStatus: () => invoke<DiscordRpcStatus>("get_discord_rpc_status"),
  reconnectDiscordRpc: () => invoke<DiscordRpcStatus>("reconnect_discord_rpc"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  // Settings & Presets
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>("save_settings", { settings }),
  listPresets: () => invoke<GamePreset[]>("list_presets"),
  savePreset: (payload: {
    name: string;
    placeId: string;
    jobId?: string | null;
    privateServerLink?: string | null;
    iconUrl?: string | null;
  }) =>
    invoke<GamePreset>("save_preset", {
      name: payload.name,
      placeId: payload.placeId,
      jobId: payload.jobId || null,
      privateServerLink: payload.privateServerLink || null,
      iconUrl: payload.iconUrl || null,
    }),
  removePreset: (id: string) => invoke<void>("remove_preset", { id }),

  // Recent Places History
  listRecentPlaces: () => invoke<RecentPlace[]>("list_recent_places"),
  togglePinRecentPlace: (placeId: string) =>
    invoke<RecentPlace[]>("toggle_pin_recent_place", { placeId }),
  removeRecentPlace: (placeId: string) =>
    invoke<RecentPlace[]>("remove_recent_place", { placeId }),
  clearRecentPlaces: () => invoke<RecentPlace[]>("clear_recent_places"),

  // Window, Monitor & Watchdog Manager
  listMonitors: () => invoke<MonitorInfo[]>("list_monitors"),
  listRobloxInstances: () => invoke<RobloxInstanceInfo[]>("list_roblox_instances"),
  getWatchdogSummary: () => invoke<WatchdogSummary>("get_watchdog_summary"),
  setInstanceAutoRejoin: (pid: number, enabled: boolean) =>
    invoke<boolean>("set_instance_auto_rejoin", { pid, enabled }),
  focusRobloxWindow: (hwnd: number) => invoke<void>("focus_roblox_window", { hwnd }),
  minimizeRobloxWindow: (hwnd: number) => invoke<void>("minimize_roblox_window", { hwnd }),
  renameRobloxWindow: (hwnd: number, title: string) =>
    invoke<void>("rename_roblox_window", { hwnd, title }),
  closeRobloxInstance: (pid: number) => invoke<void>("close_roblox_instance", { pid }),
  closeAllRobloxInstances: () => invoke<number>("close_all_roblox_instances"),
  minimizeAllRobloxInstances: () => invoke<number>("minimize_all_roblox_instances"),
  arrangeRobloxWindows: (
    mode: string,
    customCols?: number,
    monitorIndex?: number
  ) =>
    invoke<number>("arrange_roblox_windows", {
      mode,
      customCols: customCols || null,
      monitorIndex: monitorIndex ?? null,
    }),
  trimRobloxMemory: () => invoke<MemoryTrimResult>("trim_roblox_memory"),
  resizeRobloxWindows: (width: number, height: number) =>
    invoke<number>("resize_roblox_windows", { width, height }),
  setAutoCloseTimer: (minutes: number) =>
    invoke<AutoCloseStatus>("set_auto_close_timer", { minutes }),
  getAutoCloseStatus: () => invoke<AutoCloseStatus>("get_auto_close_status"),

  // Activity Logs
  listActivityLogs: (limit?: number) =>
    invoke<LogEntry[]>("list_activity_logs", { limit: limit ?? null }),
  clearActivityLogs: () => invoke<void>("clear_activity_logs"),
  exportActivityLogs: () => invoke<string>("export_activity_logs"),
};
