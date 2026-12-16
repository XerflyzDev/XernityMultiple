import React, { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, AlertTriangle, Info, X } from "lucide-react";
import { api } from "./api";
import type {
  AccountPublic,
  AppLockStatus,
  AppSettings,
  AutoCloseStatus,
  BulkImportProgress,
  BulkImportResult,
  DiscordRpcStatus,
  GamePreset,
  LaunchProgressEvent,
  LogEntry,
  MonitorInfo,
  MultiRobloxStatus,
  PlaceInfo,
  QueueStatus,
  RecentPlace,
  RobloxInstallStatus,
  RobloxInstanceInfo,
  UpdateCheckResult,
  UpdateProgressEvent,
  WatchdogEvent,
  WatchdogSummary,
} from "./types";
import { Sidebar, type NavTab } from "./components/Sidebar";
import { AccountsView } from "./components/AccountsView";
import { InstancesView } from "./components/InstancesView";
import { ServersView } from "./components/ServersView";
import { LogsView } from "./components/LogsView";
import { SettingsView } from "./components/SettingsView";
import { LockScreen } from "./components/LockScreen";
import { UpdateModal } from "./components/UpdateModal";

interface ToastItem {
  id: number;
  message: string;
  tone: "info" | "success" | "error";
}

const DEFAULT_SETTINGS: AppSettings = {
  multiRobloxEnabled: true,
  autoCloseSingletonHandles: true,
  autoTagWindowTitle: true,
  autoRejoinEnabled: false,
  autoRejoinOnDisconnect: true,
  autoArrangeAfterRejoin: true,
  rejoinFallbackPublic: true,
  minimizeToTray: true,
  globalHotkeysEnabled: true,
  preferredMonitorIndex: 0,
  launchDelayMs: 4000,
  lastPlaceId: "",
  lastJobId: "",
  lastPrivateServerLink: "",
  maxConcurrentAccounts: 5,
  autoMinimizeEnabled: false,
  autoMinimizeDelaySecs: 60,
  ramCleanupEnabled: true,
  ramCleanupIntervalMins: 10,
  ramLimitMb: 0,
  autoResizeEnabled: false,
  windowWidth: 800,
  windowHeight: 450,
};

