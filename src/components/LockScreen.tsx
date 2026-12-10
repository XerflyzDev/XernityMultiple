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
    <div className="h-screen w-screen bg-[#0B0D12] text-[#E6EAF2] flex items-center justify-center p-6 select-none">
      <div className="w-full max-w-sm rounded-xl bg-[#0F131C] border border-[#242D42] p-6 shadow-2xl">
        <div className="flex items-center gap-3 mb-5">
          <div className="w-10 h-10 rounded-lg bg-[#111827] border border-cyan-500/40 flex items-center justify-center">
            <Lock className="w-4 h-4 text-cyan-400" />
          </div>
          <div>
            <h1 className="text-[15px] font-semibold text-[#F8FAFC] tracking-[-0.02em]">
              XernityMultiple Locked
            </h1>
            <p className="text-[12px] text-[#8490A7]">
              Enter your Master Password to access accounts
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
              className="w-full h-10 px-3 rounded-md bg-[#0B0E15] border border-[#283248] text-[13px] text-[#F8FAFC] placeholder:text-[#5B677E] focus:border-cyan-500/60"
            />
          </div>

          {error && (
            <div className="flex items-center gap-2 px-3 py-2 rounded-md bg-rose-950/40 border border-rose-500/35 text-[12px] text-rose-200">
              <AlertTriangle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          <button
            type="submit"
            disabled={busy || !password}
            className="w-full h-9 rounded-md bg-cyan-500 hover:bg-cyan-400 text-[#071018] text-[13px] font-semibold flex items-center justify-center gap-1.5 transition-colors disabled:opacity-45"
          >
            {busy ? "Verifying..." : "Unlock"}
            <ArrowRight className="w-4 h-4" />
          </button>
        </form>
      </div>
    </div>
  );
};
