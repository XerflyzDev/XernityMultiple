import React, { useMemo, useRef, useState } from "react";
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
} from "lucide-react";
import type {
  AccountPublic,
  BulkImportProgress,
  BulkImportResult,
  GamePreset,
  LaunchProgressEvent,
  PlaceInfo,
} from "../types";

interface AccountsViewProps {
  accounts: AccountPublic[];
  selectedIds: Set<string>;
  onToggleSelect: (id: string) => void;
  onSelectAll: (ids: string[]) => void;
  onClearSelection: () => void;
  onOpenBrowserLogin: (group: string) => void;
  onAddCookie: (cookie: string, group: string, notes: string) => Promise<void>;
  onBulkImport: (rawText: string, group: string) => Promise<BulkImportResult>;
  bulkProgress: BulkImportProgress | null;
  onUpdateMeta: (id: string, group: string, notes: string) => Promise<void>;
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
  placeInfo: PlaceInfo | null;
  loadingPlaceInfo: boolean;
  onLookupPlace: () => void;
  presets: GamePreset[];
  onApplyPreset: (p: GamePreset) => void;
  onSaveCurrentPreset: (name: string) => Promise<void>;
  launching: boolean;
  launchProgress: LaunchProgressEvent | null;
  onLaunchSelected: (overrideIds?: string[]) => void;
  loginWindowOpen: boolean;
}

function presenceLabel(acc: AccountPublic): {
  text: string;
  dotClass: string;
  textClass: string;
} {
  if (!acc.isValid) {
    return {
      text: "Expired",
      dotClass: "bg-rose-500",
      textClass: "text-rose-400",
    };
  }
  switch (acc.presenceType) {
    case 2:
      return {
        text: acc.lastLocation || "In Game",
        dotClass: "bg-emerald-400",
        textClass: "text-emerald-300",
      };
    case 1:
      return {
        text: "Website",
        dotClass: "bg-cyan-400",
        textClass: "text-cyan-300",
      };
    case 3:
      return {
        text: "In Studio",
        dotClass: "bg-amber-400",
        textClass: "text-amber-300",
      };
    case 0:
      return {
        text: "Offline",
        dotClass: "bg-[#5A657A]",
        textClass: "text-[#8B97AE]",
      };
    default:
      return {
        text: "Ready",
        dotClass: "bg-emerald-500/80",
        textClass: "text-[#A7B2C7]",
      };
  }
}

