import React, { useEffect, useState } from "react";
import { Gauge, Moon, Sun, RefreshCw, Zap } from "lucide-react";
import { api } from "../api";
import { OptimizerApp } from "../types";

interface Props {
  notify: (msg: string, type?: "info" | "success" | "error") => void;
}

export const PerformanceOptimizerView: React.FC<Props> = ({ notify }) => {
  const [apps, setApps] = useState<OptimizerApp[]>([]);
  const [loading, setLoading] = useState(false);
  const [tab, setTab] = useState<"active" | "sleeping">("active");
  const [busyId, setBusyId] = useState<string | null>(null);

  const load = async () => {
    setLoading(true);
    try {
      const list = await api.scanOptimizer();
      setApps(list);
    } catch (e: any) {
      notify(`Optimizer scan failed: ${e}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const handleSleep = async (app: OptimizerApp) => {
    setBusyId(app.id);
    try {
      const res = await api.sleepApp(app);
      notify(res.message, res.success ? "success" : "error");
      await load();
    } catch (e: any) {
      notify(String(e), "error");
    } finally {
      setBusyId(null);
    }
  };

  const handleWake = async (app: OptimizerApp) => {
    setBusyId(app.id);
    try {
      const res = await api.wakeApp(app);
      notify(res.message, res.success ? "success" : "error");
      await load();
    } catch (e: any) {
      notify(String(e), "error");
    } finally {
      setBusyId(null);
    }
  };

  const activeApps = apps.filter((a) => a.status === "active");
  const sleepingApps = apps.filter((a) => a.status === "sleeping");
  const shown = tab === "active" ? activeApps : sleepingApps;
  const totalActiveMem = activeApps.reduce((acc, a) => acc + a.memoryMb, 0);

  return (
    <div className="space-y-4 h-full flex flex-col overflow-hidden">
      <div className="win-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-4">
          <div className="flex h-12 w-12 items-center justify-center rounded-xl bg-accent-500/10 text-accent-600 dark:text-accent-400">
            <Gauge className="h-6 w-6" />
          </div>
          <div>
            <h1 className="text-lg font-semibold">Performance Optimizer</h1>
            <p className="text-xs text-neutral-500 dark:text-neutral-400">
              Put background startup apps and non-essential services to sleep to boost boot speed &
              free RAM. Wake them up any time.
            </p>
          </div>
        </div>
        <button onClick={load} disabled={loading} className="win-btn-secondary">
          <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
          Rescan
        </button>
      </div>

      {/* Summary Row */}
      <div className="grid grid-cols-3 gap-3">
        <div className="win-card p-4">
          <div className="text-xs text-neutral-500">Active Background Items</div>
          <div className="text-2xl font-bold">{activeApps.length}</div>
        </div>
        <div className="win-card p-4">
          <div className="text-xs text-neutral-500">Sleeping Programs</div>
          <div className="text-2xl font-bold text-emerald-600 dark:text-emerald-400">
            {sleepingApps.length}
          </div>
        </div>
        <div className="win-card p-4">
          <div className="text-xs text-neutral-500">Active Background RAM</div>
          <div className="text-2xl font-bold text-accent-600 dark:text-accent-400">
            {totalActiveMem.toFixed(1)} MB
          </div>
        </div>
      </div>

      {/* Pivot Tabs + List */}
      <div className="win-card flex-1 flex flex-col overflow-hidden">
        <div className="flex items-center justify-between border-b border-black/5 dark:border-white/5 px-4 py-2.5">
          <div className="flex gap-2">
            <button
              onClick={() => setTab("active")}
              className={`rounded-md px-3 py-1.5 text-xs font-semibold transition-all ${
                tab === "active"
                  ? "bg-accent-500 text-white"
                  : "text-neutral-600 dark:text-neutral-300 hover:bg-black/5 dark:hover:bg-white/5"
              }`}
            >
              Active ({activeApps.length})
            </button>
            <button
              onClick={() => setTab("sleeping")}
              className={`rounded-md px-3 py-1.5 text-xs font-semibold transition-all ${
                tab === "sleeping"
                  ? "bg-accent-500 text-white"
                  : "text-neutral-600 dark:text-neutral-300 hover:bg-black/5 dark:hover:bg-white/5"
              }`}
            >
              Sleeping ({sleepingApps.length})
            </button>
          </div>
          <span className="text-xs text-neutral-400">
            Reversible state snapshots saved automatically
          </span>
        </div>

        <div className="flex-1 overflow-y-auto divide-y divide-black/5 dark:divide-white/5">
          {shown.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-neutral-400 gap-2 p-8">
              <Zap className="h-8 w-8 opacity-40" />
              <div className="text-sm">
                {tab === "sleeping"
                  ? "No programs are currently sleeping."
                  : "No active third-party background items found."}
              </div>
            </div>
          ) : (
            shown.map((app) => (
              <div
                key={app.id}
                className="flex items-center justify-between gap-4 px-4 py-3 hover:bg-black/[0.02] dark:hover:bg-white/[0.02]"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="font-medium text-sm truncate">{app.name}</span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                        app.impact === "High"
                          ? "bg-red-500/15 text-red-600 dark:text-red-400"
                          : app.impact === "Medium"
                          ? "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                          : "bg-neutral-500/15 text-neutral-600 dark:text-neutral-300"
                      }`}
                    >
                      {app.impact} Impact
                    </span>
                  </div>
                  <div className="text-xs text-neutral-500 dark:text-neutral-400 truncate">
                    {app.publisher} • {app.memoryMb > 0 ? `${app.memoryMb.toFixed(1)} MB RAM` : "Idle / Startup"}
                  </div>
                </div>

                {app.status === "active" ? (
                  <button
                    onClick={() => handleSleep(app)}
                    disabled={busyId === app.id}
                    className="win-btn-secondary text-xs py-1.5"
                  >
                    <Moon className="h-3.5 w-3.5 text-indigo-500" />
                    {busyId === app.id ? "Sleeping..." : "Put to Sleep"}
                  </button>
                ) : (
                  <button
                    onClick={() => handleWake(app)}
                    disabled={busyId === app.id}
                    className="win-btn-primary text-xs py-1.5"
                  >
                    <Sun className="h-3.5 w-3.5" />
                    {busyId === app.id ? "Waking..." : "Wake Up"}
                  </button>
                )}
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
};
