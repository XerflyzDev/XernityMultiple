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
import type { GamePreset, PublicServerItem } from "../types";
import { api } from "../api";

interface ServersViewProps {
  currentPlaceId: string;
  selectedCount: number;
  presets: GamePreset[];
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
  onSelectServerJob,
  onLaunchServerJob,
  onApplyPreset,
  onRemovePreset,
  onToast,
}) => {
  const [placeInput, setPlaceInput] = useState(currentPlaceId);
  const [servers, setServers] = useState<PublicServerItem[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const loadServers = async (append = false) => {
    if (!placeInput.trim()) return;
    setLoading(true);
    try {
      const page = await api.fetchPublicServers(
        placeInput.trim(),
        append ? nextCursor : null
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
      <header className="h-14 px-5 border-b border-[#1E2433] bg-[#0D1017] flex items-center justify-between gap-3 shrink-0">
        <h1 className="text-[15px] font-semibold tracking-[-0.02em] text-[#F8FAFC]">
          Public Server Browser & Presets
        </h1>
        <div className="flex items-center gap-2">
          <input
            type="text"
            value={placeInput}
            onChange={(e) => setPlaceInput(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && loadServers(false)}
            placeholder="Place ID or Game URL"
            className="w-64 h-8 px-2.5 rounded-md bg-[#121621] border border-[#252D3F] font-mono text-[12.5px] text-[#F1F5F9] placeholder:text-[#5C6880]"
          />
          <button
            type="button"
            disabled={loading || !placeInput.trim()}
            onClick={() => loadServers(false)}
            className="h-8 px-3 rounded-md bg-cyan-500 hover:bg-cyan-400 text-[#071018] text-[12px] font-semibold flex items-center gap-1.5 disabled:opacity-45"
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

      <div className="flex-1 min-h-0 grid grid-cols-12 divide-x divide-[#1E2433]">
        {/* Left: Live Public Servers */}
        <div className="col-span-8 flex flex-col min-h-0">
          <div className="px-5 py-2.5 border-b border-[#1E2433] bg-[#0F131C] flex items-center justify-between text-[12px] text-[#8894AC]">
            <span>Public Servers ({servers.length})</span>
            <span className="text-[11.5px]">
              Selected accounts ready:{" "}
              <strong className="font-mono text-cyan-300">{selectedCount}</strong>
            </span>
          </div>

          <div className="flex-1 overflow-y-auto">
            {servers.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center p-8 text-center">
                <p className="text-[13.5px] font-medium text-[#CBD5E1]">
                  Browse live servers for any Roblox experience
                </p>
                <p className="mt-1 text-[12.5px] text-[#7D89A0] max-w-sm">
                  Enter a Place ID above and click Fetch Servers to inspect player counts,
                  ping, FPS, and send all selected accounts into the exact same server Job ID.
                </p>
              </div>
            ) : (
              <>
                <table className="w-full border-collapse text-left">
                  <thead className="sticky top-0 bg-[#0F131C] border-b border-[#1E2433] text-[11.5px] font-medium text-[#7F8BA3]">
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
                  <tbody className="divide-y divide-[#171C28] text-[12.5px]">
                    {servers.map((srv) => (
                      <tr key={srv.id} className="hover:bg-[#121723]">
                        <td className="py-2.5 pl-5 pr-2 font-mono text-[11.5px] text-[#CBD5E1]">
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
                              className="text-[#69758C] hover:text-cyan-400"
                              title="Copy Job ID"
                            >
                              <Copy className="w-3 h-3" />
                            </button>
                          </div>
                        </td>
                        <td className="py-2.5 px-2 font-mono tabular-nums text-[#E6EAF2]">
                          {srv.playing} / {srv.maxPlayers}
                        </td>
                        <td className="py-2.5 px-2 font-mono tabular-nums text-[#9AA6BD]">
                          {srv.ping !== null ? `${srv.ping} ms` : "—"}
                        </td>
                        <td className="py-2.5 px-2 font-mono tabular-nums text-[#9AA6BD]">
                          {srv.fps !== null ? srv.fps.toFixed(0) : "—"}
                        </td>
                        <td className="py-2.5 pl-2 pr-5 text-right">
                          <div className="inline-flex items-center gap-1.5">
                            <button
                              type="button"
                              onClick={() => onSelectServerJob(placeInput.trim(), srv.id)}
                              className="h-7 px-2 rounded bg-[#141925] hover:bg-[#1E2638] border border-[#252D3F] text-[11.5px] text-[#CBD5E1]"
                            >
                              Use ID
                            </button>
                            <button
                              type="button"
                              disabled={selectedCount === 0}
                              onClick={() => onLaunchServerJob(placeInput.trim(), srv.id)}
                              className="h-7 px-2.5 rounded bg-cyan-500/15 hover:bg-cyan-500 hover:text-[#071018] border border-cyan-500/35 text-cyan-300 text-[11.5px] font-medium inline-flex items-center gap-1 disabled:opacity-40"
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
                  <div className="p-3 text-center border-t border-[#171C28]">
                    <button
                      type="button"
                      disabled={loading}
                      onClick={() => loadServers(true)}
                      className="h-8 px-4 rounded-md bg-[#141925] hover:bg-[#1C2436] border border-[#252D3F] text-[12px] text-[#CBD5E1]"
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
        <div className="col-span-4 flex flex-col min-h-0 bg-[#0C0F16]">
          <div className="px-4 py-2.5 border-b border-[#1E2433] bg-[#0F131C] flex items-center gap-2 text-[12px] text-[#8894AC]">
            <Bookmark className="w-3.5 h-3.5 text-cyan-400" />
            <span>Saved Game Presets ({presets.length})</span>
          </div>

          <div className="flex-1 overflow-y-auto divide-y divide-[#171C28]">
            {presets.length === 0 ? (
              <div className="p-6 text-center text-[12.5px] text-[#7D89A0]">
                No saved presets yet. Enter a Place ID or Private Server on the Accounts
                tab and click <strong>Save Preset</strong>.
              </div>
            ) : (
              presets.map((p) => (
                <div
                  key={p.id}
                  className="p-3.5 hover:bg-[#121723] flex items-start justify-between gap-2"
                >
                  <div className="flex items-start gap-2.5 min-w-0">
                    {p.iconUrl ? (
                      <img
                        src={p.iconUrl}
                        alt={p.name}
                        className="w-9 h-9 rounded bg-[#182030] border border-[#252D3F] object-cover shrink-0"
                      />
                    ) : (
                      <div className="w-9 h-9 rounded bg-[#182030] border border-[#252D3F] flex items-center justify-center text-cyan-400 shrink-0">
                        <Bookmark className="w-4 h-4" />
                      </div>
                    )}
                    <div className="min-w-0">
                      <div className="text-[13px] font-medium text-[#F1F5F9] truncate">
                        {p.name}
                      </div>
                      <div className="font-mono text-[11px] text-[#7D89A0] truncate">
                        Place {p.placeId}
                      </div>
                      {p.privateServerLink && (
                        <div className="text-[11px] text-emerald-400/90 mt-0.5">
                          Private Server attached
                        </div>
                      )}
                      {p.jobId && (
                        <div className="font-mono text-[10.5px] text-cyan-300/80 truncate">
                          Job: {p.jobId}
                        </div>
                      )}
                    </div>
                  </div>
                  <div className="flex items-center gap-1 shrink-0">
                    <button
                      type="button"
                      onClick={() => onApplyPreset(p)}
                      className="h-7 px-2 rounded bg-[#152430] hover:bg-cyan-500 hover:text-[#071018] text-cyan-300 border border-cyan-500/30 text-[11.5px] font-medium inline-flex items-center gap-1"
                      title="Load preset into launcher"
                    >
                      Use <ArrowRight className="w-3 h-3" />
                    </button>
                    <button
                      type="button"
                      onClick={() => onRemovePreset(p.id)}
                      className="h-7 w-7 rounded hover:bg-rose-500/15 text-[#7D89A0] hover:text-rose-400 inline-flex items-center justify-center"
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