export const App: React.FC = () => {
  const [theme, setTheme] = useState<"dark" | "light">(() => {
    const saved = localStorage.getItem("xernity-theme");
    return saved === "light" ? "light" : "dark";
  });

  useEffect(() => {
    const root = document.documentElement;
    if (theme === "dark") {
      root.classList.add("dark");
      root.classList.remove("light");
    } else {
      root.classList.remove("dark");
      root.classList.add("light");
    }
    localStorage.setItem("xernity-theme", theme);
  }, [theme]);

  const [appLock, setAppLock] = useState<AppLockStatus>({ enabled: false, unlocked: false });
  const [bootLoaded, setBootLoaded] = useState(false);
  const [appVersion, setAppVersion] = useState("1.8.2");
  const [updatePolicy, setUpdatePolicy] = useState<UpdateCheckResult | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const [updateInstalling, setUpdateInstalling] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgressEvent | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const checkingUpdatesRef = useRef(false);
  const [robloxInstall, setRobloxInstall] = useState<RobloxInstallStatus | null>(null);
  const [checkingRobloxInstall, setCheckingRobloxInstall] = useState(false);

  const [activeTab, setActiveTab] = useState<NavTab>("accounts");
  const activeTabRef = useRef<NavTab>("accounts");
  const [activityLogs, setActivityLogs] = useState<LogEntry[]>([]);
  const [unreadAlerts, setUnreadAlerts] = useState(0);
  const [multiStatus, setMultiStatus] = useState<MultiRobloxStatus | null>(null);
  const [discordStatus, setDiscordStatus] = useState<DiscordRpcStatus | null>(null);
  const [accounts, setAccounts] = useState<AccountPublic[]>([]);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [presets, setPresets] = useState<GamePreset[]>([]);
  const [recentPlaces, setRecentPlaces] = useState<RecentPlace[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [instances, setInstances] = useState<RobloxInstanceInfo[]>([]);
  const [watchdogSummary, setWatchdogSummary] = useState<WatchdogSummary | null>(null);
  const [queueStatus, setQueueStatus] = useState<QueueStatus | null>(null);
  const [autoCloseStatus, setAutoCloseStatus] = useState<AutoCloseStatus | null>(null);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [selectedMonitor, setSelectedMonitor] = useState<number>(0);

  // Launcher fields
  const [placeId, setPlaceId] = useState("");
  const [jobId, setJobId] = useState("");
  const [privateServerLink, setPrivateServerLink] = useState("");
  const [launchDelayMs, setLaunchDelayMs] = useState(4000);
  const [autoRejoinLaunch, setAutoRejoinLaunch] = useState(false);
  const [smartServer, setSmartServer] = useState(false);
  const [usePerAccountTargets, setUsePerAccountTargets] = useState(false);
  const [maxConcurrent, setMaxConcurrent] = useState(5);
  const [placeInfo, setPlaceInfo] = useState<PlaceInfo | null>(null);
  const [loadingPlaceInfo, setLoadingPlaceInfo] = useState(false);
  const [resolvingShareLink, setResolvingShareLink] = useState(false);

  // Operational state
  const [refreshingAccounts, setRefreshingAccounts] = useState(false);
  const refreshingPresenceRef = useRef(false);
  const accountsCountRef = useRef(0);
  const [sweeping, setSweeping] = useState(false);
  const [launching, setLaunching] = useState(false);
  const [cancellingLaunch, setCancellingLaunch] = useState(false);
  const [queueBusy, setQueueBusy] = useState(false);
  const [trimmingMemory, setTrimmingMemory] = useState(false);
  const [resizingWindows, setResizingWindows] = useState(false);
  const [launchProgress, setLaunchProgress] = useState<LaunchProgressEvent | null>(null);
  const [launchErrors, setLaunchErrors] = useState<LaunchProgressEvent[]>([]);
  const [bulkProgress, setBulkProgress] = useState<BulkImportProgress | null>(null);
  const [loginWindowOpen, setLoginWindowOpen] = useState(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const toastCounter = useRef(0);

  const isUnlocked = bootLoaded && (!appLock.enabled || appLock.unlocked);

  useEffect(() => {
    accountsCountRef.current = accounts.length;
  }, [accounts.length]);

  useEffect(() => {
    activeTabRef.current = activeTab;
    if (activeTab === "logs") {
      setUnreadAlerts(0);
    }
  }, [activeTab]);

  const pushToast = useCallback(
    (message: string, tone: "info" | "success" | "error" = "info") => {
      const id = ++toastCounter.current;
      setToasts((prev) => [...prev.slice(-3), { id, message, tone }]);
      setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
      }, 4500);
    },
    []
  );

  const refreshInstances = useCallback(async () => {
    try {
      const [list, summary, rpcSt, qSt, acSt] = await Promise.all([
        api.listRobloxInstances(),
        api.getWatchdogSummary(),
        api.getDiscordRpcStatus(),
        api.getQueueStatus().catch(() => null),
        api.getAutoCloseStatus().catch(() => null),
      ]);
      setInstances(list);
      setWatchdogSummary(summary);
      setDiscordStatus(rpcSt);
      if (qSt) setQueueStatus(qSt);
      if (acSt) setAutoCloseStatus(acSt);
    } catch {
      // ignore polling errors
    }
  }, []);

  const checkRobloxInstall = useCallback(async () => {
    setCheckingRobloxInstall(true);
    try {
      const st = await api.checkRobloxInstall();
      setRobloxInstall(st);
    } catch {
      // ignore pre-flight check errors
    } finally {
      setCheckingRobloxInstall(false);
    }
  }, []);

  const refreshPresenceQuietly = useCallback(async () => {
    if (refreshingPresenceRef.current) return;
    refreshingPresenceRef.current = true;
    try {
      const updated = await api.refreshAccountsPresence();
      setAccounts(updated);
    } catch {
      // silently ignore transient background presence sync errors
    } finally {
      refreshingPresenceRef.current = false;
    }
  }, []);

  const hydrateData = useCallback(async () => {
    let loadedAccountsCount = 0;
    try {
      const [st, accs, prs, recents, sets, insts, wdSummary, mons, rpcSt, qSt, acSt, logs] =
        await Promise.all([
          api.getMultiRobloxStatus(),
          api.listAccounts(),
          api.listPresets(),
          api.listRecentPlaces(),
          api.getSettings(),
          api.listRobloxInstances(),
          api.getWatchdogSummary(),
          api.listMonitors(),
          api.getDiscordRpcStatus(),
          api.getQueueStatus().catch(() => null),
          api.getAutoCloseStatus().catch(() => null),
          api.listActivityLogs(300).catch(() => [] as LogEntry[]),
        ]);
      setMultiStatus(st);
      setDiscordStatus(rpcSt);
      setAccounts(accs);
      loadedAccountsCount = accs.length;
      setPresets(prs);
      setRecentPlaces(recents);
      setSettings(sets);
      setInstances(insts);
      setWatchdogSummary(wdSummary);
      setMonitors(mons);
      if (qSt) setQueueStatus(qSt);
      if (acSt) setAutoCloseStatus(acSt);
      setActivityLogs(logs);
      setSelectedMonitor(sets.preferredMonitorIndex ?? 0);
      setPlaceId(sets.lastPlaceId || "");
      setJobId(sets.lastJobId || "");
      setPrivateServerLink(sets.lastPrivateServerLink || "");
      setLaunchDelayMs(sets.launchDelayMs ?? 4000);
      setAutoRejoinLaunch(sets.autoRejoinEnabled ?? false);
      setMaxConcurrent(sets.maxConcurrentAccounts ?? 5);
    } catch (err) {
      pushToast(`Initialization failed: ${err}`, "error");
    }

    // Non-blocking Roblox installation pre-flight check & initial live presence fetch
    checkRobloxInstall();
    if (loadedAccountsCount > 0) {
      refreshPresenceQuietly();
    }
  }, [pushToast, checkRobloxInstall, refreshPresenceQuietly]);

  const handleCheckForUpdates = useCallback(
    async (manual = false) => {
      if (checkingUpdatesRef.current) return;
      checkingUpdatesRef.current = true;
      if (manual) setCheckingUpdates(true);
      try {
        const policy = await api.checkUpdatePolicy();
        setUpdatePolicy(policy);
        if (manual) {
          const fmtLatest = policy.latestVersion.startsWith("v")
            ? policy.latestVersion
            : `v${policy.latestVersion}`;
          const fmtCurrent = policy.currentVersion.startsWith("v")
            ? policy.currentVersion
            : `v${policy.currentVersion}`;
          if (policy.hasUpdate) {
            pushToast(`Update ${fmtLatest} available!`, "success");
            setUpdateError(null);
            setUpdateProgress(null);
            setUpdateModalOpen(true);
          } else {
            pushToast(`You are on the latest version (${fmtCurrent})`, "info");
          }
        }
      } catch (err) {
        if (manual) {
          pushToast(`Update check failed: ${err}`, "error");
        }
      } finally {
        checkingUpdatesRef.current = false;
        if (manual) setCheckingUpdates(false);
      }
    },
    [pushToast]
  );

  // Step 1: Verify lock status, version & update policy on startup
  useEffect(() => {
    let cancelled = false;

    // Non-blocking update policy check (offline-safe; immediately blocks if forceUpdate === true)
    handleCheckForUpdates(false);

    (async () => {
      try {
        const [lockSt, ver] = await Promise.all([
          api.getAppLockStatus(),
          api.getAppVersion().catch(() => "1.8.2"),
        ]);
        if (cancelled) return;
        setAppLock(lockSt);
        setAppVersion(ver);
      } catch (err) {
        if (!cancelled) {
          pushToast(`Startup check failed: ${err}`, "error");
        }
      } finally {
        if (!cancelled) {
          setBootLoaded(true);
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [pushToast, handleCheckForUpdates]);

  // Periodically check for app updates every 15 minutes while online & unlocked
  useEffect(() => {
    if (!isUnlocked) return;
    const timer = setInterval(() => {
      if (typeof navigator !== "undefined" && !navigator.onLine) return;
      handleCheckForUpdates(false);
    }, 15 * 60 * 1000);
    return () => clearInterval(timer);
  }, [isUnlocked, handleCheckForUpdates]);

  // Always-active listener for self-updater progress (works even when locked or force-updated)
  useEffect(() => {
    let disposed = false;
    let unsub: (() => void) | null = null;
    listen<UpdateProgressEvent>("update-progress", (evt) => {
      const payload = evt.payload;
      setUpdateProgress(payload);
      if (payload.stage === "error") {
        setUpdateError(payload.message);
        setUpdateInstalling(false);
      }
    })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unsub = fn;
        }
      })
      .catch(() => {
        // ignore if not in Tauri runtime
      });
    return () => {
      disposed = true;
      if (unsub) unsub();
    };
  }, []);

  // Step 2: Hydrate all application data ONLY once unlocked
  useEffect(() => {
    if (!isUnlocked) return;
    hydrateData();
  }, [isUnlocked, hydrateData]);

  // Periodically refresh live Roblox presence every 60s while unlocked
  useEffect(() => {
    if (!isUnlocked) return;
    const timer = setInterval(() => {
      if (accountsCountRef.current === 0) return;
      if (typeof navigator !== "undefined" && !navigator.onLine) return;
      refreshPresenceQuietly();
    }, 60 * 1000);
    return () => clearInterval(timer);
  }, [isUnlocked, refreshPresenceQuietly]);

  // Poll running Roblox instances every 2s ONLY while unlocked and window is visible
  useEffect(() => {
    if (!isUnlocked) return;
    const timer = setInterval(() => {
      if (document.hidden) return;
      refreshInstances();
    }, 2000);
    const onVisibilityChange = () => {
      if (!document.hidden) {
        refreshInstances();
      }
    };
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [isUnlocked, refreshInstances]);

  // Tauri event subscriptions (active only while unlocked)
  useEffect(() => {
    if (!isUnlocked) return;
    let disposed = false;
    const unsubs: (() => void)[] = [];
    const register = async <T,>(
      event: string,
      handler: (evt: { payload: T }) => void
    ) => {
      const unsub = await listen<T>(event, handler);
      if (disposed) {
        unsub();
      } else {
        unsubs.push(unsub);
      }
    };

    (async () => {
      try {
        await register<LaunchProgressEvent>("launch-progress", (evt) => {
          const payload = evt.payload;
          setLaunchProgress(payload);
          if (payload.status === "error") {
            setLaunchErrors((prev) => {
              const key = `${payload.accountId}:${payload.index}`;
              if (prev.some((e) => `${e.accountId}:${e.index}` === key)) {
                return prev;
              }
              return [...prev, payload];
            });
          }
        });
        await register<BulkImportProgress>("bulk-import-progress", (evt) => {
          setBulkProgress(evt.payload);
        });
        await register<WatchdogEvent>("watchdog-event", (evt) => {
          const w = evt.payload;
          if (w.status === "rejoining") {
            pushToast(w.message, "info");
            refreshInstances();
          } else if (w.status === "rejoined") {
            pushToast(w.message, "success");
            refreshInstances();
          } else if (w.status === "offline") {
            pushToast(w.message, "error");
            refreshInstances();
          } else if (w.status === "error") {
            pushToast(w.message, "error");
            refreshInstances();
          } else if (w.status === "tagged") {
            refreshInstances();
          }
        });
        await register<{ action: string; message: string }>("hotkey-triggered", (evt) => {
          pushToast(evt.payload.message, "info");
          refreshInstances();
        });
        await register<AccountPublic>("login-captured", (evt) => {
          setLoginWindowOpen(false);
          const captured = evt.payload;
          setAccounts((prev) => {
            const exists = prev.some((a) => a.id === captured.id);
            return exists
              ? prev.map((a) => (a.id === captured.id ? captured : a))
              : [...prev, captured];
          });
          pushToast(`Signed in and added @${captured.username}`, "success");
        });
        await register("login-window-closed", () => {
          setLoginWindowOpen(false);
        });
        await register<{ message: string }>("login-error", (evt) => {
          setLoginWindowOpen(false);
          pushToast(evt.payload.message, "error");
        });
        await register<RecentPlace[]>("recent-places-updated", (evt) => {
          setRecentPlaces(evt.payload);
        });
        await register<QueueStatus>("queue-status", (evt) => {
          setQueueStatus(evt.payload);
        });
        await register<AccountPublic[]>("accounts-updated", (evt) => {
          setAccounts(evt.payload);
        });
        await register<LogEntry>("activity-log", (evt) => {
          const entry = evt.payload;
          setActivityLogs((prev) => [
            entry,
            ...prev.filter((item) => item.id !== entry.id),
          ].slice(0, 500));
          if (
            (entry.level === "warn" || entry.level === "error") &&
            activeTabRef.current !== "logs"
          ) {
            setUnreadAlerts((c) => c + 1);
          }
        });
      } catch {
        // ignore if not in Tauri runtime
      }
    })();

    return () => {
      disposed = true;
      unsubs.forEach((u) => u());
    };
  }, [isUnlocked, pushToast, refreshInstances]);

  // Smooth 1s countdown tick for Auto-Close timer between backend polls
  useEffect(() => {
    if (!isUnlocked || !autoCloseStatus?.active) return;
    const tick = setInterval(() => {
      setAutoCloseStatus((prev) => {
        if (!prev || !prev.active) return prev;
        if (prev.remainingSec <= 1) {
          return { active: false, remainingSec: 0 };
        }
        return { ...prev, remainingSec: prev.remainingSec - 1 };
      });
    }, 1000);
    return () => clearInterval(tick);
  }, [isUnlocked, autoCloseStatus?.active]);

  // Handlers
  const handleUnlock = async (password: string) => {
    await api.unlockApp(password);
    setAppLock((prev) => ({ ...prev, unlocked: true }));
  };

  const handleLockNow = async () => {
    try {
      await api.lockAppNow();
      setAppLock((prev) => ({ ...prev, unlocked: false }));
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleConfigureAppLock = async (
    enable: boolean,
    currentPassword?: string,
    newPassword?: string
  ) => {
    try {
      const next = await api.configureAppLock(enable, currentPassword, newPassword);
      setAppLock(next);
      pushToast(
        next.enabled ? "Master Password enabled & saved" : "App Lock disabled",
        "success"
      );
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleToggleMulti = async (enabled: boolean) => {
    try {
      const st = await api.toggleMultiRoblox(enabled);
      setMultiStatus(st);
      setSettings((s) => ({ ...s, multiRobloxEnabled: enabled }));
      if (!enabled) {
        pushToast("Multi-Roblox disabled", "info");
      } else if (st.eventHeld) {
        pushToast("Multi-Roblox enabled", "success");
      } else {
        pushToast(st.message, "error");
      }
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleSweepHandles = async () => {
    setSweeping(true);
    try {
      const closed = await api.sweepSingletonHandles();
      const st = await api.getMultiRobloxStatus();
      setMultiStatus(st);
      pushToast(
        closed > 0
          ? `Closed ${closed} singleton handle(s) on active Roblox clients.`
          : st.enabled && !st.eventHeld
          ? st.message
          : "No active singleton handles found to close.",
        closed > 0 ? "success" : st.enabled && !st.eventHeld ? "error" : "info"
      );
    } catch (err) {
      pushToast(String(err), "error");
    } finally {
      setSweeping(false);
    }
  };

  const handleOpenBrowserLogin = async (group: string) => {
    try {
      setLoginWindowOpen(true);
      await api.openBrowserLogin(group);
      pushToast("Sign in to Roblox inside the popup window to import automatically.", "info");
    } catch (err) {
      setLoginWindowOpen(false);
      pushToast(String(err), "error");
    }
  };

  const handleAddCookie = async (cookie: string, group: string, notes: string) => {
    try {
      const added = await api.addAccountByCookie(cookie, group, notes);
      setAccounts((prev) => {
        const exists = prev.some((a) => a.id === added.id);
        return exists
          ? prev.map((a) => (a.id === added.id ? added : a))
          : [...prev, added];
      });
      pushToast(`Verified and saved @${added.username}`, "success");
    } catch (err) {
      pushToast(String(err), "error");
      throw err;
    }
  };

  const handleBulkImport = async (
    rawText: string,
    group: string
  ): Promise<BulkImportResult> => {
    setBulkProgress(null);
    try {
      const res = await api.bulkImportCookies(rawText, group);
      const refreshed = await api.listAccounts();
      setAccounts(refreshed);
      pushToast(
        `Bulk import done: +${res.added} added, ${res.updated} updated, ${res.failed} failed.`,
        res.failed === 0 ? "success" : "info"
      );
      return res;
    } catch (err) {
      pushToast(String(err), "error");
      throw err;
    } finally {
      setBulkProgress(null);
    }
  };

  const handleExportBackup = async (password: string) => {
    try {
      const vaultJson = await api.exportEncryptedBackup(password);
      const blob = new Blob([vaultJson], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      const dateStr = new Date().toISOString().slice(0, 10);
      a.href = url;
      a.download = `xernity-backup-${dateStr}.xvault`;
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
      pushToast("Encrypted .xvault backup downloaded", "success");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleImportBackup = async (vaultJson: string, password: string) => {
    try {
      const summary = await api.importEncryptedBackup(vaultJson, password);
      const [accs, prs] = await Promise.all([api.listAccounts(), api.listPresets()]);
      setAccounts(accs);
      setPresets(prs);
      pushToast(
        `Restored ${summary.accountsImported} account(s) and ${summary.presetsImported} preset(s).`,
        "success"
      );
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleUpdateMeta = async (
    id: string,
    group: string,
    notes: string,
    assignedPlaceId?: string | null,
    assignedJobId?: string | null,
    assignedPrivateServerLink?: string | null
  ) => {
    try {
      const updated = await api.updateAccountMeta(
        id,
        group,
        notes,
        assignedPlaceId,
        assignedJobId,
        assignedPrivateServerLink
      );
      setAccounts((prev) => prev.map((a) => (a.id === id ? updated : a)));
      pushToast(`Updated @${updated.username}`, "success");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleSetAccountFinished = async (id: string, finished: boolean) => {
    try {
      const updated = await api.setAccountFinished(id, finished);
      setAccounts((prev) => prev.map((a) => (a.id === id ? updated : a)));
      pushToast(
        finished
          ? `Marked @${updated.username} as Finished`
          : `Unmarked @${updated.username} as Finished`,
        "info"
      );
      refreshInstances();
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleRemoveAccount = async (id: string) => {
    try {
      await api.removeAccount(id);
      setAccounts((prev) => prev.filter((a) => a.id !== id));
      setSelectedIds((prev) => {
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
      pushToast("Account removed", "info");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleRefreshAccounts = async () => {
    setRefreshingAccounts(true);
    try {
      const updated = await api.refreshAccountsStatus();
      setAccounts(updated);
      pushToast("Account cookies and live presence refreshed", "success");
    } catch (err) {
      pushToast(String(err), "error");
    } finally {
      setRefreshingAccounts(false);
    }
  };

  const handleLookupPlace = async (overridePlace?: string) => {
    const query = (overridePlace ?? placeId).trim();
    if (!query) return;
    setLoadingPlaceInfo(true);
    try {
      const info = await api.fetchPlaceInfo(query);
      setPlaceInfo(info);
      api
        .listRecentPlaces()
        .then(setRecentPlaces)
        .catch(() => {
          // ignore secondary refresh errors
        });
    } catch (err) {
      setPlaceInfo(null);
      pushToast(String(err), "error");
    } finally {
      setLoadingPlaceInfo(false);
    }
  };

  const handleSelectRecentPlace = (rp: RecentPlace) => {
    setPlaceId(rp.placeId);
    setJobId(rp.lastJobId || "");
    setPrivateServerLink(rp.lastPrivateServerLink || "");
    const isGenericName = rp.name === `Place ${rp.placeId}`;
    if (!isGenericName && rp.name.trim()) {
      setPlaceInfo({
        placeId: rp.placeId,
        universeId: 0,
        name: rp.name,
        creatorName: "",
        playing: 0,
        maxPlayers: 0,
        iconUrl: rp.iconUrl,
      });
    } else {
      handleLookupPlace(rp.placeId);
    }
    pushToast(`Selected ${rp.name}`, "info");
  };

  const handleTogglePinRecentPlace = async (targetPlaceId: string) => {
    try {
      const next = await api.togglePinRecentPlace(targetPlaceId);
      setRecentPlaces(next);
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleRemoveRecentPlace = async (targetPlaceId: string) => {
    try {
      const next = await api.removeRecentPlace(targetPlaceId);
      setRecentPlaces(next);
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleClearRecentPlaces = async () => {
    try {
      const next = await api.clearRecentPlaces();
      setRecentPlaces(next);
      pushToast("Cleared unpinned recent maps", "info");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleResolveShareLink = async (url: string) => {
    setResolvingShareLink(true);
    try {
      const resolved = await api.resolveShareLink(url);
      setPlaceId(resolved.placeId);
      const code = resolved.linkCode || resolved.accessCode || "";
      if (code) {
        setPrivateServerLink(
          `https://www.roblox.com/games/${resolved.placeId}?privateServerLinkCode=${code}`
        );
      }
      handleLookupPlace(resolved.placeId);
      pushToast(`Resolved share link → Place ${resolved.placeId}`, "success");
    } catch (err) {
      pushToast(String(err), "error");
    } finally {
      setResolvingShareLink(false);
    }
  };

  const handleLaunch = async (
    overrideAccountIds?: string[],
    overridePlace?: string,
    overrideJob?: string
  ) => {
    const ids = overrideAccountIds ?? Array.from(selectedIds);
    if (ids.length === 0) {
      pushToast("Select at least one account first.", "error");
      return;
    }
    const targetPlace = (overridePlace ?? placeId).trim();
    const targetPriv = overridePlace ? "" : privateServerLink.trim();
    const targetJob = (overrideJob ?? jobId).trim();
    const usePerAccount = !overridePlace && usePerAccountTargets;
    const hasAssignedTarget =
      usePerAccount &&
      ids.some((id) => {
        const a = accounts.find((acc) => acc.id === id);
        return Boolean(
          a?.assignedPlaceId?.trim() || a?.assignedPrivateServerLink?.trim()
        );
      });

    if (!targetPlace && !targetPriv && !hasAssignedTarget) {
      pushToast(
        "Enter a Place ID, Roblox game URL, Private Server link, or assign per-account maps.",
        "error"
      );
      return;
    }

    setLaunching(true);
    setCancellingLaunch(false);
    setLaunchProgress(null);
    setLaunchErrors([]);
    try {
      const res = await api.launchAccounts({
        accountIds: ids,
        placeId: targetPlace,
        jobId: targetJob || null,
        privateServerLink: targetPriv || null,
        delayMs: launchDelayMs,
        autoRejoin: autoRejoinLaunch,
        smartServer: !overrideJob ? smartServer : false,
        usePerAccountTargets: usePerAccount,
      });
      const okCount = res.filter((r) => r.status === "launched").length;
      const errEvents = res.filter((r) => r.status === "error");
      const cancelledCount = res.filter((r) => r.status === "cancelled").length;
      if (errEvents.length > 0) {
        setLaunchErrors(errEvents);
      }
      if (cancelledCount > 0) {
        pushToast(
          `Batch launch cancelled: ${okCount} launched, ${cancelledCount} cancelled${
            errEvents.length > 0 ? `, ${errEvents.length} failed` : ""
          }.`,
          errEvents.length > 0 ? "error" : "info"
        );
      } else if (errEvents.length === 0) {
        pushToast(`Launched ${okCount} Roblox client(s) successfully.`, "success");
      } else {
        pushToast(
          `Launched ${okCount}, failed ${errEvents.length}. Check the error summary below for details.`,
          "error"
        );
      }
      refreshInstances();
    } catch (err) {
      pushToast(String(err), "error");
    } finally {
      setLaunching(false);
      setCancellingLaunch(false);
    }
  };

  const handleCancelLaunch = async () => {
    setCancellingLaunch(true);
    try {
      await api.cancelBatchLaunch();
      pushToast("Cancelling remaining batch launches...", "info");
    } catch (err) {
      pushToast(String(err), "error");
      setCancellingLaunch(false);
    }
  };

  const handleStartQueue = async () => {
    const ids = Array.from(selectedIds);
    if (ids.length === 0) {
      pushToast("Select at least one account to queue.", "error");
      return;
    }
    const targetPlace = placeId.trim();
    const targetPriv = privateServerLink.trim();
    const targetJob = jobId.trim();
    const hasAssignedTarget =
      usePerAccountTargets &&
      ids.some((id) => {
        const a = accounts.find((acc) => acc.id === id);
        return Boolean(
          a?.assignedPlaceId?.trim() || a?.assignedPrivateServerLink?.trim()
        );
      });
    if (!targetPlace && !targetPriv && !hasAssignedTarget) {
      pushToast(
        "Enter a Place ID / Private Server link or assign per-account maps first.",
        "error"
      );
      return;
    }

    setQueueBusy(true);
    try {
      const st = await api.startQueue({
        accountIds: ids,
        placeId: targetPlace,
        jobId: targetJob || null,
        privateServerLink: targetPriv || null,
        maxConcurrent,
        smartServer,
        usePerAccountTargets,
        autoRejoin: autoRejoinLaunch,
        delayMs: launchDelayMs,
      });
      setQueueStatus(st);
      pushToast(
        `Queue Runner started (max ${st.maxConcurrent} concurrent · ${st.queuedAccountIds.length} queued).`,
        "success"
      );
      refreshInstances();
    } catch (err) {
      pushToast(String(err), "error");
    } finally {
      setQueueBusy(false);
    }
  };

  const handleStopQueue = async () => {
    setQueueBusy(true);
    try {
      const st = await api.stopQueue();
      setQueueStatus(st);
      pushToast("Queue Runner stopped.", "info");
    } catch (err) {
      pushToast(String(err), "error");
    } finally {
      setQueueBusy(false);
    }
  };

  const handleTrimMemory = async () => {
    setTrimmingMemory(true);
    try {
      const res = await api.trimRobloxMemory();
      if (res.trimmedCount === 0) {
        pushToast("No active Roblox clients found to clean.", "info");
      } else {
        pushToast(
          `Cleaned RAM across ${res.trimmedCount} client(s) — freed ${res.freedMb.toFixed(1)} MB.`,
          "success"
        );
      }
      refreshInstances();
    } catch (err) {
      pushToast(String(err), "error");
    } finally {
      setTrimmingMemory(false);
    }
  };

  const handleResizeWindows = async (width: number, height: number) => {
    setResizingWindows(true);
    try {
      const count = await api.resizeRobloxWindows(width, height);
      pushToast(`Resized ${count} Roblox window(s) to ${width}×${height}.`, "success");
      refreshInstances();
    } catch (err) {
      pushToast(String(err), "error");
    } finally {
      setResizingWindows(false);
    }
  };

  const handleSetAutoCloseTimer = async (minutes: number) => {
    try {
      const st = await api.setAutoCloseTimer(minutes);
      setAutoCloseStatus(st);
      if (st.active) {
        const label = minutes >= 60 ? `${minutes / 60}h` : `${minutes}m`;
        pushToast(`Auto-Close Timer armed for ${label}.`, "success");
      } else {
        pushToast("Auto-Close Timer disabled.", "info");
      }
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleOpenUpdateUrl = async (url: string) => {
    try {
      await api.openExternalUrl(url);
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleInstallUpdate = async () => {
    if (!updatePolicy || updateInstalling) return;
    setUpdateInstalling(true);
    setUpdateError(null);
    setUpdateProgress({
      stage: "verifying",
      downloadedBytes: 0,
      totalBytes: null,
      percent: 0,
      message: "Preparing verified update...",
    });
    try {
      await api.installAppUpdate(updatePolicy.downloadUrl, updatePolicy.checksumUrl);
    } catch (err) {
      setUpdateError(String(err));
      setUpdateInstalling(false);
    }
  };

  const handleSavePreset = async (name: string) => {
    try {
      const p = await api.savePreset({
        name,
        placeId: placeId.trim(),
        jobId: jobId.trim() || null,
        privateServerLink: privateServerLink.trim() || null,
        iconUrl: placeInfo?.iconUrl || null,
      });
      setPresets((prev) => [...prev, p]);
      pushToast(`Saved preset "${p.name}"`, "success");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleApplyPreset = (p: GamePreset) => {
    setPlaceId(p.placeId);
    setJobId(p.jobId || "");
    setPrivateServerLink(p.privateServerLink || "");
    setActiveTab("accounts");
    handleLookupPlace(p.placeId);
    pushToast(`Loaded preset "${p.name}"`, "info");
  };

  const handleRemovePreset = async (id: string) => {
    try {
      await api.removePreset(id);
      setPresets((prev) => prev.filter((p) => p.id !== id));
      pushToast("Preset deleted", "info");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleArrangeWindows = async (
    mode: string,
    customCols?: number,
    monitorIndex?: number
  ) => {
    try {
      const count = await api.arrangeRobloxWindows(
        mode,
        customCols,
        monitorIndex ?? selectedMonitor
      );
      pushToast(`Arranged ${count} Roblox window(s).`, "success");
      refreshInstances();
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleToggleAutoRejoinInstance = async (pid: number, enabled: boolean) => {
    try {
      await api.setInstanceAutoRejoin(pid, enabled);
      pushToast(
        enabled ? `Auto-Rejoin enabled for PID ${pid}` : `Auto-Rejoin disabled for PID ${pid}`,
        enabled ? "success" : "info"
      );
      refreshInstances();
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleSaveSettings = async (next: AppSettings) => {
    try {
      const saved = await api.saveSettings(next);
      setSettings(saved);
      setLaunchDelayMs(saved.launchDelayMs);
      setAutoRejoinLaunch(saved.autoRejoinEnabled);
      setSelectedMonitor(saved.preferredMonitorIndex);
      setMaxConcurrent(saved.maxConcurrentAccounts ?? 5);
      const st = await api.getMultiRobloxStatus();
      setMultiStatus(st);
      pushToast("Settings updated", "success");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleReconnectDiscordRpc = async () => {
    try {
      const st = await api.reconnectDiscordRpc();
      setDiscordStatus(st);
      pushToast("Triggered Discord RPC reconnect", "info");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleExportLogs = async () => {
    try {
      const text = await api.exportActivityLogs();
      const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      const dateStr = new Date().toISOString().slice(0, 10);
      a.href = url;
      a.download = `xernity-logs-${dateStr}.txt`;
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
      pushToast(`Exported xernity-logs-${dateStr}.txt`, "success");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  const handleClearLogs = async () => {
    try {
      await api.clearActivityLogs();
      setActivityLogs([]);
      setUnreadAlerts(0);
      pushToast("Activity logs cleared", "info");
    } catch (err) {
      pushToast(String(err), "error");
    }
  };

  if (!bootLoaded) {
    return <div className="h-screen w-screen bg-background" />;
  }

  if (updatePolicy?.forceUpdate) {
    return (
      <UpdateModal
        updateInfo={updatePolicy}
        forced={true}
        progress={updateProgress}
        installing={updateInstalling}
        error={updateError}
        onInstallNow={handleInstallUpdate}
        onOpenGitHub={() => handleOpenUpdateUrl(updatePolicy.releaseUrl)}
      />
    );
  }

  if (appLock.enabled && !appLock.unlocked) {
    return <LockScreen onUnlock={handleUnlock} />;
  }

  const totalMemoryMb = instances.reduce((sum, i) => sum + i.memoryMb, 0);
  const rejoinCount =
    watchdogSummary?.guardedCount ?? instances.filter((i) => i.autoRejoin).length;

  return (
    <div className="h-screen w-screen flex bg-background text-foreground overflow-hidden">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        appVersion={appVersion}
        updateInfo={updatePolicy}
        checkingUpdates={checkingUpdates}
        onCheckForUpdates={() => handleCheckForUpdates(true)}
        onOpenUpdateModal={() => {
          setUpdateError(null);
          setUpdateProgress(null);
          setUpdateModalOpen(true);
        }}
        multiStatus={multiStatus}
        onToggleMulti={handleToggleMulti}
        onSweepHandles={handleSweepHandles}
        accountCount={accounts.length}
        selectedCount={selectedIds.size}
        instanceCount={instances.length}
        alertCount={unreadAlerts}
        rejoinCount={rejoinCount}
        watchdogSummary={watchdogSummary}
        queueStatus={queueStatus}
        autoCloseStatus={autoCloseStatus}
        totalMemoryMb={totalMemoryMb}
        sweeping={sweeping}
        appLockEnabled={appLock.enabled}
        onLockNow={handleLockNow}
        discordStatus={discordStatus}
        theme={theme}
        onToggleTheme={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
      />

      <main className="flex-1 min-w-0 h-full flex flex-col bg-background">
        {activeTab === "accounts" && (
          <AccountsView
            accounts={accounts}
            instances={instances}
            robloxInstall={robloxInstall}
            checkingRobloxInstall={checkingRobloxInstall}
            onCheckRobloxInstall={checkRobloxInstall}
            selectedIds={selectedIds}
            onToggleSelect={(id) =>
              setSelectedIds((prev) => {
                const next = new Set(prev);
                if (next.has(id)) next.delete(id);
                else next.add(id);
                return next;
              })
            }
            onSelectAll={(ids) => setSelectedIds(new Set(ids))}
            onClearSelection={() => setSelectedIds(new Set())}
            onOpenBrowserLogin={handleOpenBrowserLogin}
            onAddCookie={handleAddCookie}
            onBulkImport={handleBulkImport}
            bulkProgress={bulkProgress}
            onUpdateMeta={handleUpdateMeta}
            onSetAccountFinished={handleSetAccountFinished}
            onRemoveAccount={handleRemoveAccount}
            onRefreshStatus={handleRefreshAccounts}
            refreshing={refreshingAccounts}
            placeId={placeId}
            onPlaceIdChange={setPlaceId}
            jobId={jobId}
            onJobIdChange={setJobId}
            privateServerLink={privateServerLink}
            onPrivateServerLinkChange={setPrivateServerLink}
            onResolveShareLink={handleResolveShareLink}
            resolvingShareLink={resolvingShareLink}
            launchDelayMs={launchDelayMs}
            onLaunchDelayChange={setLaunchDelayMs}
            autoRejoinLaunch={autoRejoinLaunch}
            onAutoRejoinLaunchChange={setAutoRejoinLaunch}
            smartServer={smartServer}
            onSmartServerChange={setSmartServer}
            usePerAccountTargets={usePerAccountTargets}
            onUsePerAccountTargetsChange={setUsePerAccountTargets}
            maxConcurrent={maxConcurrent}
            onMaxConcurrentChange={setMaxConcurrent}
            queueStatus={queueStatus}
            queueBusy={queueBusy}
            onStartQueue={handleStartQueue}
            onStopQueue={handleStopQueue}
            placeInfo={placeInfo}
            loadingPlaceInfo={loadingPlaceInfo}
            onLookupPlace={() => handleLookupPlace()}
            presets={presets}
            onApplyPreset={handleApplyPreset}
            onSaveCurrentPreset={handleSavePreset}
            recentPlaces={recentPlaces}
            onSelectRecentPlace={handleSelectRecentPlace}
            onTogglePinRecentPlace={handleTogglePinRecentPlace}
            onRemoveRecentPlace={handleRemoveRecentPlace}
            onClearRecentPlaces={handleClearRecentPlaces}
            launching={launching}
            cancellingLaunch={cancellingLaunch}
            launchProgress={launchProgress}
            launchErrors={launchErrors}
            onDismissLaunchErrors={() => setLaunchErrors([])}
            onCancelLaunch={handleCancelLaunch}
            onLaunchSelected={(override) => handleLaunch(override)}
            loginWindowOpen={loginWindowOpen}
          />
        )}

        {activeTab === "instances" && (
          <InstancesView
            instances={instances}
            watchdogSummary={watchdogSummary}
            autoCloseStatus={autoCloseStatus}
            monitors={monitors}
            selectedMonitor={selectedMonitor}
            onSelectMonitor={setSelectedMonitor}
            onRefresh={async () => {
              refreshInstances();
              try {
                setMonitors(await api.listMonitors());
              } catch {
                // ignore
              }
            }}
            onArrange={handleArrangeWindows}
            onToggleAutoRejoin={handleToggleAutoRejoinInstance}
            onFocus={async (hwnd) => {
              try {
                await api.focusRobloxWindow(hwnd);
              } catch (e) {
                pushToast(String(e), "error");
              }
            }}
            onMinimize={async (hwnd) => {
              await api.minimizeRobloxWindow(hwnd);
              refreshInstances();
            }}
            onRename={async (hwnd, title) => {
              try {
                await api.renameRobloxWindow(hwnd, title);
                refreshInstances();
              } catch (e) {
                pushToast(String(e), "error");
              }
            }}
            onCloseOne={async (pid) => {
              try {
                await api.closeRobloxInstance(pid);
                pushToast(`Terminated PID ${pid}`, "info");
                refreshInstances();
                api.listAccounts().then(setAccounts).catch(() => {});
              } catch (e) {
                pushToast(String(e), "error");
              }
            }}
            onMinimizeAll={async () => {
              const n = await api.minimizeAllRobloxInstances();
              pushToast(`Minimized ${n} window(s)`, "info");
              refreshInstances();
            }}
            onCloseAll={async () => {
              const n = await api.closeAllRobloxInstances();
              pushToast(`Terminated ${n} Roblox process(es)`, "info");
              refreshInstances();
              api.listAccounts().then(setAccounts).catch(() => {});
            }}
            onTrimMemory={handleTrimMemory}
            trimmingMemory={trimmingMemory}
            onResizeWindows={handleResizeWindows}
            resizingWindows={resizingWindows}
            onSetAutoCloseTimer={handleSetAutoCloseTimer}
          />
        )}

        {activeTab === "servers" && (
          <ServersView
            currentPlaceId={placeId}
            selectedCount={selectedIds.size}
            presets={presets}
            recentPlaces={recentPlaces}
            onSelectServerJob={(pid, jid) => {
              setPlaceId(pid);
              setJobId(jid);
              setPrivateServerLink("");
              setActiveTab("accounts");
              pushToast("Server Job ID applied to launcher", "success");
            }}
            onLaunchServerJob={(pid, jid) => {
              setPlaceId(pid);
              setJobId(jid);
              setPrivateServerLink("");
              setActiveTab("accounts");
              handleLaunch(undefined, pid, jid);
            }}
            onApplyPreset={handleApplyPreset}
            onRemovePreset={handleRemovePreset}
            onToast={pushToast}
          />
        )}

        {activeTab === "logs" && (
          <LogsView
            logs={activityLogs}
            onExport={handleExportLogs}
            onClear={handleClearLogs}
          />
        )}

        {activeTab === "settings" && (
          <SettingsView
            settings={settings}
            monitors={monitors}
            appLock={appLock}
            discordStatus={discordStatus}
            appVersion={appVersion}
            updateInfo={updatePolicy}
            checkingUpdates={checkingUpdates}
            onCheckForUpdates={() => handleCheckForUpdates(true)}
            onOpenUpdateModal={() => {
              setUpdateError(null);
              setUpdateProgress(null);
              setUpdateModalOpen(true);
            }}
            onSave={handleSaveSettings}
            onReconnectDiscordRpc={handleReconnectDiscordRpc}
            onConfigureAppLock={handleConfigureAppLock}
            onExportBackup={handleExportBackup}
            onImportBackup={handleImportBackup}
          />
        )}
      </main>

      {/* Optional 1-Click Self-Updater Modal */}
      {updateModalOpen && updatePolicy && (
        <UpdateModal
          updateInfo={updatePolicy}
          forced={false}
          progress={updateProgress}
          installing={updateInstalling}
          error={updateError}
          onInstallNow={handleInstallUpdate}
          onOpenGitHub={() => handleOpenUpdateUrl(updatePolicy.releaseUrl)}
          onClose={() => setUpdateModalOpen(false)}
        />
      )}

      {/* Toast Stack */}
      <div className="fixed top-3.5 right-4 z-50 flex flex-col gap-2 max-w-sm pointer-events-none">
        {toasts.map((t) => (
          <div
            key={t.id}
            className={`pointer-events-auto flex items-start gap-2.5 px-3.5 py-2.5 rounded-lg border text-[12.5px] shadow-xl ${
              t.tone === "error"
                ? "bg-card border-destructive/50 text-destructive"
                : "bg-card border-border text-foreground"
            }`}
          >
            {t.tone === "success" && (
              <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0 mt-0.5" />
            )}
            {t.tone === "error" && (
              <AlertTriangle className="w-4 h-4 text-destructive shrink-0 mt-0.5" />
            )}
            {t.tone === "info" && (
              <Info className="w-4 h-4 text-muted-foreground shrink-0 mt-0.5" />
            )}
            <span className="flex-1 leading-snug">{t.message}</span>
            <button
              type="button"
              onClick={() => setToasts((prev) => prev.filter((x) => x.id !== t.id))}
              className="text-muted-foreground hover:text-foreground shrink-0"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        ))}
      </div>
    </div>
  );
};

export default App;
