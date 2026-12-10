import React, { useState } from "react";
import { Lock, ArrowRight, AlertTriangle } from "lucide-react";

interface LockScreenProps {
  onUnlock: (password: string) => Promise<void>;
}

export const LockScreen: React.FC<LockScreenProps> = ({ onUnlock }) => {
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password) return;
    setBusy(true);
    setError(null);
    try {
      await onUnlock(password);
      setPassword("");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="h-screen w-screen bg-background text-foreground flex items-center justify-center p-6 select-none">
      <div className="w-full max-w-sm rounded-xl bg-card border border-border p-6 shadow-xl">
        <div className="flex items-center gap-3 mb-5">
          <div className="w-10 h-10 rounded-lg bg-secondary border border-border flex items-center justify-center">
            <Lock className="w-4 h-4 text-foreground" />
          </div>
          <div>
            <h1 className="text-[15px] font-semibold text-foreground tracking-[-0.02em]">
              XernityMultiple Locked
            </h1>
            <p className="text-[12px] text-muted-foreground">
              Enter your Master Password to continue
            </p>
          </div>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3.5">
          <div>
            <input
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Master Password"
              autoFocus
              className="w-full h-10 px-3 rounded-md bg-background border border-input text-[13px] text-foreground placeholder:text-muted-foreground focus:border-ring"
            />
          </div>

          {error && (
            <div className="flex items-center gap-2 px-3 py-2 rounded-md bg-destructive/10 border border-destructive/40 text-[12px] text-destructive">
              <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          <button
            type="submit"
            disabled={busy || !password}
            className="w-full h-9 rounded-md bg-primary hover:opacity-90 text-primary-foreground text-[13px] font-medium flex items-center justify-center gap-1.5 transition-opacity disabled:opacity-40"
          >
            {busy ? "Verifying..." : "Unlock"}
            <ArrowRight className="w-4 h-4" />
          </button>
        </form>
      </div>
    </div>
  );
};
