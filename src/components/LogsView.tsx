import React, { useEffect, useMemo, useState } from "react";
import {
  ScrollText,
  Download,
  Trash2,
  Search,
  AlertTriangle,
  X,
} from "lucide-react";
import type { LogCategory, LogEntry, LogLevel } from "../types";

interface LogsViewProps {
  logs: LogEntry[];
  onExport: () => Promise<void>;
  onClear: () => Promise<void>;
}

type CategoryFilter = "all" | LogCategory;

const CATEGORIES: { id: CategoryFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "launch", label: "Launch" },
  { id: "disconnect", label: "Disconnect" },
  { id: "rejoin", label: "Rejoin" },
  { id: "queue", label: "Queue" },
  { id: "memory", label: "Memory" },
  { id: "account", label: "Account" },
  { id: "system", label: "System" },
];

function formatLocalTimestamp(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const min = String(d.getMinutes()).padStart(2, "0");
  const ss = String(d.getSeconds()).padStart(2, "0");
  return `${mm}/${dd} ${hh}:${min}:${ss}`;
}

function levelDotClass(level: LogLevel): string {
  switch (level) {
    case "success":
      return "bg-emerald-500";
    case "warn":
      return "bg-amber-500";
    case "error":
      return "bg-destructive";
    default:
      return "bg-muted-foreground/60";
  }
}

function levelLabel(level: LogLevel): string {
  switch (level) {
    case "success":
      return "Success";
    case "warn":
      return "Warning";
    case "error":
      return "Error";
    default:
      return "Info";
  }
}

function categoryBadgeClass(category: LogCategory): string {
  switch (category) {
    case "disconnect":
      return "bg-amber-500/10 text-amber-600 dark:text-amber-400 border-amber-500/25";
    case "rejoin":
      return "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border-emerald-500/25";
    default:
      return "bg-secondary text-secondary-foreground border-border";
  }
}

