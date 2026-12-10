import React, { useState } from "react";
import {
  Search,
  Play,
  Copy,
  Trash2,
  Bookmark,
  Loader2,
  ArrowRight,
  Users,
  Wifi,
  Gauge,
} from "lucide-react";
import type { GamePreset, PublicServerItem, RecentPlace } from "../types";
import { api } from "../api";

interface ServersViewProps {
  currentPlaceId: string;
  selectedCount: number;
  presets: GamePreset[];
  recentPlaces: RecentPlace[];
  onSelectServerJob: (placeId: string, jobId: string) => void;
  onLaunchServerJob: (placeId: string, jobId: string) => void;
  onApplyPreset: (preset: GamePreset) => void;
  onRemovePreset: (id: string) => Promise<void>;
  onToast: (msg: string, tone?: "info" | "success" | "error") => void;
}

export const ServersView: React.FC<ServersViewProps> = ({
  currentPlaceId,
  selectedCount,
  presets,
  recentPlaces,
  onSelectServerJob,
  onLaunchServerJob,
  onApplyPreset,
  onRemovePreset,
  onToast,
}) => {
  const [placeInput, setPlaceInput] = useState(currentPlaceId);
  const [sortOrder, setSortOrder] = useState<"Asc" | "Desc">("Asc");
  const [excludeFull, setExcludeFull] = useState(true);
  const [servers, setServers] = useState<PublicServerItem[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const loadServers = async (
    append = false,
    overrideSort?: "Asc" | "Desc",
    overrideExcludeFull?: boolean,
    overridePlaceId?: string
  ) => {
    const effectivePlace = (overridePlaceId ?? placeInput).trim();
    if (!effectivePlace) return;
    const effectiveSort = overrideSort ?? sortOrder;
    const effectiveExclude = overrideExcludeFull ?? excludeFull;
    setLoading(true);
    try {
      const page = await api.fetchPublicServers(
        effectivePlace,
        append ? nextCursor : null,
        effectiveSort,
        effectiveExclude
      );
      setServers((prev) => (append ? [...prev, ...page.servers] : page.servers));
      setNextCursor(page.nextPageCursor);
      if (!append && page.servers.length === 0) {
        onToast("No public servers returned for this Place ID.", "info");
      }
    } catch (err) {
      onToast(String(err), "error");
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="flex flex-col h-full min-h-0">
      <header className="h-14 px-5 border-b border-border bg-background flex items-center justify-between gap-3 shrink-0">
        <h1 className="text-[15px] font-semibold tracking-[-0.025em] text-foreground">
          Servers & Presets
        </h1>
        <div className="flex items-center gap-2">
          {recentPlaces.length > 0 && (
            <select
              value=""
              onChange={(e) => {
                const pid = e.target.value;
                if (!pid) return;
                setPlaceInput(pid);
                setNextCursor(null);
                loadServers(false, sortOrder, excludeFull, pid);
              }}
              className="h-8 max-w-[190px] px-2.5 rounded-md bg-card border border-input text-[12px] text-foreground"
              title="Pick a remembered map to browse its public servers"
            >
              <option value="" disabled>
                Recent Maps ({recentPlaces.length})
              </option>
              {recentPlaces.map((rp) => (
                <option key={rp.placeId} value={rp.placeId}>
                  {rp.pinned ? "★ " : ""}
                  {rp.name} ({rp.placeId})
                </option>
              ))}
            </select>
          )}
          <input
            type="text"
            value={placeInput}
            onChange={(e) => setPlaceInput(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && loadServers(false)}
            placeholder="Place ID or Game URL"
            className="w-52 h-8 px-2.5 rounded-md bg-card border border-input font-mono text-[12.5px] text-foreground placeholder:text-muted-foreground"
          />
          <select
            value={sortOrder}
            onChange={(e) => {
              const nextSort = e.target.value === "Desc" ? "Desc" : "Asc";
              setSortOrder(nextSort);
              setNextCursor(null);
              if (servers.length > 0 && placeInput.trim()) {
                loadServers(false, nextSort, excludeFull);
              }
            }}
            className="h-8 px-2.5 rounded-md bg-card border border-input text-[12px] text-foreground"
            title="Server sort order"
          >
            <option value="Asc">Lowest Players</option>
            <option value="Desc">Highest Players</option>
          </select>
          <label
            className="h-8 px-2.5 rounded-md bg-card border border-input text-[12px] text-foreground inline-flex items-center gap-1.5 cursor-pointer select-none shrink-0"
            title="Hide full servers from results"
          >
            <input
              type="checkbox"
              checked={excludeFull}
              onChange={(e) => {
                const nextExclude = e.target.checked;
                setExcludeFull(nextExclude);
                setNextCursor(null);
                if (servers.length > 0 && placeInput.trim()) {
                  loadServers(false, sortOrder, nextExclude);
                }
              }}
              className="w-3.5 h-3.5 accent-foreground"
            />
            Exclude Full
          </label>
          <button
            type="button"
            disabled={loading || !placeInput.trim()}
            onClick={() => loadServers(false)}
            className="h-8 px-3 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[12px] font-medium flex items-center gap-1.5 transition-opacity disabled:opacity-40 shrink-0"
          >
            {loading ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Search className="w-3.5 h-3.5" />
            )}
            Fetch Servers
          </button>
        </div>
      </header>

      <div className="flex-1 min-h-0 grid grid-cols-12 divide-x divide-border">
        {/* Left: Live Public Servers */}
        <div className="col-span-8 flex flex-col min-h-0">
          <div className="px-5 py-2.5 border-b border-border bg-surface-subtle flex items-center justify-between text-[12px] text-muted-foreground">
            <span>Public Servers ({servers.length})</span>
            <span className="text-[11.5px]">
              Selected accounts ready:{" "}
              <strong className="font-mono text-foreground">{selectedCount}</strong>
            </span>
          </div>

          <div className="flex-1 overflow-y-auto">
            {servers.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center p-8 text-center">
                <p className="text-[13.5px] font-medium text-foreground">
                  Browse live servers for any Roblox experience
                </p>
                <p className="mt-1 text-[12.5px] text-muted-foreground max-w-sm">
                  Enter a Place ID above and click Fetch Servers to inspect player counts,
                  ping, FPS, and send all selected accounts into the exact same server Job ID.
                </p>
              </div>
            ) : (
              <>
                <table className="w-full border-collapse text-left">
                  <thead className="sticky top-0 bg-surface-subtle border-b border-border text-[11.5px] font-medium text-muted-foreground">
                    <tr>
                      <th className="py-2 pl-5 pr-2">Server Job ID</th>
                      <th className="py-2 px-2 w-28">
                        <span className="inline-flex items-center gap-1">
                          <Users className="w-3 h-3" /> Players
                        </span>
                      </th>
                      <th className="py-2 px-2 w-24">
                        <span className="inline-flex items-center gap-1">
                          <Wifi className="w-3 h-3" /> Ping
                        </span>
                      </th>
                      <th className="py-2 px-2 w-20">
                        <span className="inline-flex items-center gap-1">
                          <Gauge className="w-3 h-3" /> FPS
                        </span>
                      </th>
                      <th className="py-2 pl-2 pr-5 w-40 text-right">Action</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border text-[12.5px]">
                    {servers.map((srv) => (
                      <tr key={srv.id} className="hover:bg-muted/40 transition-colors">
                        <td className="py-2.5 pl-5 pr-2 font-mono text-[11.5px] text-foreground">
                          <div className="flex items-center gap-1.5">
                            <span className="truncate max-w-[200px]" title={srv.id}>
                              {srv.id}
                            </span>
                            <button
                              type="button"
                              onClick={() => {
                                navigator.clipboard.writeText(srv.id);
                                onToast("Copied Job ID to clipboard", "info");
                              }}
                              className="text-muted-foreground hover:text-foreground"
                              title="Copy Job ID"
                            >
                              <Copy className="w-3 h-3" />
                            </button>
                          </div>
                        </td>
                        <td className="py-2.5 px-2 font-mono tabular-nums text-foreground">
                          {srv.playing} / {srv.maxPlayers}
                        </td>
                        <td className="py-2.5 px-2 font-mono tabular-nums text-muted-foreground">
                          {srv.ping !== null ? `${srv.ping} ms` : "—"}
                        </td>
                        <td className="py-2.5 px-2 font-mono tabular-nums text-muted-foreground">
                          {srv.fps !== null ? srv.fps.toFixed(0) : "—"}
                        </td>
                        <td className="py-2.5 pl-2 pr-5 text-right">
                          <div className="inline-flex items-center gap-1.5">
                            <button
                              type="button"
                              onClick={() => onSelectServerJob(placeInput.trim(), srv.id)}
                              className="h-7 px-2 rounded bg-secondary hover:bg-accent border border-border text-[11.5px] text-secondary-foreground"
                            >
                              Use ID
                            </button>
                            <button
                              type="button"
                              disabled={selectedCount === 0}
                              onClick={() => onLaunchServerJob(placeInput.trim(), srv.id)}
                              className="h-7 px-2.5 rounded bg-primary hover:opacity-90 text-primary-foreground text-[11.5px] font-medium inline-flex items-center gap-1 disabled:opacity-35"
                            >
                              <Play className="w-3 h-3 fill-current" />
                              Join
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {nextCursor && (
                  <div className="p-3 text-center border-t border-border">
                    <button
                      type="button"
                      disabled={loading}
                      onClick={() => loadServers(true)}
                      className="h-8 px-4 rounded-md bg-secondary hover:bg-accent border border-border text-[12px] text-secondary-foreground"
                    >
                      {loading ? "Loading..." : "Load More Servers"}
                    </button>
                  </div>
                )}
              </>
            )}
          </div>
        </div>

        {/* Right: Saved Game Presets */}
        <div className="col-span-4 flex flex-col min-h-0 bg-surface-subtle">
          <div className="px-4 py-2.5 border-b border-border bg-surface-subtle flex items-center gap-2 text-[12px] text-muted-foreground">
            <Bookmark className="w-3.5 h-3.5 text-foreground" />
            <span>Saved Game Presets ({presets.length})</span>
          </div>

          <div className="flex-1 overflow-y-auto divide-y divide-border">
            {presets.length === 0 ? (
              <div className="p-6 text-center text-[12.5px] text-muted-foreground">
                No saved presets yet. Enter a Place ID or Private Server on the Accounts
                tab and click <strong className="text-foreground">Save Preset</strong>.
              </div>
            ) : (
              presets.map((p) => (
                <div
                  key={p.id}
                  className="p-3.5 hover:bg-muted/50 flex items-start justify-between gap-2 transition-colors"
                >
                  <div className="flex items-start gap-2.5 min-w-0">
                    {p.iconUrl ? (
                      <img
                        src={p.iconUrl}
                        alt={p.name}
                        className="w-9 h-9 rounded-md bg-card border border-border object-cover shrink-0"
                      />
                    ) : (
                      <div className="w-9 h-9 rounded-md bg-card border border-border flex items-center justify-center text-muted-foreground shrink-0">
                        <Bookmark className="w-4 h-4" />
                      </div>
                    )}
                    <div className="min-w-0">
                      <div className="text-[13px] font-medium text-foreground truncate">
                        {p.name}
                      </div>
                      <div className="font-mono text-[11px] text-muted-foreground truncate">
                        Place {p.placeId}
                      </div>
                      {p.privateServerLink && (
                        <div className="text-[11px] text-emerald-500 mt-0.5">
                          Private Server attached
                        </div>
                      )}
                      {p.jobId && (
                        <div className="font-mono text-[10.5px] text-muted-foreground truncate">
                          Job: {p.jobId}
                        </div>
                      )}
                    </div>
                  </div>
                  <div className="flex items-center gap-1 shrink-0">
                    <button
                      type="button"
                      onClick={() => onApplyPreset(p)}
                      className="h-7 px-2 rounded bg-secondary hover:bg-primary hover:text-primary-foreground text-secondary-foreground border border-border text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors"
                      title="Load preset into launcher"
                    >
                      Use <ArrowRight className="w-3 h-3" />
                    </button>
                    <button
                      type="button"
                      onClick={() => onRemovePreset(p.id)}
                      className="h-7 w-7 rounded hover:bg-destructive/15 text-muted-foreground hover:text-destructive inline-flex items-center justify-center"
                      title="Delete preset"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
