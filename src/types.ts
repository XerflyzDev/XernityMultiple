export interface MultiRobloxStatus {
  enabled: boolean;
  mutexHeld: boolean;
  eventHeld: boolean;
  message: string;
}

export interface AccountPublic {
  id: string;
  userId: number;
  username: string;
  displayName: string;
  avatarUrl: string | null;
  group: string;
  notes: string;
  isValid: boolean;
  presenceType: number | null;
  lastLocation: string | null;
  createdAt: string;
  lastUsed: string | null;
  assignedPlaceId: string | null;
  assignedJobId: string | null;
  assignedPrivateServerLink: string | null;
  finished: boolean;
  isBanned: boolean;
}

export interface GamePreset {
  id: string;
  name: string;
  placeId: string;
  jobId: string | null;
  privateServerLink: string | null;
  iconUrl: string | null;
}

export interface RecentPlace {
  placeId: string;
  name: string;
  iconUrl: string | null;
  lastJobId: string | null;
  lastPrivateServerLink: string | null;
  pinned: boolean;
  launchCount: number;
  lastUsed: string;
}

export interface AppSettings {
  multiRobloxEnabled: boolean;
  autoCloseSingletonHandles: boolean;
  autoTagWindowTitle: boolean;
  autoRejoinEnabled: boolean;
  autoRejoinOnDisconnect: boolean;
  autoArrangeAfterRejoin: boolean;
  rejoinFallbackPublic: boolean;
  minimizeToTray: boolean;
  globalHotkeysEnabled: boolean;
  preferredMonitorIndex: number;
  launchDelayMs: number;
  lastPlaceId: string;
  lastJobId: string;
  lastPrivateServerLink: string;
  maxConcurrentAccounts: number;
  autoMinimizeEnabled: boolean;
  autoMinimizeDelaySecs: number;
  ramCleanupEnabled: boolean;
  ramCleanupIntervalMins: number;
  ramLimitMb: number;
  autoResizeEnabled: boolean;
  windowWidth: number;
  windowHeight: number;
}

export interface AppLockStatus {
  enabled: boolean;
  unlocked: boolean;
}

export interface PlaceInfo {
  placeId: string;
  universeId: number;
  name: string;
  creatorName: string;
  playing: number;
  maxPlayers: number;
  iconUrl: string | null;
}

export interface ResolvedShareLink {
  placeId: string;
  linkCode: string | null;
  accessCode: string | null;
}

export interface PublicServerItem {
  id: string;
  playing: number;
  maxPlayers: number;
  ping: number | null;
  fps: number | null;
}

export interface ServerListPage {
  servers: PublicServerItem[];
  nextPageCursor: string | null;
}

export interface MonitorInfo {
  index: number;
  name: string;
  isPrimary: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface RobloxInstanceInfo {
  pid: number;
  hwnd: number;
  title: string;
  memoryMb: number;
  uptimeSec: number;
  x: number;
  y: number;
  width: number;
  height: number;
  isMinimized: boolean;
  accountId: string | null;
  username: string | null;
  autoRejoin: boolean;
  relaunchCount: number;
  statusNote: string | null;
  waitingForNetwork: boolean;
}

export interface WatchdogSummary {
  guardedCount: number;
  waitingForNetworkCount: number;
  networkOffline: boolean;
  queuedUsernames: string[];
}

export interface LaunchProgressEvent {
  accountId: string;
  username: string;
  index: number;
  total: number;
  status: "launching" | "launched" | "error" | "cancelled";
  message: string;
}

export interface WatchdogEvent {
  accountId: string;
  username: string;
  placeId: string;
  status: "tagged" | "rejoining" | "rejoined" | "offline" | "error";
  message: string;
}

export interface LaunchRequest {
  accountIds: string[];
  placeId: string;
  jobId?: string | null;
  privateServerLink?: string | null;
  delayMs?: number | null;
  autoRejoin?: boolean | null;
  smartServer?: boolean | null;
  usePerAccountTargets?: boolean | null;
}

export interface QueueStartRequest {
  accountIds: string[];
  placeId: string;
  jobId?: string | null;
  privateServerLink?: string | null;
  maxConcurrent?: number | null;
  smartServer?: boolean | null;
  usePerAccountTargets?: boolean | null;
  autoRejoin?: boolean | null;
  delayMs?: number | null;
}

export interface QueueStatus {
  running: boolean;
  maxConcurrent: number;
  queuedAccountIds: string[];
  activeAccountIds: string[];
  launchedCount: number;
  skippedCount: number;
}

export interface MemoryTrimResult {
  trimmedCount: number;
  freedMb: number;
}

export interface AutoCloseStatus {
  active: boolean;
  remainingSec: number;
}

export interface BulkImportResult {
  added: number;
  updated: number;
  failed: number;
  errors: string[];
}

export interface BulkImportProgress {
  index: number;
  total: number;
  added: number;
  updated: number;
  failed: number;
}

export interface BackupImportSummary {
  accountsImported: number;
  presetsImported: number;
}

export interface DiscordRpcStatus {
  enabled: boolean;
  connected: boolean;
  state: "waiting" | "connected" | "error";
  message: string;
  detailsPreview: string;
  statePreview: string;
}

export interface RobloxInstallStatus {
  installed: boolean;
  updating: boolean;
  message: string;
}

export interface ReleaseUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  minVersion: string;
  hasUpdate: boolean;
  forceUpdate: boolean;
  releaseUrl: string;
  downloadUrl: string;
  checksumUrl: string;
  message: string;
}

export interface UpdateProgressEvent {
  stage: "downloading" | "verifying" | "installing" | "restarting" | "error";
  downloadedBytes: number;
  totalBytes: number | null;
  percent: number;
  message: string;
}

export type LogLevel = "info" | "success" | "warn" | "error";
export type LogCategory =
  | "launch"
  | "disconnect"
  | "rejoin"
  | "queue"
  | "memory"
  | "account"
  | "system";

export interface LogEntry {
  id: number;
  timestamp: string;
  level: LogLevel;
  category: LogCategory;
  username: string | null;
  placeId: string | null;
  message: string;
}
