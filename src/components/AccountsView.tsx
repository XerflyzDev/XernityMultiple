import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Globe,
  KeyRound,
  RefreshCw,
  Play,
  Search,
  Trash2,
  Pencil,
  CheckSquare,
  Square,
  BookmarkPlus,
  Loader2,
  X,
  CheckCircle2,
  AlertTriangle,
  Link2,
  Hash,
  Clock,
  FileUp,
  RotateCcw,
  Sparkles,
  Ban,
  History,
  Star,
  ChevronDown,
  Gamepad2,
  Zap,
  MapPin,
  ListOrdered,
  StopCircle,
  Copy,
} from "lucide-react";
import type {
  AccountPublic,
  BulkImportProgress,
  BulkImportResult,
  GamePreset,
  LaunchProgressEvent,
  PlaceInfo,
  QueueStatus,
  RecentPlace,
  RobloxInstallStatus,
  RobloxInstanceInfo,
} from "../types";

interface AccountsViewProps {
  accounts: AccountPublic[];
  instances: RobloxInstanceInfo[];
  robloxInstall: RobloxInstallStatus | null;
  checkingRobloxInstall: boolean;
  onCheckRobloxInstall: () => Promise<void>;
  selectedIds: Set<string>;
  onToggleSelect: (id: string) => void;
  onSelectAll: (ids: string[]) => void;
  onClearSelection: () => void;
  onOpenBrowserLogin: (group: string) => void;
  onAddCookie: (cookie: string, group: string, notes: string) => Promise<void>;
  onBulkImport: (rawText: string, group: string) => Promise<BulkImportResult>;
  bulkProgress: BulkImportProgress | null;
  onUpdateMeta: (
    id: string,
    group: string,
    notes: string,
    assignedPlaceId?: string | null,
    assignedJobId?: string | null,
    assignedPrivateServerLink?: string | null
  ) => Promise<void>;
  onSetAccountFinished: (id: string, finished: boolean) => Promise<void>;
  onRemoveAccount: (id: string) => Promise<void>;
  onRefreshStatus: () => Promise<void>;
  refreshing: boolean;
  // Launch bar props
  placeId: string;
  onPlaceIdChange: (v: string) => void;
  jobId: string;
  onJobIdChange: (v: string) => void;
  privateServerLink: string;
  onPrivateServerLinkChange: (v: string) => void;
  onResolveShareLink: (url: string) => Promise<void>;
  resolvingShareLink: boolean;
  launchDelayMs: number;
  onLaunchDelayChange: (v: number) => void;
  autoRejoinLaunch: boolean;
  onAutoRejoinLaunchChange: (v: boolean) => void;
  smartServer: boolean;
  onSmartServerChange: (v: boolean) => void;
  usePerAccountTargets: boolean;
  onUsePerAccountTargetsChange: (v: boolean) => void;
  maxConcurrent: number;
  onMaxConcurrentChange: (v: number) => void;
  queueStatus: QueueStatus | null;
  queueBusy: boolean;
  onStartQueue: () => Promise<void>;
  onStopQueue: () => Promise<void>;
  placeInfo: PlaceInfo | null;
  loadingPlaceInfo: boolean;
  onLookupPlace: () => void;
  presets: GamePreset[];
  onApplyPreset: (p: GamePreset) => void;
  onSaveCurrentPreset: (name: string) => Promise<void>;
  recentPlaces: RecentPlace[];
  onSelectRecentPlace: (rp: RecentPlace) => void;
  onTogglePinRecentPlace: (placeId: string) => Promise<void>;
  onRemoveRecentPlace: (placeId: string) => Promise<void>;
  onClearRecentPlaces: () => Promise<void>;
  launching: boolean;
  cancellingLaunch: boolean;
  launchProgress: LaunchProgressEvent | null;
  launchErrors: LaunchProgressEvent[];
  onDismissLaunchErrors: () => void;
  onCancelLaunch: () => Promise<void>;
  onLaunchSelected: (overrideIds?: string[]) => void;
  loginWindowOpen: boolean;
}

function presenceLabel(
  acc: AccountPublic,
  isRunning: boolean,
  isQueued: boolean
): {
  text: string;
  dotClass: string;
  textClass: string;
  title?: string;
  isFinished?: boolean;
} {
  if (acc.isBanned) {
    return {
      text: "Banned",
      dotClass: "bg-destructive",
      textClass: "text-destructive font-medium",
    };
  }
  if (acc.finished) {
    return {
      text: "Finished",
      dotClass: "bg-muted-foreground/50",
      textClass: "text-muted-foreground line-through",
      isFinished: true,
    };
  }
  if (isRunning) {
    return {
      text: "Running",
      dotClass: "bg-emerald-500",
      textClass: "text-emerald-500 font-medium",
      title: "Active Roblox client running on this PC",
    };
  }
  if (isQueued) {
    return {
      text: "Queued",
      dotClass: "bg-amber-500",
      textClass: "text-amber-500 font-medium",
    };
  }
  if (!acc.isValid) {
    return {
      text: "Expired",
      dotClass: "bg-destructive",
      textClass: "text-destructive",
    };
  }
  switch (acc.presenceType) {
    case 2: {
      const loc = acc.lastLocation?.trim();
      return {
        text: loc ? `${loc} (External)` : "In Game (Other)",
        dotClass: "bg-sky-500",
        textClass: "text-foreground",
        title:
          "Roblox API reports this account is in-game outside this PC (another device or recent exit delay)",
      };
    }
    case 1:
      return {
        text: "Website",
        dotClass: "bg-blue-500",
        textClass: "text-foreground",
      };
    case 3:
      return {
        text: "In Studio",
        dotClass: "bg-amber-500",
        textClass: "text-foreground",
      };
    case 0:
      return {
        text: "Offline",
        dotClass: "bg-muted-foreground/50",
        textClass: "text-muted-foreground",
      };
    default:
      return {
        text: "Ready",
        dotClass: "bg-muted-foreground/40",
        textClass: "text-muted-foreground",
      };
  }
}

