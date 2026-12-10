import React from "react";
import {
  AlertTriangle,
  ArrowDownToLine,
  ArrowRight,
  ExternalLink,
  Loader2,
  ShieldAlert,
  ShieldCheck,
  X,
} from "lucide-react";
import type { UpdateCheckResult, UpdateProgressEvent } from "../types";

interface UpdateModalProps {
  updateInfo: UpdateCheckResult;
  forced: boolean;
  progress: UpdateProgressEvent | null;
  installing: boolean;
  error: string | null;
  onInstallNow: () => void;
  onOpenGitHub: () => void;
  onClose?: () => void;
}

function formatVersion(version: string): string {
  return version.startsWith("v") || version.startsWith("V") ? version : `v${version}`;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  return `${mb.toFixed(2)} MB`;
}

function stageLabel(stage: UpdateProgressEvent["stage"]): string {
  switch (stage) {
    case "downloading":
      return "Downloading";
    case "verifying":
      return "Verifying SHA-256";
    case "installing":
      return "Installing";
    case "restarting":
      return "Restarting";
    case "error":
      return "Update Error";
  }
}

export const UpdateModal: React.FC<UpdateModalProps> = ({
  updateInfo,
  forced,
  progress,
  installing,
  error,
  onInstallNow,
  onOpenGitHub,
  onClose,
}) => {
  const showProgress =
    installing || (progress !== null && progress.stage !== "error");
  const isRestarting = progress?.stage === "restarting";
  const pct = Math.max(0, Math.min(100, progress?.percent ?? 0));

  const card = (
    <div
      className="w-full max-w-md rounded-xl bg-card border border-border p-6 shadow-2xl"
      onClick={(e) => e.stopPropagation()}
    >
      {/* Header */}
      <div className="flex items-start justify-between gap-3 mb-5">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-10 h-10 rounded-lg bg-secondary border border-border flex items-center justify-center shrink-0">
            {forced ? (
              <ShieldAlert className="w-4 h-4 text-foreground" />
            ) : (
              <ArrowDownToLine className="w-4 h-4 text-foreground" />
            )}
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h1 className="text-[15px] font-semibold text-foreground tracking-[-0.02em] truncate">
                {forced ? "Update Required" : "Update Available"}
              </h1>
              {forced && (
                <span className="px-1.5 py-0.5 rounded bg-destructive/10 border border-destructive/40 text-[10px] font-mono uppercase tracking-wide text-destructive shrink-0">
                  Required
                </span>
              )}
            </div>
            <p className="text-[12px] text-muted-foreground">
              {forced
                ? "Please update XernityMultiple to continue"
                : "A newer version of XernityMultiple is ready"}
            </p>
          </div>
        </div>

        {!forced && onClose && (
          <button
            type="button"
            onClick={onClose}
            disabled={installing}
            className="h-7 w-7 rounded-md bg-transparent hover:bg-secondary text-muted-foreground hover:text-foreground border border-transparent hover:border-border flex items-center justify-center transition-colors disabled:opacity-40"
            title="Close"
          >
            <X className="w-4 h-4" />
          </button>
        )}
      </div>

      {/* Version Transition Strip */}
      <div className="rounded-lg bg-secondary/60 border border-border px-3.5 py-2.5 mb-4 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 font-mono text-[12px]">
          <span className="text-muted-foreground">
            {formatVersion(updateInfo.currentVersion)}
          </span>
          <ArrowRight className="w-3.5 h-3.5 text-muted-foreground" />
          <span className="font-semibold text-foreground">
            {formatVersion(updateInfo.latestVersion)}
          </span>
        </div>
        <span className="flex items-center gap-1 text-[11px] text-muted-foreground">
          <ShieldCheck className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
          SHA-256 Verified
        </span>
      </div>

      {/* Release / Policy Message */}
      <p className="text-[12.5px] text-muted-foreground leading-relaxed mb-4">
        {updateInfo.message}
      </p>

      {/* Live Progress Panel */}
      {showProgress && progress && (
        <div className="rounded-lg bg-background border border-border p-3.5 mb-4 space-y-2">
          <div className="flex items-center justify-between gap-2 text-[11.5px]">
            <span className="font-medium text-foreground flex items-center gap-1.5">
              <Loader2 className="w-3.5 h-3.5 animate-spin text-foreground shrink-0" />
              {stageLabel(progress.stage)}
            </span>
            <span className="font-mono tabular-nums text-muted-foreground">
              {progress.stage === "downloading" && progress.totalBytes
                ? `${formatBytes(progress.downloadedBytes)} / ${formatBytes(
                    progress.totalBytes
                  )} (${pct}%)`
                : progress.stage === "downloading" && progress.downloadedBytes > 0
                ? formatBytes(progress.downloadedBytes)
                : `${pct}%`}
            </span>
          </div>

          <div className="h-1.5 w-full rounded-full bg-muted overflow-hidden">
            <div
              className="h-full bg-primary transition-all duration-150 ease-out"
              style={{ width: `${progress.stage === "verifying" && pct === 0 ? 12 : pct}%` }}
            />
          </div>

          <div className="text-[11px] text-muted-foreground truncate">
            {progress.message}
          </div>
        </div>
      )}

      {/* Error Banner */}
      {error && (
        <div className="flex items-start gap-2 px-3 py-2.5 rounded-md bg-destructive/10 border border-destructive/40 text-[12px] text-destructive mb-4">
          <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
          <span className="leading-snug break-words">{error}</span>
        </div>
      )}

      {/* Actions */}
      <div className="space-y-2">
        <button
          type="button"
          onClick={onInstallNow}
          disabled={installing || isRestarting}
          className="w-full h-9 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[13px] font-medium flex items-center justify-center gap-2 transition-opacity disabled:opacity-45"
        >
          {installing || isRestarting ? (
            <>
              <Loader2 className="w-4 h-4 animate-spin" />
              {isRestarting ? "Restarting..." : "Updating..."}
            </>
          ) : (
            <>
              <ArrowDownToLine className="w-4 h-4" />
              Update Now
            </>
          )}
        </button>

        <button
          type="button"
          onClick={onOpenGitHub}
          disabled={isRestarting}
          className="w-full h-9 rounded-md bg-secondary hover:bg-accent text-secondary-foreground border border-border text-[12.5px] font-medium flex items-center justify-center gap-1.5 transition-colors disabled:opacity-45"
        >
          <ExternalLink className="w-3.5 h-3.5" />
          Download from GitHub
        </button>
      </div>

      <p className="mt-3.5 text-[11px] text-muted-foreground text-center">
        Downloads directly from GitHub Releases and verifies SHA256SUMS.txt before replacing the app.
      </p>
    </div>
  );

  if (forced) {
    return (
      <div className="h-screen w-screen bg-background text-foreground flex items-center justify-center p-6 select-none">
        {card}
      </div>
    );
  }

  return (
    <div
      className="fixed inset-0 z-50 bg-background/80 backdrop-blur-sm text-foreground flex items-center justify-center p-6 select-none"
      onClick={() => {
        if (!installing && onClose) onClose();
      }}
    >
      {card}
    </div>
  );
};