export const AccountsView: React.FC<AccountsViewProps> = ({
  accounts,
  selectedIds,
  onToggleSelect,
  onSelectAll,
  onClearSelection,
  onOpenBrowserLogin,
  onAddCookie,
  onBulkImport,
  bulkProgress,
  onUpdateMeta,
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
  placeInfo,
  loadingPlaceInfo,
  onLookupPlace,
  presets,
  onApplyPreset,
  onSaveCurrentPreset,
  launching,
  launchProgress,
  onLaunchSelected,
  loginWindowOpen,
}) => {
  const [search, setSearch] = useState("");
  const [groupFilter, setGroupFilter] = useState("ALL");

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

  // Save Preset inline popover
  const [savingPresetMode, setSavingPresetMode] = useState(false);
  const [presetName, setPresetName] = useState("");

  const isShareUrl =
    privateServerLink.toLowerCase().includes("roblox.com/share") ||
    placeId.toLowerCase().includes("roblox.com/share");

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
    await onUpdateMeta(editingAcc.id, editGroup, editNotes);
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
      <header className="h-14 px-5 border-b border-[#1E2433] bg-[#0D1017] flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3 min-w-0">
          <h1 className="text-[15px] font-semibold tracking-[-0.02em] text-[#F8FAFC]">
            Accounts
          </h1>
          <div className="relative w-48">
            <Search className="w-3.5 h-3.5 text-[#6D7991] absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter username, note..."
              className="w-full h-8 pl-8 pr-2.5 rounded-md bg-[#121621] border border-[#252D3F] text-[12.5px] text-[#E6EAF2] placeholder:text-[#66738A] focus:border-cyan-500/60"
            />
          </div>
          <select
            value={groupFilter}
            onChange={(e) => setGroupFilter(e.target.value)}
            className="h-8 px-2.5 rounded-md bg-[#121621] border border-[#252D3F] text-[12.5px] text-[#D4DCEB]"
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
            className="h-8 px-2.5 rounded-md bg-[#141925] hover:bg-[#1B2233] border border-[#252D3F] text-[12px] font-medium text-[#CBD5E1] flex items-center gap-1.5 transition-colors disabled:opacity-45"
            title="Validate cookies and fetch live Roblox presence"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${refreshing ? "animate-spin text-cyan-400" : ""}`} />
            Refresh
          </button>

          <button
            type="button"
            onClick={() => {
              setBulkResult(null);
              setBulkModalOpen(true);
            }}
            className="h-8 px-2.5 rounded-md bg-[#141925] hover:bg-[#1B2233] border border-[#252D3F] text-[12px] font-medium text-[#CBD5E1] flex items-center gap-1.5 transition-colors"
            title="Import multiple accounts from a .txt file or pasted list"
          >
            <FileUp className="w-3.5 h-3.5 text-cyan-400" />
            Bulk Import
          </button>

          <button
            type="button"
            onClick={() => setCookieModalOpen(true)}
            className="h-8 px-2.5 rounded-md bg-[#141925] hover:bg-[#1B2233] border border-[#2A354D] text-[12px] font-medium text-[#E6EAF2] flex items-center gap-1.5 transition-colors"
          >
            <KeyRound className="w-3.5 h-3.5 text-cyan-400" />
            Add Cookie
          </button>

          <button
            type="button"
            onClick={() => onOpenBrowserLogin(groupFilter === "ALL" ? "Default" : groupFilter)}
            className="h-8 px-3 rounded-md bg-cyan-500 hover:bg-cyan-400 text-[#071018] text-[12px] font-semibold flex items-center gap-1.5 transition-colors"
          >
            <Globe className="w-3.5 h-3.5" />
            {loginWindowOpen ? "Login Open..." : "Browser Login"}
          </button>
        </div>
      </header>

      {/* Account Table */}
      <div className="flex-1 min-h-0 overflow-y-auto">
        {accounts.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center px-6 text-center">
            <div className="w-12 h-12 rounded-xl bg-[#131824] border border-[#252D3F] flex items-center justify-center mb-4">
              <Globe className="w-5 h-5 text-cyan-400" />
            </div>
            <h2 className="text-[15px] font-semibold text-[#F1F5F9]">
              No Roblox accounts added yet
            </h2>
            <p className="mt-1.5 max-w-md text-[13px] text-[#8A96AE] leading-relaxed">
              Sign in with the isolated built-in browser, paste a{" "}
              <code className="text-cyan-300 font-mono text-[12px]">.ROBLOSECURITY</code>{" "}
              cookie, or bulk import a <code className="font-mono text-[12px]">.txt</code> list.
              All sessions are encrypted locally with Windows DPAPI.
            </p>
            <div className="mt-5 flex items-center gap-2.5">
              <button
                type="button"
                onClick={() => onOpenBrowserLogin("Default")}
                className="h-9 px-4 rounded-md bg-cyan-500 hover:bg-cyan-400 text-[#071018] text-[13px] font-semibold flex items-center gap-2"
              >
                <Globe className="w-4 h-4" />
                Sign in with Browser
              </button>
              <button
                type="button"
                onClick={() => setBulkModalOpen(true)}
                className="h-9 px-4 rounded-md bg-[#141925] hover:bg-[#1C2436] border border-[#2A344B] text-[#E6EAF2] text-[13px] font-medium flex items-center gap-2"
              >
                <FileUp className="w-4 h-4 text-cyan-400" />
                Bulk Import (.txt)
              </button>
            </div>
          </div>
        ) : (
          <table className="w-full border-collapse text-left">
            <thead className="sticky top-0 z-10 bg-[#0F131C] border-b border-[#1E2433] text-[11.5px] font-medium text-[#7F8BA3]">
              <tr>
                <th className="py-2.5 pl-4 pr-2 w-10">
                  <button
                    type="button"
                    onClick={handleToggleAllFiltered}
                    className="text-[#8894AC] hover:text-cyan-400 flex items-center"
                    title={allFilteredSelected ? "Deselect all" : "Select all"}
                  >
                    {allFilteredSelected ? (
                      <CheckSquare className="w-4 h-4 text-cyan-400" />
                    ) : (
                      <Square className="w-4 h-4" />
                    )}
                  </button>
                </th>
                <th className="py-2.5 px-2">Account</th>
                <th className="py-2.5 px-2 w-36">Status</th>
                <th className="py-2.5 px-2 w-28">Group</th>
                <th className="py-2.5 px-2">Notes</th>
                <th className="py-2.5 pl-2 pr-4 w-36 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#171C28] text-[13px]">
              {filtered.map((acc) => {
                const checked = selectedIds.has(acc.id);
                const status = presenceLabel(acc);
                return (
                  <tr
                    key={acc.id}
                    onClick={() => onToggleSelect(acc.id)}
                    className={`group cursor-pointer transition-colors ${
                      checked
                        ? "bg-cyan-500/[0.08] hover:bg-cyan-500/[0.11]"
                        : "hover:bg-[#121723]"
                    }`}
                  >
                    <td className="py-2.5 pl-4 pr-2">
                      {checked ? (
                        <CheckSquare className="w-4 h-4 text-cyan-400" />
                      ) : (
                        <Square className="w-4 h-4 text-[#4B566B] group-hover:text-[#7E8BA3]" />
                      )}
                    </td>
                    <td className="py-2.5 px-2">
                      <div className="flex items-center gap-2.5 min-w-0">
                        {acc.avatarUrl ? (
                          <img
                            src={acc.avatarUrl}
                            alt={acc.username}
                            className="w-8 h-8 rounded-md bg-[#182030] border border-[#252F44] object-cover shrink-0"
                          />
                        ) : (
                          <div className="w-8 h-8 rounded-md bg-[#182030] border border-[#252F44] flex items-center justify-center text-[12px] font-semibold text-cyan-300 shrink-0">
                            {acc.username.slice(0, 2).toUpperCase()}
                          </div>
                        )}
                        <div className="min-w-0">
                          <div className="font-medium text-[#F1F5F9] truncate leading-tight">
                            {acc.displayName}
                          </div>
                          <div className="text-[11.5px] text-[#7D89A0] truncate leading-tight">
                            @{acc.username} ·{" "}
                            <span className="font-mono tabular-nums text-[#647088]">
                              {acc.userId}
                            </span>
                          </div>
                        </div>
                      </div>
                    </td>
                    <td className="py-2.5 px-2">
                      <div className="flex items-center gap-1.5 min-w-0">
                        <span className={`w-2 h-2 rounded-full shrink-0 ${status.dotClass}`} />
                        <span className={`text-[12px] truncate ${status.textClass}`}>
                          {status.text}
                        </span>
                      </div>
                    </td>
                    <td className="py-2.5 px-2">
                      <span className="inline-flex px-2 py-0.5 rounded bg-[#161D2C] border border-[#252E42] text-[11.5px] text-[#B8C3D9]">
                        {acc.group}
                      </span>
                    </td>
                    <td className="py-2.5 px-2 text-[12.5px] text-[#8B97AE] max-w-[200px] truncate">
                      {acc.notes || <span className="text-[#4B5569]">—</span>}
                    </td>
                    <td
                      className="py-2.5 pl-2 pr-4 text-right"
                      onClick={(e) => e.stopPropagation()}
                    >
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          disabled={launching}
                          onClick={() => onLaunchSelected([acc.id])}
                          className="h-7 px-2.5 rounded bg-[#152430] hover:bg-cyan-500 hover:text-[#071018] text-cyan-300 border border-cyan-500/30 text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors disabled:opacity-45"
                          title={`Launch ${acc.username} directly`}
                        >
                          <Play className="w-3 h-3 fill-current" />
                          Join
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            setEditingAcc(acc);
                            setEditGroup(acc.group);
                            setEditNotes(acc.notes);
                          }}
                          className="h-7 w-7 rounded hover:bg-[#1E2638] text-[#8692AA] hover:text-[#E6EAF2] inline-flex items-center justify-center"
                          title="Edit group & notes"
                        >
                          <Pencil className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => onRemoveAccount(acc.id)}
                          className="h-7 w-7 rounded hover:bg-rose-500/15 text-[#8692AA] hover:text-rose-400 inline-flex items-center justify-center"
                          title="Remove account"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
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

      {/* Docked Launch Bar */}
      <section className="shrink-0 border-t border-[#1E2433] bg-[#0D1017] p-4 space-y-3">
        {/* Live Launch Progress Strip */}
        {launchProgress && (
          <div
            className={`flex items-center justify-between gap-3 px-3 py-2 rounded-md border text-[12px] ${
              launchProgress.status === "error"
                ? "bg-rose-950/35 border-rose-500/35 text-rose-200"
                : launchProgress.status === "launched"
                ? "bg-emerald-950/30 border-emerald-500/30 text-emerald-200"
                : "bg-cyan-950/35 border-cyan-500/35 text-cyan-100"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0">
              {launchProgress.status === "launching" && (
                <Loader2 className="w-3.5 h-3.5 animate-spin text-cyan-400 shrink-0" />
              )}
              {launchProgress.status === "launched" && (
                <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
              )}
              {launchProgress.status === "error" && (
                <AlertTriangle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
              )}
              <span className="truncate">{launchProgress.message}</span>
            </div>
            <span className="font-mono tabular-nums text-[11.5px] shrink-0 opacity-85">
              {launchProgress.index} / {launchProgress.total}
            </span>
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
                    className="w-7 h-7 rounded bg-[#182030] border border-[#252D3F] object-cover shrink-0"
                  />
                )}
                <div className="min-w-0">
                  <div className="text-[12.5px] font-semibold text-[#F1F5F9] truncate">
                    {placeInfo.name}
                  </div>
                  <div className="text-[11px] text-[#8390A8]">
                    by {placeInfo.creatorName} ·{" "}
                    <span className="font-mono tabular-nums text-emerald-400">
                      {placeInfo.playing.toLocaleString()} playing
                    </span>
                  </div>
                </div>
              </>
            ) : (
              <span className="text-[12px] text-[#7D89A0]">
                Supports Place ID, Game URL, Server Job ID, or{" "}
                <code className="font-mono text-[11px] text-cyan-300/90">roblox.com/share?code=...</code>
              </span>
            )}
          </div>

          <div className="flex items-center gap-2.5">
            <label
              className="flex items-center gap-1.5 text-[11.5px] text-[#CBD5E1] cursor-pointer select-none px-2 py-1 rounded bg-[#121621] border border-[#252D3F]"
              title="Automatically relaunch any client launched in this batch if it disconnects or closes unexpectedly"
            >
              <input
                type="checkbox"
                checked={autoRejoinLaunch}
                onChange={(e) => onAutoRejoinLaunchChange(e.target.checked)}
                className="w-3.5 h-3.5 accent-cyan-400"
              />
              <RotateCcw className="w-3 h-3 text-cyan-400" />
              Auto-Rejoin
            </label>

            {presets.length > 0 && (
              <select
                defaultValue=""
                onChange={(e) => {
                  const p = presets.find((x) => x.id === e.target.value);
                  if (p) onApplyPreset(p);
                  e.target.value = "";
                }}
                className="h-7 px-2 rounded bg-[#121621] border border-[#252D3F] text-[11.5px] text-[#CBD5E1]"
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
                  className="h-7 w-36 px-2 rounded bg-[#121621] border border-cyan-500/50 text-[11.5px] text-[#E6EAF2]"
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleConfirmPreset();
                    if (e.key === "Escape") setSavingPresetMode(false);
                  }}
                  autoFocus
                />
                <button
                  type="button"
                  onClick={handleConfirmPreset}
                  className="h-7 px-2 rounded bg-cyan-500 text-[#071018] text-[11.5px] font-semibold"
                >
                  Save
                </button>
                <button
                  type="button"
                  onClick={() => setSavingPresetMode(false)}
                  className="h-7 w-7 rounded bg-[#182030] text-[#94A0B8] flex items-center justify-center"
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
                className="h-7 px-2.5 rounded bg-[#141925] hover:bg-[#1B2233] border border-[#252D3F] text-[11.5px] text-[#B8C3D9] flex items-center gap-1 disabled:opacity-40"
              >
                <BookmarkPlus className="w-3.5 h-3.5 text-cyan-400" />
                Save Preset
              </button>
            )}
          </div>
        </div>

        {/* Inputs + Launch Action */}
        <div className="grid grid-cols-12 gap-2.5 items-end">
          <div className="col-span-3">
            <label className="block text-[11px] font-medium text-[#8894AC] mb-1">
              Place ID or Game URL
            </label>
            <div className="flex">
              <input
                type="text"
                value={placeId}
                onChange={(e) => onPlaceIdChange(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && onLookupPlace()}
                placeholder="e.g. 2753915549"
                className="w-full h-9 px-2.5 rounded-l-md bg-[#121621] border border-[#252D3F] font-mono text-[12.5px] text-[#F1F5F9] placeholder:text-[#5B677E]"
              />
              <button
                type="button"
                onClick={onLookupPlace}
                disabled={loadingPlaceInfo || !placeId.trim()}
                className="h-9 px-2.5 rounded-r-md bg-[#182030] hover:bg-[#212C42] border border-l-0 border-[#252D3F] text-[#CBD5E1] disabled:opacity-45"
                title="Fetch game title & icon"
              >
                {loadingPlaceInfo ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-cyan-400" />
                ) : (
                  <Search className="w-3.5 h-3.5" />
                )}
              </button>
            </div>
          </div>

          <div className="col-span-3">
            <label className="flex items-center gap-1 text-[11px] font-medium text-[#8894AC] mb-1">
              <Hash className="w-3 h-3" /> Server Job ID (Optional)
            </label>
            <input
              type="text"
              value={jobId}
              onChange={(e) => onJobIdChange(e.target.value)}
              placeholder="xxxxxxxx-xxxx-xxxx-..."
              className="w-full h-9 px-2.5 rounded-md bg-[#121621] border border-[#252D3F] font-mono text-[12px] text-[#F1F5F9] placeholder:text-[#5B677E]"
            />
          </div>

          <div className="col-span-3">
            <label className="flex items-center gap-1 text-[11px] font-medium text-[#8894AC] mb-1">
              <Link2 className="w-3 h-3" /> Private Server / Share Link
            </label>
            <div className="flex">
              <input
                type="text"
                value={privateServerLink}
                onChange={(e) => onPrivateServerLinkChange(e.target.value)}
                placeholder="roblox.com/share?code=... or privateServerLinkCode"
                className={`w-full h-9 px-2.5 bg-[#121621] border border-[#252D3F] text-[12px] text-[#F1F5F9] placeholder:text-[#5B677E] ${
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
                  className="h-9 px-2.5 rounded-r-md bg-cyan-500/20 hover:bg-cyan-500/30 border border-l-0 border-cyan-500/40 text-cyan-200 text-[11px] font-medium flex items-center gap-1 shrink-0"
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
            <label className="flex items-center gap-1 text-[11px] font-medium text-[#8894AC] mb-1">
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
              className="w-full h-9 px-2 rounded-md bg-[#121621] border border-[#252D3F] font-mono tabular-nums text-[12px] text-[#F1F5F9]"
            />
          </div>

          <div className="col-span-2">
            <button
              type="button"
              disabled={launching || selectedIds.size === 0}
              onClick={() => onLaunchSelected()}
              className="w-full h-9 px-3 rounded-md bg-cyan-500 hover:bg-cyan-400 disabled:bg-[#1E2636] disabled:text-[#66738A] text-[#071018] text-[13px] font-semibold flex items-center justify-center gap-1.5 transition-colors"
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
      </section>

      {/* Add Account via Cookie Modal */}
      {cookieModalOpen && (
        <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
          <div className="w-full max-w-lg rounded-xl bg-[#10141E] border border-[#283248] shadow-2xl">
            <div className="px-5 py-3.5 border-b border-[#1E2433] flex items-center justify-between">
              <h2 className="text-[14px] font-semibold text-[#F8FAFC]">
                Add Account via .ROBLOSECURITY Cookie
              </h2>
              <button
                type="button"
                onClick={() => setCookieModalOpen(false)}
                className="text-[#7D89A0] hover:text-[#E6EAF2]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <form onSubmit={handleSubmitCookie} className="p-5 space-y-3.5">
              <div>
                <label className="block text-[12px] font-medium text-[#A6B2C7] mb-1">
                  .ROBLOSECURITY Cookie
                </label>
                <textarea
                  rows={4}
                  value={cookieInput}
                  onChange={(e) => setCookieInput(e.target.value)}
                  placeholder="_|WARNING:-DO-NOT-SHARE-THIS..."
                  className="w-full p-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] font-mono text-[12px] text-[#E6EAF2] placeholder:text-[#525E75] resize-none"
                  required
                />
                <p className="mt-1 text-[11.5px] text-[#7D89A0]">
                  Encrypted immediately using Windows DPAPI (bound to your local Windows account).
                </p>
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[12px] font-medium text-[#A6B2C7] mb-1">
                    Group
                  </label>
                  <input
                    type="text"
                    value={cookieGroup}
                    onChange={(e) => setCookieGroup(e.target.value)}
                    placeholder="Default"
                    className="w-full h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] text-[12.5px] text-[#E6EAF2]"
                  />
                </div>
                <div>
                  <label className="block text-[12px] font-medium text-[#A6B2C7] mb-1">
                    Notes (Optional)
                  </label>
                  <input
                    type="text"
                    value={cookieNotes}
                    onChange={(e) => setCookieNotes(e.target.value)}
                    placeholder="e.g. Main / Farming Alt #1"
                    className="w-full h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] text-[12.5px] text-[#E6EAF2]"
                  />
                </div>
              </div>
              <div className="pt-2 flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setCookieModalOpen(false)}
                  className="h-8 px-3.5 rounded-md bg-[#182030] hover:bg-[#222C42] text-[12.5px] text-[#CBD5E1]"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={addingCookie || !cookieInput.trim()}
                  className="h-8 px-4 rounded-md bg-cyan-500 hover:bg-cyan-400 text-[#071018] text-[12.5px] font-semibold flex items-center gap-1.5 disabled:opacity-50"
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
          <div className="w-full max-w-xl rounded-xl bg-[#10141E] border border-[#283248] shadow-2xl">
            <div className="px-5 py-3.5 border-b border-[#1E2433] flex items-center justify-between">
              <h2 className="text-[14px] font-semibold text-[#F8FAFC]">
                Bulk Import Accounts (.ROBLOSECURITY List)
              </h2>
              <button
                type="button"
                disabled={bulkRunning}
                onClick={() => setBulkModalOpen(false)}
                className="text-[#7D89A0] hover:text-[#E6EAF2] disabled:opacity-40"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <form onSubmit={handleSubmitBulk} className="p-5 space-y-3.5">
              <div className="flex items-center justify-between gap-2">
                <p className="text-[12px] text-[#8E9BB3]">
                  Paste one cookie per line (supports <code className="font-mono text-cyan-300">_|WARNING:...</code>,{" "}
                  <code className="font-mono">user:cookie</code>, or <code className="font-mono">user:pass:cookie</code>).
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
                  className="h-7 px-2.5 rounded bg-[#182030] hover:bg-[#222C42] border border-[#2A354D] text-[11.5px] text-[#E6EAF2] flex items-center gap-1 shrink-0"
                >
                  <FileUp className="w-3.5 h-3.5 text-cyan-400" />
                  Load .txt
                </button>
              </div>

              <textarea
                rows={7}
                value={bulkText}
                onChange={(e) => setBulkText(e.target.value)}
                placeholder={"_|WARNING:-DO-NOT-SHARE-THIS...\n_|WARNING:-DO-NOT-SHARE-THIS..."}
                className="w-full p-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] font-mono text-[11.5px] text-[#E6EAF2] placeholder:text-[#525E75] resize-none"
                disabled={bulkRunning}
              />

              <div className="flex items-center gap-3">
                <label className="text-[12px] text-[#A6B2C7] shrink-0">Assign Group:</label>
                <input
                  type="text"
                  value={bulkGroup}
                  onChange={(e) => setBulkGroup(e.target.value)}
                  className="h-8 w-44 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] text-[12.5px] text-[#E6EAF2]"
                  disabled={bulkRunning}
                />
              </div>

              {bulkRunning && bulkProgress && (
                <div className="px-3 py-2 rounded-md bg-cyan-950/35 border border-cyan-500/35 text-[12px] text-cyan-100 flex items-center justify-between">
                  <span className="flex items-center gap-2">
                    <Loader2 className="w-3.5 h-3.5 animate-spin text-cyan-400" />
                    Validating account {bulkProgress.index} of {bulkProgress.total}...
                  </span>
                  <span className="font-mono tabular-nums text-[11.5px]">
                    +{bulkProgress.added} added · {bulkProgress.updated} updated · {bulkProgress.failed} failed
                  </span>
                </div>
              )}

              {bulkResult && !bulkRunning && (
                <div className="p-3 rounded-md bg-[#0D1420] border border-[#253147] text-[12px] space-y-1.5">
                  <div className="font-medium text-[#F1F5F9]">
                    Import complete: <span className="text-emerald-400">{bulkResult.added} added</span>,{" "}
                    <span className="text-cyan-300">{bulkResult.updated} updated</span>,{" "}
                    <span className="text-rose-400">{bulkResult.failed} failed</span>
                  </div>
                  {bulkResult.errors.length > 0 && (
                    <div className="max-h-24 overflow-y-auto font-mono text-[11px] text-rose-300/90 space-y-0.5">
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
                  className="h-8 px-3.5 rounded-md bg-[#182030] hover:bg-[#222C42] text-[12.5px] text-[#CBD5E1] disabled:opacity-45"
                >
                  Close
                </button>
                <button
                  type="submit"
                  disabled={bulkRunning || !bulkText.trim()}
                  className="h-8 px-4 rounded-md bg-cyan-500 hover:bg-cyan-400 text-[#071018] text-[12.5px] font-semibold flex items-center gap-1.5 disabled:opacity-50"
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
          <div className="w-full max-w-md rounded-xl bg-[#10141E] border border-[#283248] shadow-2xl">
            <div className="px-5 py-3.5 border-b border-[#1E2433] flex items-center justify-between">
              <h2 className="text-[14px] font-semibold text-[#F8FAFC]">
                Edit @{editingAcc.username}
              </h2>
              <button
                type="button"
                onClick={() => setEditingAcc(null)}
                className="text-[#7D89A0] hover:text-[#E6EAF2]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <form onSubmit={handleSaveEdit} className="p-5 space-y-3.5">
              <div>
                <label className="block text-[12px] font-medium text-[#A6B2C7] mb-1">
                  Group
                </label>
                <input
                  type="text"
                  value={editGroup}
                  onChange={(e) => setEditGroup(e.target.value)}
                  className="w-full h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] text-[12.5px] text-[#E6EAF2]"
                />
              </div>
              <div>
                <label className="block text-[12px] font-medium text-[#A6B2C7] mb-1">
                  Notes
                </label>
                <input
                  type="text"
                  value={editNotes}
                  onChange={(e) => setEditNotes(e.target.value)}
                  placeholder="Optional note for this account"
                  className="w-full h-9 px-2.5 rounded-md bg-[#0B0E15] border border-[#252D3F] text-[12.5px] text-[#E6EAF2]"
                />
              </div>
              <div className="pt-2 flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setEditingAcc(null)}
                  className="h-8 px-3.5 rounded-md bg-[#182030] hover:bg-[#222C42] text-[12.5px] text-[#CBD5E1]"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  className="h-8 px-4 rounded-md bg-cyan-500 hover:bg-cyan-400 text-[#071018] text-[12.5px] font-semibold"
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