export const LogsView: React.FC<LogsViewProps> = ({ logs, onExport, onClear }) => {
  const [categoryFilter, setCategoryFilter] = useState<CategoryFilter>("all");
  const [warnErrorOnly, setWarnErrorOnly] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [confirmClear, setConfirmClear] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [clearing, setClearing] = useState(false);

  useEffect(() => {
    if (logs.length === 0 && confirmClear) {
      setConfirmClear(false);
    }
  }, [logs.length, confirmClear]);

  useEffect(() => {
    if (!confirmClear) return;
    const t = setTimeout(() => setConfirmClear(false), 4500);
    return () => clearTimeout(t);
  }, [confirmClear]);

  const stats = useMemo(() => {
    let launches = 0;
    let disconnects = 0;
    let rejoins = 0;
    let errors = 0;
    for (const entry of logs) {
      if (entry.category === "launch" && entry.level === "success") launches++;
      if (entry.category === "disconnect") disconnects++;
      if (entry.category === "rejoin" && entry.level === "success") rejoins++;
      if (entry.level === "error") errors++;
    }
    return {
      total: logs.length,
      launches,
      disconnects,
      rejoins,
      errors,
    };
  }, [logs]);

  const filteredLogs = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const qNoAt = q.startsWith("@") ? q.slice(1) : q;
    return logs.filter((entry) => {
      if (categoryFilter !== "all" && entry.category !== categoryFilter) {
        return false;
      }
      if (warnErrorOnly && entry.level !== "warn" && entry.level !== "error") {
        return false;
      }
      if (q) {
        const matchUser = entry.username
          ? entry.username.toLowerCase().includes(qNoAt)
          : false;
        const matchPlace = entry.placeId
          ? entry.placeId.toLowerCase().includes(q)
          : false;
        const matchMsg = entry.message.toLowerCase().includes(q);
        if (!matchUser && !matchPlace && !matchMsg) {
          return false;
        }
      }
      return true;
    });
  }, [logs, categoryFilter, warnErrorOnly, searchQuery]);

  const handleExportClick = async () => {
    setExporting(true);
    try {
      await onExport();
    } finally {
      setExporting(false);
    }
  };

  const handleClearClick = async () => {
    if (!confirmClear) {
      setConfirmClear(true);
      return;
    }
    setClearing(true);
    try {
      await onClear();
      setConfirmClear(false);
    } finally {
      setClearing(false);
    }
  };

  const hasActiveFilters =
    categoryFilter !== "all" || warnErrorOnly || searchQuery.trim().length > 0;

  return (
    <div className="flex flex-col h-full min-h-0">
      {/* Header */}
      <header className="h-14 px-5 border-b border-border bg-background flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3 min-w-0">
          <h1 className="text-[15px] font-semibold tracking-[-0.025em] text-foreground truncate">
            Activity Logs
          </h1>
          <span className="px-2 py-0.5 rounded-md bg-secondary border border-border font-mono tabular-nums text-[11.5px] text-secondary-foreground shrink-0">
            {hasActiveFilters
              ? `${filteredLogs.length} / ${logs.length}`
              : `${logs.length} events`}
          </span>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            disabled={logs.length === 0 || exporting}
            onClick={handleExportClick}
            className="h-8 px-2.5 rounded-md bg-card hover:bg-secondary border border-border text-[12px] font-medium text-foreground flex items-center gap-1.5 transition-colors disabled:opacity-40"
            title="Download full activity log as a readable .txt file"
          >
            <Download className="w-3.5 h-3.5" />
            {exporting ? "Exporting..." : "Export .txt"}
          </button>

          <button
            type="button"
            disabled={logs.length === 0 || clearing}
            onClick={handleClearClick}
            className={`h-8 px-2.5 rounded-md border text-[12px] font-medium flex items-center gap-1.5 transition-colors disabled:opacity-40 ${
              confirmClear
                ? "bg-destructive text-destructive-foreground border-destructive hover:opacity-90"
                : "bg-card hover:bg-secondary text-muted-foreground hover:text-foreground border-border"
            }`}
            title={
              confirmClear
                ? "Click again to permanently clear all activity logs"
                : "Clear all in-memory and persisted activity logs"
            }
          >
            <Trash2 className="w-3.5 h-3.5" />
            {clearing
              ? "Clearing..."
              : confirmClear
              ? "Confirm Clear"
              : "Clear"}
          </button>
        </div>
      </header>

      {/* Compact Stats Strip */}
      <div className="px-5 py-2.5 border-b border-border bg-surface-subtle shrink-0">
        <div className="grid grid-cols-5 gap-2.5">
          <div className="rounded-md border border-border bg-card px-3 py-2 flex items-center justify-between gap-2">
            <span className="text-[11.5px] text-muted-foreground truncate">
              Total Events
            </span>
            <span className="font-mono tabular-nums text-[13px] font-semibold text-foreground">
              {stats.total}
            </span>
          </div>
          <div className="rounded-md border border-border bg-card px-3 py-2 flex items-center justify-between gap-2">
            <span className="text-[11.5px] text-muted-foreground flex items-center gap-1.5 truncate">
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0" />
              Launches
            </span>
            <span className="font-mono tabular-nums text-[13px] font-semibold text-foreground">
              {stats.launches}
            </span>
          </div>
          <div className="rounded-md border border-border bg-card px-3 py-2 flex items-center justify-between gap-2">
            <span className="text-[11.5px] text-muted-foreground flex items-center gap-1.5 truncate">
              <span className="w-1.5 h-1.5 rounded-full bg-amber-500 shrink-0" />
              Disconnects
            </span>
            <span className="font-mono tabular-nums text-[13px] font-semibold text-foreground">
              {stats.disconnects}
            </span>
          </div>
          <div className="rounded-md border border-border bg-card px-3 py-2 flex items-center justify-between gap-2">
            <span className="text-[11.5px] text-muted-foreground flex items-center gap-1.5 truncate">
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0" />
              Rejoins
            </span>
            <span className="font-mono tabular-nums text-[13px] font-semibold text-foreground">
              {stats.rejoins}
            </span>
          </div>
          <div className="rounded-md border border-border bg-card px-3 py-2 flex items-center justify-between gap-2">
            <span className="text-[11.5px] text-muted-foreground flex items-center gap-1.5 truncate">
              <span className="w-1.5 h-1.5 rounded-full bg-destructive shrink-0" />
              Errors
            </span>
            <span
              className={`font-mono tabular-nums text-[13px] font-semibold ${
                stats.errors > 0 ? "text-destructive" : "text-foreground"
              }`}
            >
              {stats.errors}
            </span>
          </div>
        </div>
      </div>

      {/* Filter Toolbar */}
      <div className="px-5 py-2.5 border-b border-border bg-background flex flex-wrap items-center justify-between gap-2.5 shrink-0">
        <div className="flex items-center gap-1 flex-wrap">
          {CATEGORIES.map((cat) => {
            const active = categoryFilter === cat.id;
            return (
              <button
                key={cat.id}
                type="button"
                onClick={() => setCategoryFilter(cat.id)}
                className={`h-7 px-2.5 rounded-md text-[11.5px] font-medium border transition-colors ${
                  active
                    ? "bg-primary text-primary-foreground border-primary"
                    : "bg-card text-muted-foreground hover:text-foreground hover:bg-secondary border-border"
                }`}
              >
                {cat.label}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setWarnErrorOnly((v) => !v)}
            className={`h-7 px-2.5 rounded-md text-[11.5px] font-medium border flex items-center gap-1.5 transition-colors ${
              warnErrorOnly
                ? "bg-amber-500/15 text-amber-600 dark:text-amber-400 border-amber-500/40"
                : "bg-card text-muted-foreground hover:text-foreground hover:bg-secondary border-border"
            }`}
          >
            <AlertTriangle className="w-3.5 h-3.5" />
            Warn & Error only
          </button>

          <div className="relative w-56">
            <Search className="w-3.5 h-3.5 text-muted-foreground absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Filter @user, Place ID, message..."
              className="h-7 w-full pl-8 pr-7 rounded-md bg-card border border-border text-[12px] text-foreground placeholder:text-muted-foreground focus:outline-none focus:border-ring"
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => setSearchQuery("")}
                className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground"
                title="Clear search"
              >
                <X className="w-3 h-3" />
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Log Feed Table */}
      <div className="flex-1 min-h-0 overflow-y-auto px-5 py-3">
        {filteredLogs.length === 0 ? (
          <div className="h-full min-h-[260px] flex flex-col items-center justify-center text-center px-4">
            <div className="w-10 h-10 rounded-lg bg-secondary border border-border flex items-center justify-center text-muted-foreground mb-3">
              <ScrollText className="w-5 h-5" />
            </div>
            <p className="text-[13.5px] font-medium text-foreground">
              {logs.length === 0
                ? "No activity recorded yet"
                : "No logs match your filters"}
            </p>
            <p className="text-[12px] text-muted-foreground mt-1 max-w-sm">
              {logs.length === 0
                ? "Launches, disconnects, Auto-Rejoin recoveries, queue skips, and RAM cleanups will appear here live."
                : "Try selecting a different category, turning off Warn & Error only, or clearing your search."}
            </p>
            {hasActiveFilters && (
              <button
                type="button"
                onClick={() => {
                  setCategoryFilter("all");
                  setWarnErrorOnly(false);
                  setSearchQuery("");
                }}
                className="mt-3 h-8 px-3 rounded-md bg-secondary hover:bg-accent border border-border text-[12px] font-medium text-foreground transition-colors"
              >
                Reset Filters
              </button>
            )}
          </div>
        ) : (
          <div className="rounded-lg border border-border bg-card overflow-hidden">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="border-b border-border bg-surface-subtle text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                  <th className="py-2 pl-3.5 pr-3 w-[136px]">Time</th>
                  <th className="py-2 px-2.5 w-[108px]">Category</th>
                  <th className="py-2 px-2.5 w-[160px]">Account</th>
                  <th className="py-2 pl-2.5 pr-3.5">Event</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border text-[12.5px]">
                {filteredLogs.map((entry) => (
                  <tr
                    key={entry.id}
                    className="hover:bg-surface-subtle/80 transition-colors align-top"
                  >
                    <td
                      className="py-2 pl-3.5 pr-3 font-mono tabular-nums text-[11.5px] text-muted-foreground whitespace-nowrap"
                      title={`${new Date(entry.timestamp).toLocaleString()} (${levelLabel(
                        entry.level
                      )})`}
                    >
                      <span className="inline-flex items-center gap-2">
                        <span
                          className={`w-1.5 h-1.5 rounded-full shrink-0 ${levelDotClass(
                            entry.level
                          )}`}
                        />
                        {formatLocalTimestamp(entry.timestamp)}
                      </span>
                    </td>
                    <td className="py-2 px-2.5 whitespace-nowrap">
                      <span
                        className={`inline-flex items-center px-1.5 py-0.5 rounded border font-mono text-[10.5px] uppercase tracking-tight ${categoryBadgeClass(
                          entry.category
                        )}`}
                      >
                        {entry.category}
                      </span>
                    </td>
                    <td className="py-2 px-2.5 whitespace-nowrap">
                      {entry.username ? (
                        <span className="inline-flex items-center px-1.5 py-0.5 rounded bg-secondary border border-border font-mono text-[11px] text-foreground max-w-[148px] truncate">
                          @{entry.username}
                        </span>
                      ) : (
                        <span className="text-[11.5px] text-muted-foreground/50">
                          —
                        </span>
                      )}
                    </td>
                    <td className="py-2 pl-2.5 pr-3.5 leading-snug break-words">
                      <span
                        className={
                          entry.level === "error"
                            ? "text-destructive"
                            : "text-foreground"
                        }
                      >
                        {entry.message}
                      </span>
                      {entry.placeId && (
                        <span className="ml-2 inline-flex items-center px-1.5 py-0.5 rounded bg-surface-subtle border border-border font-mono tabular-nums text-[10.5px] text-muted-foreground">
                          Place {entry.placeId}
                        </span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};