export const AccountsView: React.FC<AccountsViewProps> = ({
  accounts,
  instances,
  robloxInstall,
  checkingRobloxInstall,
  onCheckRobloxInstall,
  selectedIds,
  onToggleSelect,
  onSelectAll,
  onClearSelection,
  onOpenBrowserLogin,
  onAddCookie,
  onBulkImport,
  bulkProgress,
  onUpdateMeta,
  onSetAccountFinished,
  onRemoveAccount,
  onRefreshStatus,
  refreshing,
  placeId,
  onPlaceIdChange,
  jobId,
  onJobIdChange,
  privateServerLink,
  onPrivateServerLinkChange,
  onResolveShareLink,
  resolvingShareLink,
  launchDelayMs,
  onLaunchDelayChange,
  autoRejoinLaunch,
  onAutoRejoinLaunchChange,
  smartServer,
  onSmartServerChange,
  usePerAccountTargets,
  onUsePerAccountTargetsChange,
  maxConcurrent,
  onMaxConcurrentChange,
  queueStatus,
  queueBusy,
  onStartQueue,
  onStopQueue,
  placeInfo,
  loadingPlaceInfo,
  onLookupPlace,
  presets,
  onApplyPreset,
  onSaveCurrentPreset,
  recentPlaces,
  onSelectRecentPlace,
  onTogglePinRecentPlace,
  onRemoveRecentPlace,
  onClearRecentPlaces,
  launching,
  cancellingLaunch,
  launchProgress,
  launchErrors,
  onDismissLaunchErrors,
  onCancelLaunch,
  onLaunchSelected,
  loginWindowOpen,
}) => {
  const [search, setSearch] = useState("");
  const [groupFilter, setGroupFilter] = useState("ALL");
  const [confirmRemoveId, setConfirmRemoveId] = useState<string | null>(null);

  // Add Cookie modal state
  const [cookieModalOpen, setCookieModalOpen] = useState(false);
  const [cookieInput, setCookieInput] = useState("");
  const [cookieGroup, setCookieGroup] = useState("Default");
  const [cookieNotes, setCookieNotes] = useState("");
  const [addingCookie, setAddingCookie] = useState(false);

  // Bulk Import modal state
  const [bulkModalOpen, setBulkModalOpen] = useState(false);
  const [bulkText, setBulkText] = useState("");
  const [bulkGroup, setBulkGroup] = useState("Default");
  const [bulkRunning, setBulkRunning] = useState(false);
  const [bulkResult, setBulkResult] = useState<BulkImportResult | null>(null);
  const bulkFileRef = useRef<HTMLInputElement | null>(null);

  // Edit account modal state
  const [editingAcc, setEditingAcc] = useState<AccountPublic | null>(null);
  const [editGroup, setEditGroup] = useState("");
  const [editNotes, setEditNotes] = useState("");
  const [editAssignedPlaceId, setEditAssignedPlaceId] = useState("");
  const [editAssignedJobId, setEditAssignedJobId] = useState("");
  const [editAssignedPrivateServerLink, setEditAssignedPrivateServerLink] = useState("");

  // Save Preset inline popover
  const [savingPresetMode, setSavingPresetMode] = useState(false);
  const [presetName, setPresetName] = useState("");

  // Recent Maps searchable popover
  const [mapsPopoverOpen, setMapsPopoverOpen] = useState(false);
  const [mapsSearch, setMapsSearch] = useState("");
  const mapsPopoverRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!mapsPopoverOpen) return;
    const handlePointerDown = (e: MouseEvent) => {
      if (mapsPopoverRef.current && !mapsPopoverRef.current.contains(e.target as Node)) {
        setMapsPopoverOpen(false);
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setMapsPopoverOpen(false);
      }
    };
    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [mapsPopoverOpen]);

  const filteredRecentPlaces = useMemo(() => {
    const q = mapsSearch.trim().toLowerCase();
    if (!q) return recentPlaces;
    return recentPlaces.filter(
      (rp) =>
        rp.name.toLowerCase().includes(q) || rp.placeId.toLowerCase().includes(q)
    );
  }, [recentPlaces, mapsSearch]);

  const hasUnpinnedRecent = useMemo(
    () => recentPlaces.some((rp) => !rp.pinned),
    [recentPlaces]
  );

  const isShareUrl =
    privateServerLink.toLowerCase().includes("roblox.com/share") ||
    placeId.toLowerCase().includes("roblox.com/share");

  const runningAccountIds = useMemo(() => {
    const set = new Set<string>();
    instances.forEach((inst) => {
      if (inst.accountId) set.add(inst.accountId);
    });
    return set;
  }, [instances]);

  const groups = useMemo(() => {
    const set = new Set<string>(["Default"]);
    accounts.forEach((a) => {
      if (a.group) set.add(a.group);
    });
    return Array.from(set).sort();
  }, [accounts]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return accounts.filter((a) => {
      if (groupFilter !== "ALL" && a.group !== groupFilter) return false;
      if (!q) return true;
      return (
        a.username.toLowerCase().includes(q) ||
        a.displayName.toLowerCase().includes(q) ||
        a.notes.toLowerCase().includes(q) ||
        a.group.toLowerCase().includes(q) ||
        String(a.userId).includes(q)
      );
    });
  }, [accounts, search, groupFilter]);

  const allFilteredSelected =
    filtered.length > 0 && filtered.every((a) => selectedIds.has(a.id));

  const handleToggleAllFiltered = () => {
    if (allFilteredSelected) {
      onClearSelection();
    } else {
      onSelectAll(filtered.map((a) => a.id));
    }
  };

  const handleSubmitCookie = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!cookieInput.trim()) return;
    setAddingCookie(true);
    try {
      await onAddCookie(cookieInput, cookieGroup, cookieNotes);
      setCookieInput("");
      setCookieNotes("");
      setCookieModalOpen(false);
    } finally {
      setAddingCookie(false);
    }
  };

  const handleBulkFileLoad = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        setBulkText(reader.result);
      }
    };
    reader.readAsText(file);
    e.target.value = "";
  };

  const handleSubmitBulk = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!bulkText.trim()) return;
    setBulkRunning(true);
    setBulkResult(null);
    try {
      const res = await onBulkImport(bulkText, bulkGroup);
      setBulkResult(res);
      if (res.failed === 0) {
        setBulkText("");
      }
    } finally {
      setBulkRunning(false);
    }
  };

  const handleSaveEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editingAcc) return;
    await onUpdateMeta(
      editingAcc.id,
      editGroup,
      editNotes,
      editAssignedPlaceId.trim() || null,
      editAssignedJobId.trim() || null,
      editAssignedPrivateServerLink.trim() || null
    );
    setEditingAcc(null);
  };

  const handleConfirmPreset = async () => {
    const name = presetName.trim() || placeInfo?.name || `Place ${placeId}`;
    if (!placeId.trim() && !privateServerLink.trim()) return;
    await onSaveCurrentPreset(name);
    setPresetName("");
    setSavingPresetMode(false);
  };

  return (
    <div className="flex flex-col h-full min-h-0">
      {/* Top Action Bar */}
      <header className="h-14 px-5 border-b border-border bg-background flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3 min-w-0">
          <h1 className="text-[15px] font-semibold tracking-[-0.025em] text-foreground">
            Accounts
          </h1>
          <div className="relative w-48">
            <Search className="w-3.5 h-3.5 text-muted-foreground absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter username, note..."
              className="w-full h-8 pl-8 pr-2.5 rounded-md bg-card border border-input text-[12.5px] text-foreground placeholder:text-muted-foreground"
            />
          </div>
          <select
            value={groupFilter}
            onChange={(e) => setGroupFilter(e.target.value)}
            className="h-8 px-2.5 rounded-md bg-card border border-input text-[12.5px] text-foreground"
          >
            <option value="ALL">All Groups ({accounts.length})</option>
            {groups.map((g) => (
              <option key={g} value={g}>
                {g}
              </option>
            ))}
          </select>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={onRefreshStatus}
            disabled={refreshing || accounts.length === 0}
            className="h-8 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-[12px] font-medium text-foreground flex items-center gap-1.5 transition-colors disabled:opacity-45"
            title="Validate cookies and fetch live Roblox presence"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${refreshing ? "animate-spin" : ""}`} />
            Refresh
          </button>

          <button
            type="button"
            onClick={() => {
              setBulkResult(null);
              setBulkModalOpen(true);
            }}
            className="h-8 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-[12px] font-medium text-foreground flex items-center gap-1.5 transition-colors"
            title="Import multiple accounts from a .txt file or pasted list"
          >
            <FileUp className="w-3.5 h-3.5" />
            Bulk Import
          </button>

          <button
            type="button"
            onClick={() => setCookieModalOpen(true)}
            className="h-8 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-[12px] font-medium text-foreground flex items-center gap-1.5 transition-colors"
          >
            <KeyRound className="w-3.5 h-3.5" />
            Add Cookie
          </button>

          <button
            type="button"
            onClick={() => onOpenBrowserLogin(groupFilter === "ALL" ? "Default" : groupFilter)}
            className="h-8 px-3 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[12px] font-medium flex items-center gap-1.5 transition-opacity"
          >
            <Globe className="w-3.5 h-3.5" />
            {loginWindowOpen ? "Login Open..." : "Browser Login"}
          </button>
        </div>
      </header>

      {/* Roblox Installation Pre-Flight Warning Banner */}
      {robloxInstall && (!robloxInstall.installed || robloxInstall.updating) && (
        <div
          className={`px-5 py-2.5 border-b flex items-center justify-between gap-3 shrink-0 text-[12px] ${
            robloxInstall.updating
              ? "bg-amber-500/10 border-amber-500/35 text-amber-500"
              : "bg-destructive/10 border-destructive/35 text-destructive"
          }`}
        >
          <div className="flex items-center gap-2 min-w-0">
            <AlertTriangle className="w-4 h-4 shrink-0" />
            <span className="font-medium shrink-0">
              {robloxInstall.updating
                ? "Roblox Player is updating:"
                : "Roblox Player not detected:"}
            </span>
            <span className="truncate opacity-90">{robloxInstall.message}</span>
          </div>
          <button
            type="button"
            disabled={checkingRobloxInstall}
            onClick={onCheckRobloxInstall}
            className="h-7 px-2.5 rounded-md bg-background/70 hover:bg-background border border-current/25 text-[11.5px] font-medium flex items-center gap-1.5 shrink-0 transition-colors disabled:opacity-50"
          >
            <RefreshCw
              className={`w-3 h-3 ${checkingRobloxInstall ? "animate-spin" : ""}`}
            />
            {checkingRobloxInstall ? "Checking..." : "Refresh"}
          </button>
        </div>
      )}

      {/* Account Table */}
      <div className="flex-1 min-h-0 overflow-y-auto">
        {accounts.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center px-6 text-center">
            <div className="w-11 h-11 rounded-lg bg-card border border-border flex items-center justify-center mb-4">
              <Globe className="w-5 h-5 text-foreground" />
            </div>
            <h2 className="text-[15px] font-semibold text-foreground tracking-[-0.02em]">
              No Roblox accounts added yet
            </h2>
            <p className="mt-1.5 max-w-md text-[13px] text-muted-foreground leading-relaxed">
              Sign in with the isolated built-in browser, paste a{" "}
              <code className="text-foreground font-mono text-[12px]">.ROBLOSECURITY</code>{" "}
              cookie, or bulk import a <code className="font-mono text-[12px]">.txt</code> list.
              All sessions are encrypted locally with Windows DPAPI.
            </p>
            <div className="mt-5 flex items-center gap-2.5">
              <button
                type="button"
                onClick={() => onOpenBrowserLogin("Default")}
                className="h-9 px-4 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[13px] font-medium flex items-center gap-2 transition-opacity"
              >
                <Globe className="w-4 h-4" />
                Sign in with Browser
              </button>
              <button
                type="button"
                onClick={() => setBulkModalOpen(true)}
                className="h-9 px-4 rounded-md bg-card hover:bg-secondary border border-border text-foreground text-[13px] font-medium flex items-center gap-2 transition-colors"
              >
                <FileUp className="w-4 h-4" />
                Bulk Import (.txt)
              </button>
            </div>
          </div>
        ) : (
          <table className="w-full border-collapse text-left">
            <thead className="sticky top-0 z-10 bg-surface-subtle border-b border-border text-[11.5px] font-medium text-muted-foreground">
              <tr>
                <th className="py-2.5 pl-4 pr-2 w-10">
                  <button
                    type="button"
                    onClick={handleToggleAllFiltered}
                    className="text-muted-foreground hover:text-foreground flex items-center"
                    title={allFilteredSelected ? "Deselect all" : "Select all"}
                  >
                    {allFilteredSelected ? (
                      <CheckSquare className="w-4 h-4 text-foreground" />
                    ) : (
                      <Square className="w-4 h-4" />
                    )}
                  </button>
                </th>
                <th className="py-2.5 px-2">Account</th>
                <th className="py-2.5 px-2 w-36">Status</th>
                <th className="py-2.5 px-2 w-36">Group</th>
                <th className="py-2.5 px-2">Notes</th>
                <th className="py-2.5 pl-2 pr-4 w-44 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border text-[13px]">
              {filtered.map((acc) => {
                const checked = selectedIds.has(acc.id);
                const isRunning =
                  runningAccountIds.has(acc.id) ||
                  Boolean(queueStatus?.activeAccountIds.includes(acc.id));
                const isQueued = Boolean(queueStatus?.queuedAccountIds.includes(acc.id));
                const status = presenceLabel(acc, isRunning, isQueued);
                const isConfirmingRemove = confirmRemoveId === acc.id;
                return (
                  <tr
                    key={acc.id}
                    onClick={() => onToggleSelect(acc.id)}
                    className={`group cursor-pointer transition-colors ${
                      checked
                        ? "bg-secondary/75 hover:bg-secondary"
                        : "hover:bg-muted/40"
                    }`}
                  >
                    <td className="py-2.5 pl-4 pr-2">
                      {checked ? (
                        <CheckSquare className="w-4 h-4 text-foreground" />
                      ) : (
                        <Square className="w-4 h-4 text-muted-foreground/60 group-hover:text-foreground" />
                      )}
                    </td>
                    <td className="py-2.5 px-2">
                      <div className="flex items-center gap-2.5 min-w-0">
                        {acc.avatarUrl ? (
                          <img
                            src={acc.avatarUrl}
                            alt={acc.username}
                            className={`w-8 h-8 rounded-md bg-muted border border-border object-cover shrink-0 ${
                              acc.finished ? "opacity-55" : ""
                            }`}
                          />
                        ) : (
                          <div
                            className={`w-8 h-8 rounded-md bg-secondary border border-border flex items-center justify-center text-[11.5px] font-semibold text-foreground shrink-0 ${
                              acc.finished ? "opacity-55" : ""
                            }`}
                          >
                            {acc.username.slice(0, 2).toUpperCase()}
                          </div>
                        )}
                        <div className="min-w-0">
                          <div className="flex items-center gap-1.5 min-w-0 flex-wrap">
                            <span
                              className={`font-medium truncate leading-tight ${
                                acc.finished
                                  ? "text-muted-foreground line-through"
                                  : "text-foreground"
                              }`}
                            >
                              {acc.displayName}
                            </span>
                            {acc.isBanned && (
                              <span
                                className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-destructive/15 border border-destructive/40 text-[10.5px] font-medium text-destructive shrink-0 leading-none"
                                title="Account flagged as banned or moderated"
                              >
                                Banned
                              </span>
                            )}
                            {acc.finished && (
                              <span
                                className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-muted border border-border text-[10.5px] font-medium text-muted-foreground shrink-0 leading-none"
                                title="Marked finished — skipped by Queue Runner"
                              >
                                <CheckCircle2 className="w-2.5 h-2.5" />
                                Finished
                              </span>
                            )}
                            {isRunning && !acc.finished && (
                              <span
                                className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/35 text-[10.5px] font-medium text-emerald-500 shrink-0 leading-none"
                                title="Active RobloxPlayerBeta.exe client detected for this account"
                              >
                                <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />
                                Running
                              </span>
                            )}
                            {isQueued && !isRunning && !acc.finished && (
                              <span
                                className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-amber-500/15 border border-amber-500/35 text-[10.5px] font-medium text-amber-500 shrink-0 leading-none"
                                title="Waiting in Queue Runner for an available slot"
                              >
                                <span className="w-1.5 h-1.5 rounded-full bg-amber-500" />
                                Queued
                              </span>
                            )}
                          </div>
                          <div className="text-[11.5px] text-muted-foreground truncate leading-tight">
                            @{acc.username} ·{" "}
                            <span className="font-mono tabular-nums">{acc.userId}</span>
                          </div>
                        </div>
                      </div>
                    </td>
                    <td className="py-2.5 px-2" title={status.title}>
                      <div className="flex items-center gap-1.5 min-w-0">
                        {status.isFinished ? (
                          <CheckCircle2 className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                        ) : (
                          <span className={`w-2 h-2 rounded-full shrink-0 ${status.dotClass}`} />
                        )}
                        <span className={`text-[12px] truncate ${status.textClass}`}>
                          {status.text}
                        </span>
                      </div>
                    </td>
                    <td className="py-2.5 px-2">
                      <div className="flex flex-col items-start gap-1">
                        <span className="inline-flex px-2 py-0.5 rounded-md bg-muted border border-border text-[11.5px] text-foreground">
                          {acc.group}
                        </span>
                        {acc.assignedPlaceId && (
                          <span
                            className="inline-flex px-1.5 py-0.5 rounded bg-secondary border border-border font-mono text-[10.5px] text-muted-foreground max-w-[132px] truncate"
                            title={`Assigned Place ID: ${acc.assignedPlaceId}${
                              acc.assignedJobId ? ` · Job: ${acc.assignedJobId}` : ""
                            }${
                              acc.assignedPrivateServerLink ? " · Private Server link set" : ""
                            }`}
                          >
                            Map: {acc.assignedPlaceId}
                          </span>
                        )}
                      </div>
                    </td>
                    <td className="py-2.5 px-2 text-[12.5px] text-muted-foreground max-w-[200px] truncate">
                      {acc.notes || <span className="opacity-45">—</span>}
                    </td>
                    <td
                      className="py-2.5 pl-2 pr-4 text-right"
                      onClick={(e) => e.stopPropagation()}
                    >
                      <div className="inline-flex items-center gap-1">
                        {isConfirmingRemove ? (
                          <>
                            <button
                              type="button"
                              onClick={async () => {
                                setConfirmRemoveId(null);
                                await onRemoveAccount(acc.id);
                              }}
                              className="h-7 px-2 rounded-md bg-destructive hover:opacity-90 text-destructive-foreground text-[11.5px] font-medium inline-flex items-center gap-1 transition-opacity"
                              title={`Confirm removing @${acc.username}`}
                            >
                              Remove
                            </button>
                            <button
                              type="button"
                              onClick={() => setConfirmRemoveId(null)}
                              className="h-7 px-2 rounded-md bg-secondary hover:bg-accent border border-border text-secondary-foreground text-[11.5px] inline-flex items-center"
                            >
                              Cancel
                            </button>
                          </>
                        ) : (
                          <>
                            <button
                              type="button"
                              disabled={launching}
                              onClick={() => onLaunchSelected([acc.id])}
                              className="h-7 px-2.5 rounded-md bg-secondary hover:bg-primary hover:text-primary-foreground text-secondary-foreground border border-border text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors disabled:opacity-45"
                              title={`Launch ${acc.username} directly`}
                            >
                              <Play className="w-3 h-3 fill-current" />
                              Join
                            </button>
                            <button
                              type="button"
                              onClick={() => onSetAccountFinished(acc.id, !acc.finished)}
                              className={`h-7 w-7 rounded-md inline-flex items-center justify-center transition-colors ${
                                acc.finished
                                  ? "bg-emerald-500/15 text-emerald-500 hover:bg-emerald-500/25"
                                  : "hover:bg-secondary text-muted-foreground hover:text-foreground"
                              }`}
                              title={
                                acc.finished
                                  ? "Unmark Finished (allow launching & queueing again)"
                                  : "Mark Finished (stops running window & lets Queue Runner auto-backfill)"
                              }
                            >
                              <CheckCircle2 className="w-3.5 h-3.5" />
                            </button>
                            <button
                              type="button"
                              onClick={() => {
                                setEditingAcc(acc);
                                setEditGroup(acc.group);
                                setEditNotes(acc.notes);
                                setEditAssignedPlaceId(acc.assignedPlaceId || "");
                                setEditAssignedJobId(acc.assignedJobId || "");
                                setEditAssignedPrivateServerLink(
                                  acc.assignedPrivateServerLink || ""
                                );
                              }}
                              className="h-7 w-7 rounded-md hover:bg-secondary text-muted-foreground hover:text-foreground inline-flex items-center justify-center"
                              title="Edit group, notes & per-account map target"
                            >
                              <Pencil className="w-3.5 h-3.5" />
                            </button>
                            <button
                              type="button"
                              onClick={() => setConfirmRemoveId(acc.id)}
                              className="h-7 w-7 rounded-md hover:bg-destructive/15 text-muted-foreground hover:text-destructive inline-flex items-center justify-center"
                              title="Remove account"
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          </>
                        )}
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>

      {/* Docked Launch Bar */}
      <section className="shrink-0 border-t border-border bg-sidebar p-4 space-y-3">
        {/* Live Launch Progress Strip */}
        {(launchProgress || launching) && (
          <div
            className={`flex items-center justify-between gap-3 px-3 py-2 rounded-md border text-[12px] ${
              launchProgress?.status === "error"
                ? "bg-destructive/10 border-destructive/40 text-destructive"
                : "bg-card border-border text-foreground"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0">
              {(!launchProgress || launchProgress.status === "launching") && (
                <Loader2 className="w-3.5 h-3.5 animate-spin shrink-0" />
              )}
              {launchProgress?.status === "launched" && (
                <CheckCircle2 className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
              )}
              {launchProgress?.status === "error" && (
                <AlertTriangle className="w-3.5 h-3.5 text-destructive shrink-0" />
              )}
              {launchProgress?.status === "cancelled" && (
                <Ban className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
              )}
              <span className="truncate">
                {launchProgress?.message || "Preparing batch launch..."}
              </span>
            </div>
            <div className="flex items-center gap-2.5 shrink-0">
              {launchProgress && (
                <span className="font-mono tabular-nums text-[11.5px] text-muted-foreground">
                  {launchProgress.index} / {launchProgress.total}
                </span>
              )}
              {launching && (
                <button
                  type="button"
                  disabled={cancellingLaunch}
                  onClick={onCancelLaunch}
                  className="h-6 px-2 rounded bg-destructive/15 hover:bg-destructive hover:text-destructive-foreground border border-destructive/40 text-destructive text-[11px] font-medium inline-flex items-center gap-1 transition-colors disabled:opacity-50"
                >
                  <Ban className="w-3 h-3" />
                  {cancellingLaunch ? "Cancelling..." : "Cancel"}
                </button>
              )}
            </div>
          </div>
        )}

        {/* Retained Per-Account Launch Errors Summary */}
        {launchErrors.length > 0 && (
          <div className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-[11.5px] text-destructive space-y-1">
            <div className="flex items-center justify-between gap-2">
              <span className="font-medium flex items-center gap-1.5">
                <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                {launchErrors.length} launch error{launchErrors.length === 1 ? "" : "s"}
              </span>
              <button
                type="button"
                onClick={onDismissLaunchErrors}
                className="text-destructive/80 hover:text-destructive"
                title="Dismiss launch error summary"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
            <div className="max-h-20 overflow-y-auto space-y-0.5 font-mono text-[11px] leading-snug">
              {launchErrors.map((err) => (
                <div key={`${err.accountId}-${err.index}`} className="truncate" title={err.message}>
                  @{err.username}: {err.message}
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Place Info Preview + Presets + Auto-Rejoin Row */}
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-2.5 min-w-0">
            {placeInfo ? (
              <>
                {placeInfo.iconUrl && (
                  <img
                    src={placeInfo.iconUrl}
                    alt={placeInfo.name}
                    className="w-7 h-7 rounded-md bg-card border border-border object-cover shrink-0"
                  />
                )}
                <div className="min-w-0">
                  <div className="text-[12.5px] font-semibold text-foreground truncate">
                    {placeInfo.name}
                  </div>
                  <div className="text-[11px] text-muted-foreground">
                    {placeInfo.creatorName ? (
                      <>
                        by {placeInfo.creatorName} ·{" "}
                        <span className="font-mono tabular-nums text-emerald-500">
                          {placeInfo.playing.toLocaleString()} playing
                        </span>
                      </>
                    ) : (
                      <span className="font-mono tabular-nums">Place {placeInfo.placeId}</span>
                    )}
                  </div>
                </div>
              </>
            ) : (
              <span className="text-[12px] text-muted-foreground">
                Supports Place ID, Game URL, Server Job ID, or{" "}
                <code className="font-mono text-[11px] text-foreground">roblox.com/share?code=...</code>
              </span>
            )}
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <label
              className="flex items-center gap-1.5 text-[11.5px] text-foreground cursor-pointer select-none px-2.5 py-1 rounded-md bg-card border border-border"
              title="Automatically relaunch any client launched in this batch if it disconnects or closes unexpectedly"
            >
              <input
                type="checkbox"
                checked={autoRejoinLaunch}
                onChange={(e) => onAutoRejoinLaunchChange(e.target.checked)}
                className="w-3.5 h-3.5 accent-foreground"
              />
              <RotateCcw className="w-3 h-3 text-muted-foreground" />
              Auto-Rejoin
            </label>

            <label
              className="flex items-center gap-1.5 text-[11.5px] text-foreground cursor-pointer select-none px-2.5 py-1 rounded-md bg-card border border-border"
              title="Automatically pick a low-ping, low-player public server when launching"
            >
              <input
                type="checkbox"
                checked={smartServer}
                onChange={(e) => onSmartServerChange(e.target.checked)}
                className="w-3.5 h-3.5 accent-foreground"
              />
              <Zap className="w-3 h-3 text-muted-foreground" />
              Smart Server
            </label>

            <label
              className="flex items-center gap-1.5 text-[11.5px] text-foreground cursor-pointer select-none px-2.5 py-1 rounded-md bg-card border border-border"
              title="Launch each account into its own assigned Place ID / Private Server (falls back to global target if unset)"
            >
              <input
                type="checkbox"
                checked={usePerAccountTargets}
                onChange={(e) => onUsePerAccountTargetsChange(e.target.checked)}
                className="w-3.5 h-3.5 accent-foreground"
              />
              <MapPin className="w-3 h-3 text-muted-foreground" />
              Per-Account
            </label>

            {presets.length > 0 && (
              <select
                defaultValue=""
                onChange={(e) => {
                  const p = presets.find((x) => x.id === e.target.value);
                  if (p) onApplyPreset(p);
                  e.target.value = "";
                }}
                className="h-7 px-2 rounded-md bg-card border border-input text-[11.5px] text-foreground"
              >
                <option value="" disabled>
                  Load Preset ({presets.length})
                </option>
                {presets.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.placeId})
                  </option>
                ))}
              </select>
            )}

            {savingPresetMode ? (
              <div className="flex items-center gap-1">
                <input
                  type="text"
                  value={presetName}
                  onChange={(e) => setPresetName(e.target.value)}
                  placeholder={placeInfo?.name || "Preset name"}
                  className="h-7 w-36 px-2 rounded-md bg-card border border-ring text-[11.5px] text-foreground"
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleConfirmPreset();
                    if (e.key === "Escape") setSavingPresetMode(false);
                  }}
                  autoFocus
                />
                <button
                  type="button"
                  onClick={handleConfirmPreset}
                  className="h-7 px-2.5 rounded-md bg-primary text-primary-foreground text-[11.5px] font-medium"
                >
                  Save
                </button>
                <button
                  type="button"
                  onClick={() => setSavingPresetMode(false)}
                  className="h-7 w-7 rounded-md bg-secondary text-secondary-foreground flex items-center justify-center"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            ) : (
              <button
                type="button"
                disabled={!placeId.trim() && !privateServerLink.trim()}
                onClick={() => {
                  setPresetName(placeInfo?.name || "");
                  setSavingPresetMode(true);
                }}
                className="h-7 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-[11.5px] text-foreground flex items-center gap-1 disabled:opacity-40"
              >
                <BookmarkPlus className="w-3.5 h-3.5" />
                Save Preset
              </button>
            )}
          </div>
        </div>

        {/* Quick-Pick Recent Maps Strip */}
        {recentPlaces.length > 0 && (
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1.5 min-w-0 overflow-x-auto pb-0.5">
              <span
                className="inline-flex items-center gap-1 text-[11px] font-medium text-muted-foreground shrink-0 mr-0.5"
                title="Automatically remembered Place IDs"
              >
                <History className="w-3 h-3" />
                Recent
              </span>
              {recentPlaces.slice(0, 6).map((rp) => {
                const isActive = placeId.trim() === rp.placeId;
                return (
                  <button
                    key={rp.placeId}
                    type="button"
                    onClick={() => onSelectRecentPlace(rp)}
                    title={`${rp.name} (Place ${rp.placeId})${
                      rp.launchCount > 0 ? ` · ${rp.launchCount} launches` : ""
                    }${rp.lastPrivateServerLink ? " · Private Server saved" : ""}${
                      rp.lastJobId ? " · Job ID saved" : ""
                    }`}
                    className={`h-7 px-2 rounded-md border text-[11.5px] font-medium inline-flex items-center gap-1.5 shrink-0 transition-colors max-w-[175px] ${
                      isActive
                        ? "bg-primary text-primary-foreground border-primary"
                        : "bg-card hover:bg-secondary text-foreground border-border"
                    }`}
                  >
                    {rp.iconUrl ? (
                      <img
                        src={rp.iconUrl}
                        alt={rp.name}
                        className="w-4 h-4 rounded-sm object-cover shrink-0 bg-muted"
                      />
                    ) : (
                      <Gamepad2 className="w-3.5 h-3.5 shrink-0 opacity-70" />
                    )}
                    <span className="truncate">{rp.name}</span>
                    {rp.pinned && (
                      <Star
                        className={`w-2.5 h-2.5 shrink-0 fill-current ${
                          isActive ? "text-primary-foreground" : "text-amber-500"
                        }`}
                      />
                    )}
                  </button>
                );
              })}
            </div>

            <div className="relative shrink-0" ref={mapsPopoverRef}>
              <button
                type="button"
                onClick={() => {
                  setMapsSearch("");
                  setMapsPopoverOpen((open) => !open);
                }}
                className={`h-7 px-2.5 rounded-md border text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors ${
                  mapsPopoverOpen
                    ? "bg-secondary border-ring text-foreground"
                    : "bg-card hover:bg-secondary border-border text-foreground"
                }`}
                title="Browse, search, pin, or manage all remembered maps"
              >
                All Maps ({recentPlaces.length})
                <ChevronDown
                  className={`w-3 h-3 text-muted-foreground transition-transform ${
                    mapsPopoverOpen ? "rotate-180" : ""
                  }`}
                />
              </button>

              {mapsPopoverOpen && (
                <div className="absolute bottom-full right-0 mb-2 w-[390px] z-40 rounded-lg bg-card border border-border shadow-2xl overflow-hidden">
                  <div className="px-3 py-2.5 border-b border-border bg-surface-subtle flex items-center justify-between gap-2">
                    <div className="flex items-center gap-1.5 text-[12px] font-semibold text-foreground">
                      <History className="w-3.5 h-3.5 text-muted-foreground" />
                      <span>Map History ({recentPlaces.length})</span>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        disabled={!hasUnpinnedRecent}
                        onClick={onClearRecentPlaces}
                        className="h-6 px-2 rounded bg-secondary hover:bg-accent border border-border text-[11px] font-medium text-secondary-foreground disabled:opacity-40 transition-colors"
                        title="Remove all unpinned maps from history"
                      >
                        Clear Unpinned
                      </button>
                      <button
                        type="button"
                        onClick={() => setMapsPopoverOpen(false)}
                        className="h-6 w-6 rounded hover:bg-secondary text-muted-foreground hover:text-foreground inline-flex items-center justify-center"
                        title="Close"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>

                  <div className="p-2 border-b border-border bg-background/60">
                    <div className="relative">
                      <Search className="w-3.5 h-3.5 text-muted-foreground absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
                      <input
                        type="text"
                        value={mapsSearch}
                        onChange={(e) => setMapsSearch(e.target.value)}
                        placeholder="Search by game name or Place ID..."
                        autoFocus
                        className="w-full h-8 pl-8 pr-2.5 rounded-md bg-background border border-input text-[12px] text-foreground placeholder:text-muted-foreground"
                      />
                    </div>
                  </div>

                  <div className="max-h-72 overflow-y-auto divide-y divide-border">
                    {filteredRecentPlaces.length === 0 ? (
                      <div className="py-6 px-4 text-center text-[12px] text-muted-foreground">
                        No maps match "{mapsSearch}".
                      </div>
                    ) : (
                      filteredRecentPlaces.map((rp) => {
                        const isActive = placeId.trim() === rp.placeId;
                        return (
                          <div
                            key={rp.placeId}
                            onClick={() => {
                              onSelectRecentPlace(rp);
                              setMapsPopoverOpen(false);
                            }}
                            className={`px-3 py-2 flex items-center justify-between gap-2.5 cursor-pointer transition-colors ${
                              isActive
                                ? "bg-secondary/80 hover:bg-secondary"
                                : "hover:bg-muted/50"
                            }`}
                          >
                            <div className="flex items-center gap-2.5 min-w-0 flex-1">
                              {rp.iconUrl ? (
                                <img
                                  src={rp.iconUrl}
                                  alt={rp.name}
                                  className="w-8 h-8 rounded-md bg-muted border border-border object-cover shrink-0"
                                />
                              ) : (
                                <div className="w-8 h-8 rounded-md bg-secondary border border-border flex items-center justify-center text-muted-foreground shrink-0">
                                  <Gamepad2 className="w-4 h-4" />
                                </div>
                              )}
                              <div className="min-w-0 flex-1">
                                <div className="flex items-center gap-1.5 min-w-0">
                                  <span className="text-[12.5px] font-medium text-foreground truncate">
                                    {rp.name}
                                  </span>
                                  {isActive && (
                                    <span className="px-1.5 py-0.5 rounded bg-primary text-primary-foreground text-[9.5px] font-medium leading-none shrink-0">
                                      Active
                                    </span>
                                  )}
                                </div>
                                <div className="flex items-center gap-2 mt-0.5 text-[11px] text-muted-foreground">
                                  <span className="font-mono tabular-nums truncate">
                                    {rp.placeId}
                                  </span>
                                  <span className="font-mono tabular-nums text-[10.5px] px-1 py-px rounded bg-muted border border-border text-foreground/80 shrink-0">
                                    ×{rp.launchCount}
                                  </span>
                                  {rp.lastPrivateServerLink && (
                                    <span
                                      className="inline-flex items-center gap-0.5 text-[10.5px] text-emerald-500 shrink-0"
                                      title="Private Server link saved"
                                    >
                                      <Link2 className="w-2.5 h-2.5" />
                                      PS
                                    </span>
                                  )}
                                  {rp.lastJobId && (
                                    <span
                                      className="inline-flex items-center gap-0.5 text-[10.5px] text-muted-foreground shrink-0"
                                      title={`Saved Job ID: ${rp.lastJobId}`}
                                    >
                                      <Hash className="w-2.5 h-2.5" />
                                      Job
                                    </span>
                                  )}
                                </div>
                              </div>
                            </div>

                            <div
                              className="flex items-center gap-1 shrink-0"
                              onClick={(e) => e.stopPropagation()}
                            >
                              <button
                                type="button"
                                onClick={() => onTogglePinRecentPlace(rp.placeId)}
                                className={`h-7 w-7 rounded-md inline-flex items-center justify-center transition-colors ${
                                  rp.pinned
                                    ? "bg-amber-500/15 text-amber-500 hover:bg-amber-500/25"
                                    : "text-muted-foreground hover:bg-secondary hover:text-foreground"
                                }`}
                                title={rp.pinned ? "Unpin map" : "Pin map to top"}
                              >
                                <Star
                                  className={`w-3.5 h-3.5 ${rp.pinned ? "fill-current" : ""}`}
                                />
                              </button>
                              <button
                                type="button"
                                onClick={() => onRemoveRecentPlace(rp.placeId)}
                                className="h-7 w-7 rounded-md text-muted-foreground hover:bg-destructive/15 hover:text-destructive inline-flex items-center justify-center transition-colors"
                                title="Remove from history"
                              >
                                <X className="w-3.5 h-3.5" />
                              </button>
                            </div>
                          </div>
                        );
                      })
                    )}
                  </div>
                </div>
              )}
            </div>
          </div>
        )}

        {/* Inputs + Launch Action */}
        <div className="grid grid-cols-12 gap-2.5 items-end">
          <div className="col-span-3">
            <label className="block text-[11px] font-medium text-muted-foreground mb-1">
              Place ID or Game URL
            </label>
            <div className="flex">
              <input
                type="text"
                value={placeId}
                onChange={(e) => onPlaceIdChange(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && onLookupPlace()}
                placeholder="e.g. 2753915549"
                className="w-full h-9 px-2.5 rounded-l-md bg-card border border-input font-mono text-[12.5px] text-foreground placeholder:text-muted-foreground"
              />
              <button
                type="button"
                onClick={onLookupPlace}
                disabled={loadingPlaceInfo || !placeId.trim()}
                className="h-9 px-2.5 rounded-r-md bg-secondary hover:bg-accent border border-l-0 border-input text-secondary-foreground disabled:opacity-45"
                title="Fetch game title & icon"
              >
                {loadingPlaceInfo ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Search className="w-3.5 h-3.5" />
                )}
              </button>
            </div>
          </div>

          <div className="col-span-3">
            <label className="flex items-center gap-1 text-[11px] font-medium text-muted-foreground mb-1">
              <Hash className="w-3 h-3" /> Server Job ID (Optional)
            </label>
            <input
              type="text"
              value={jobId}
              onChange={(e) => onJobIdChange(e.target.value)}
              placeholder="xxxxxxxx-xxxx-xxxx-..."
              className="w-full h-9 px-2.5 rounded-md bg-card border border-input font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
            />
          </div>

          <div className="col-span-3">
            <label className="flex items-center gap-1 text-[11px] font-medium text-muted-foreground mb-1">
              <Link2 className="w-3 h-3" /> Private Server / Share Link
            </label>
            <div className="flex">
              <input
                type="text"
                value={privateServerLink}
                onChange={(e) => onPrivateServerLinkChange(e.target.value)}
                placeholder="roblox.com/share?code=... or linkCode"
                className={`w-full h-9 px-2.5 bg-card border border-input text-[12px] text-foreground placeholder:text-muted-foreground ${
                  isShareUrl ? "rounded-l-md" : "rounded-md"
                }`}
              />
              {isShareUrl && (
                <button
                  type="button"
                  disabled={resolvingShareLink}
                  onClick={() =>
                    onResolveShareLink(
                      privateServerLink.toLowerCase().includes("roblox.com/share")
                        ? privateServerLink
                        : placeId
                    )
                  }
                  className="h-9 px-2.5 rounded-r-md bg-primary hover:opacity-90 text-primary-foreground text-[11px] font-medium flex items-center gap-1 shrink-0"
                  title="Resolve Roblox share link into Place ID & Link Code"
                >
                  {resolvingShareLink ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <Sparkles className="w-3.5 h-3.5" />
                  )}
                  Resolve
                </button>
              )}
            </div>
          </div>

          <div className="col-span-1">
            <label className="flex items-center gap-1 text-[11px] font-medium text-muted-foreground mb-1">
              <Clock className="w-3 h-3" /> Delay
            </label>
            <input
              type="number"
              min={0}
              max={60000}
              step={500}
              value={launchDelayMs}
              onChange={(e) => onLaunchDelayChange(Math.max(0, Number(e.target.value) || 0))}
              title="Milliseconds to wait between launching each account"
              className="w-full h-9 px-2 rounded-md bg-card border border-input font-mono tabular-nums text-[12px] text-foreground"
            />
          </div>

          <div className="col-span-2">
            <button
              type="button"
              disabled={launching || selectedIds.size === 0}
              onClick={() => onLaunchSelected()}
              className="w-full h-9 px-3 rounded-md bg-primary hover:opacity-90 disabled:bg-muted disabled:text-muted-foreground text-primary-foreground text-[13px] font-medium flex items-center justify-center gap-1.5 transition-opacity"
            >
              {launching ? (
                <>
                  <Loader2 className="w-4 h-4 animate-spin" />
                  Launching...
                </>
              ) : (
                <>
                  <Play className="w-4 h-4 fill-current" />
                  Launch ({selectedIds.size})
                </>
              )}
            </button>
          </div>
        </div>

        {/* Queue Runner Control Strip */}
        <div className="pt-2.5 border-t border-border/70 flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-2 min-w-0">
            <span className="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-foreground shrink-0">
              <ListOrdered className="w-3.5 h-3.5 text-muted-foreground" />
              Queue Runner
            </span>
            {queueStatus?.running ? (
              <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-md bg-emerald-500/15 border border-emerald-500/35 font-mono tabular-nums text-[11px] font-medium text-emerald-500">
                <span className="w-1.5 h-1.5 rounded-full bg-emerald-500" />
                {queueStatus.activeAccountIds.length} active ·{" "}
                {queueStatus.queuedAccountIds.length} queued
              </span>
            ) : (
              <span className="text-[11.5px] text-muted-foreground truncate">
                Auto-backfills selected accounts up to Max concurrent (skips Finished & Banned)
              </span>
            )}
            {queueStatus?.running &&
              (queueStatus.launchedCount > 0 || queueStatus.skippedCount > 0) && (
                <span className="text-[11px] font-mono tabular-nums text-muted-foreground hidden sm:inline">
                  {queueStatus.launchedCount} launched
                  {queueStatus.skippedCount > 0 ? ` · ${queueStatus.skippedCount} skipped` : ""}
                </span>
              )}
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <label className="flex items-center gap-1.5 text-[11.5px] text-muted-foreground">
              <span>Max</span>
              <input
                type="number"
                min={1}
                max={30}
                value={maxConcurrent}
                disabled={Boolean(queueStatus?.running)}
                onChange={(e) =>
                  onMaxConcurrentChange(
                    Math.max(1, Math.min(30, Number(e.target.value) || 1))
                  )
                }
                title="Maximum concurrent Roblox accounts kept open by the Queue Runner (1–30)"
                className="w-14 h-7 px-2 rounded-md bg-card border border-input font-mono tabular-nums text-[12px] text-foreground disabled:opacity-50"
              />
            </label>

            {queueStatus?.running ? (
              <button
                type="button"
                disabled={queueBusy}
                onClick={onStopQueue}
                className="h-7 px-3 rounded-md bg-destructive/15 hover:bg-destructive hover:text-destructive-foreground border border-destructive/40 text-destructive text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors disabled:opacity-45"
              >
                {queueBusy ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <StopCircle className="w-3.5 h-3.5" />
                )}
                Stop Queue
              </button>
            ) : (
              <button
                type="button"
                disabled={queueBusy || selectedIds.size === 0}
                onClick={onStartQueue}
                className="h-7 px-3 rounded-md bg-secondary hover:bg-primary hover:text-primary-foreground border border-border text-secondary-foreground text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors disabled:opacity-40"
                title="Start Queue Runner for all selected accounts"
              >
                {queueBusy ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Play className="w-3 h-3 fill-current" />
                )}
                Start Queue ({selectedIds.size})
              </button>
            )}
          </div>
        </div>
      </section>

      {/* Add Account via Cookie Modal */}
      {cookieModalOpen && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <div className="w-full max-w-lg rounded-xl bg-card border border-border shadow-2xl">
            <div className="px-5 py-3.5 border-b border-border flex items-center justify-between">
              <h2 className="text-[14px] font-semibold text-foreground tracking-[-0.02em]">
                Add Account via .ROBLOSECURITY Cookie
              </h2>
              <button
                type="button"
                onClick={() => setCookieModalOpen(false)}
                className="text-muted-foreground hover:text-foreground"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <form onSubmit={handleSubmitCookie} className="p-5 space-y-3.5">
              <div>
                <label className="block text-[12px] font-medium text-muted-foreground mb-1">
                  .ROBLOSECURITY Cookie
                </label>
                <textarea
                  rows={4}
                  value={cookieInput}
                  onChange={(e) => setCookieInput(e.target.value)}
                  placeholder="_|WARNING:-DO-NOT-SHARE-THIS..."
                  className="w-full p-2.5 rounded-md bg-background border border-input font-mono text-[12px] text-foreground placeholder:text-muted-foreground resize-none"
                  required
                />
                <p className="mt-1 text-[11.5px] text-muted-foreground">
                  Encrypted immediately using Windows DPAPI (bound to your local Windows account).
                </p>
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[12px] font-medium text-muted-foreground mb-1">
                    Group
                  </label>
                  <input
                    type="text"
                    value={cookieGroup}
                    onChange={(e) => setCookieGroup(e.target.value)}
                    placeholder="Default"
                    className="w-full h-9 px-2.5 rounded-md bg-background border border-input text-[12.5px] text-foreground"
                  />
                </div>
                <div>
                  <label className="block text-[12px] font-medium text-muted-foreground mb-1">
                    Notes (Optional)
                  </label>
                  <input
                    type="text"
                    value={cookieNotes}
                    onChange={(e) => setCookieNotes(e.target.value)}
                    placeholder="e.g. Main / Farming Alt #1"
                    className="w-full h-9 px-2.5 rounded-md bg-background border border-input text-[12.5px] text-foreground"
                  />
                </div>
              </div>
              <div className="pt-2 flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setCookieModalOpen(false)}
                  className="h-8 px-3.5 rounded-md bg-secondary hover:bg-accent text-[12.5px] text-secondary-foreground"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={addingCookie || !cookieInput.trim()}
                  className="h-8 px-4 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[12.5px] font-medium flex items-center gap-1.5 disabled:opacity-45"
                >
                  {addingCookie && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                  Verify & Save
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Bulk Import Modal */}
      {bulkModalOpen && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <div className="w-full max-w-xl rounded-xl bg-card border border-border shadow-2xl">
            <div className="px-5 py-3.5 border-b border-border flex items-center justify-between">
              <h2 className="text-[14px] font-semibold text-foreground tracking-[-0.02em]">
                Bulk Import Accounts (.ROBLOSECURITY List)
              </h2>
              <button
                type="button"
                disabled={bulkRunning}
                onClick={() => setBulkModalOpen(false)}
                className="text-muted-foreground hover:text-foreground disabled:opacity-40"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <form onSubmit={handleSubmitBulk} className="p-5 space-y-3.5">
              <div className="flex items-center justify-between gap-2">
                <p className="text-[12px] text-muted-foreground">
                  Paste one cookie per line (supports{" "}
                  <code className="font-mono text-foreground">_|WARNING:...</code>,{" "}
                  <code className="font-mono">user:cookie</code>, or{" "}
                  <code className="font-mono">user:pass:cookie</code>).
                </p>
                <input
                  ref={bulkFileRef}
                  type="file"
                  accept=".txt,.csv,text/plain"
                  onChange={handleBulkFileLoad}
                  className="hidden"
                />
                <button
                  type="button"
                  onClick={() => bulkFileRef.current?.click()}
                  className="h-7 px-2.5 rounded-md bg-secondary hover:bg-accent border border-border text-[11.5px] text-secondary-foreground flex items-center gap-1 shrink-0"
                >
                  <FileUp className="w-3.5 h-3.5" />
                  Load .txt
                </button>
              </div>

              <textarea
                rows={7}
                value={bulkText}
                onChange={(e) => setBulkText(e.target.value)}
                placeholder={"_|WARNING:-DO-NOT-SHARE-THIS...\n_|WARNING:-DO-NOT-SHARE-THIS..."}
                className="w-full p-2.5 rounded-md bg-background border border-input font-mono text-[11.5px] text-foreground placeholder:text-muted-foreground resize-none"
                disabled={bulkRunning}
              />

              <div className="flex items-center gap-3">
                <label className="text-[12px] text-muted-foreground shrink-0">
                  Assign Group:
                </label>
                <input
                  type="text"
                  value={bulkGroup}
                  onChange={(e) => setBulkGroup(e.target.value)}
                  className="h-8 w-44 px-2.5 rounded-md bg-background border border-input text-[12.5px] text-foreground"
                  disabled={bulkRunning}
                />
              </div>

              {bulkRunning && bulkProgress && (
                <div className="px-3 py-2 rounded-md bg-secondary border border-border text-[12px] text-foreground flex items-center justify-between">
                  <span className="flex items-center gap-2">
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    Validating account {bulkProgress.index} of {bulkProgress.total}...
                  </span>
                  <span className="font-mono tabular-nums text-[11.5px] text-muted-foreground">
                    +{bulkProgress.added} added · {bulkProgress.updated} updated ·{" "}
                    {bulkProgress.failed} failed
                  </span>
                </div>
              )}

              {bulkResult && !bulkRunning && (
                <div className="p-3 rounded-md bg-background border border-border text-[12px] space-y-1.5">
                  <div className="font-medium text-foreground">
                    Import complete:{" "}
                    <span className="text-emerald-500">{bulkResult.added} added</span>,{" "}
                    <span>{bulkResult.updated} updated</span>,{" "}
                    <span className="text-destructive">{bulkResult.failed} failed</span>
                  </div>
                  {bulkResult.errors.length > 0 && (
                    <div className="max-h-24 overflow-y-auto font-mono text-[11px] text-destructive space-y-0.5">
                      {bulkResult.errors.slice(0, 10).map((err, i) => (
                        <div key={i}>{err}</div>
                      ))}
                    </div>
                  )}
                </div>
              )}

              <div className="pt-1 flex justify-end gap-2">
                <button
                  type="button"
                  disabled={bulkRunning}
                  onClick={() => setBulkModalOpen(false)}
                  className="h-8 px-3.5 rounded-md bg-secondary hover:bg-accent text-[12.5px] text-secondary-foreground disabled:opacity-45"
                >
                  Close
                </button>
                <button
                  type="submit"
                  disabled={bulkRunning || !bulkText.trim()}
                  className="h-8 px-4 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[12.5px] font-medium flex items-center gap-1.5 disabled:opacity-45"
                >
                  {bulkRunning && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                  Validate & Import
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Edit Account Metadata Modal */}
      {editingAcc && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <div className="w-full max-w-md rounded-xl bg-card border border-border shadow-2xl">
            <div className="px-5 py-3.5 border-b border-border flex items-center justify-between">
              <h2 className="text-[14px] font-semibold text-foreground tracking-[-0.02em]">
                Edit @{editingAcc.username}
              </h2>
              <button
                type="button"
                onClick={() => setEditingAcc(null)}
                className="text-muted-foreground hover:text-foreground"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <form onSubmit={handleSaveEdit} className="p-5 space-y-3.5">
              <div>
                <label className="block text-[12px] font-medium text-muted-foreground mb-1">
                  Group
                </label>
                <input
                  type="text"
                  value={editGroup}
                  onChange={(e) => setEditGroup(e.target.value)}
                  className="w-full h-9 px-2.5 rounded-md bg-background border border-input text-[12.5px] text-foreground"
                />
              </div>
              <div>
                <label className="block text-[12px] font-medium text-muted-foreground mb-1">
                  Notes
                </label>
                <input
                  type="text"
                  value={editNotes}
                  onChange={(e) => setEditNotes(e.target.value)}
                  placeholder="Optional note for this account"
                  className="w-full h-9 px-2.5 rounded-md bg-background border border-input text-[12.5px] text-foreground"
                />
              </div>

              {/* Per-Account Map Target */}
              <div className="pt-3 border-t border-border space-y-2.5">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[12px] font-semibold text-foreground flex items-center gap-1.5">
                    <MapPin className="w-3.5 h-3.5 text-muted-foreground" />
                    Per-Account Map Target
                  </span>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => {
                        setEditAssignedPlaceId(placeId.trim());
                        setEditAssignedJobId(jobId.trim());
                        setEditAssignedPrivateServerLink(privateServerLink.trim());
                      }}
                      className="h-6 px-2 rounded bg-secondary hover:bg-accent border border-border text-[11px] font-medium text-secondary-foreground inline-flex items-center gap-1 transition-colors"
                      title="Copy current Place ID, Job ID, and Private Server link from the Launcher bar"
                    >
                      <Copy className="w-3 h-3" />
                      Copy from Launcher
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setEditAssignedPlaceId("");
                        setEditAssignedJobId("");
                        setEditAssignedPrivateServerLink("");
                      }}
                      className="h-6 px-2 rounded bg-card hover:bg-secondary border border-border text-[11px] text-muted-foreground hover:text-foreground transition-colors"
                    >
                      Clear
                    </button>
                  </div>
                </div>

                <div>
                  <label className="block text-[11.5px] text-muted-foreground mb-1">
                    Assigned Place ID
                  </label>
                  <input
                    type="text"
                    value={editAssignedPlaceId}
                    onChange={(e) => setEditAssignedPlaceId(e.target.value)}
                    placeholder="e.g. 2753915549"
                    className="w-full h-8 px-2.5 rounded-md bg-background border border-input font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
                  />
                </div>
                <div>
                  <label className="block text-[11.5px] text-muted-foreground mb-1">
                    Assigned Job ID
                  </label>
                  <input
                    type="text"
                    value={editAssignedJobId}
                    onChange={(e) => setEditAssignedJobId(e.target.value)}
                    placeholder="Optional Server Job ID"
                    className="w-full h-8 px-2.5 rounded-md bg-background border border-input font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
                  />
                </div>
                <div>
                  <label className="block text-[11.5px] text-muted-foreground mb-1">
                    Assigned Private Server Link
                  </label>
                  <input
                    type="text"
                    value={editAssignedPrivateServerLink}
                    onChange={(e) => setEditAssignedPrivateServerLink(e.target.value)}
                    placeholder="Optional private server / share link"
                    className="w-full h-8 px-2.5 rounded-md bg-background border border-input text-[12px] text-foreground placeholder:text-muted-foreground"
                  />
                </div>
              </div>

              <div className="pt-2 flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setEditingAcc(null)}
                  className="h-8 px-3.5 rounded-md bg-secondary hover:bg-accent text-[12.5px] text-secondary-foreground"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  className="h-8 px-4 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[12.5px] font-medium"
                >
                  Save Changes
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
