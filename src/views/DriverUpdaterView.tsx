import React, { useEffect, useMemo, useState } from "react";
import {
  Cpu,
  RefreshCw,
  Download,
  ExternalLink,
  Search,
  AlertCircle,
  CheckCircle2,
  Clock,
  Archive,
} from "lucide-react";
import { api } from "../api";
import { DriverItem } from "../types";

interface Props {
  notify: (msg: string, type?: "info" | "success" | "error") => void;
}

export const DriverUpdaterView: React.FC<Props> = ({ notify }) => {
  const [drivers, setDrivers] = useState<DriverItem[]>([]);
  const [wuUpdates, setWuUpdates] = useState<string[]>([]);
  const [loading, setLoading] = useState(false);
  const [checkingWu, setCheckingWu] = useState(false);
  const [filter, setFilter] = useState<"all" | "attention" | "up_to_date">("all");
  const [search, setSearch] = useState("");
  const [backingUp, setBackingUp] = useState<string | null>(null);

  const scan = async () => {
    setLoading(true);
    try {
      const list = await api.scanDrivers();
      setDrivers(list);
    } catch (e: any) {
      notify(`Driver scan failed: ${e}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    scan();
  }, []);

  const checkWindowsUpdate = async () => {
    setCheckingWu(true);
    try {
      const updates = await api.checkWuDrivers();
      setWuUpdates(updates);
      notify(
        updates.length > 0
          ? `Windows Update found ${updates.length} available driver update(s)!`
          : "Windows Update reports all hardware drivers are up to date.",
        "success"
      );
    } catch (e: any) {
      notify(`Windows Update check failed: ${e}`, "error");
    } finally {
      setCheckingWu(false);
    }
  };

  const handleBackup = async (inf: string) => {
    setBackingUp(inf || "ALL");
    try {
      const res = await api.backupDriver(inf);
      notify(res.message, res.success ? "success" : "error");
    } catch (e: any) {
      notify(String(e), "error");
    } finally {
      setBackingUp(null);
    }
  };

  const filtered = useMemo(() => {
    return drivers.filter((d) => {
      if (filter === "attention" && d.status === "up_to_date") return false;
      if (filter === "up_to_date" && d.status !== "up_to_date") return false;
      if (search.trim()) {
        const q = search.toLowerCase();
        return (
          d.deviceName.toLowerCase().includes(q) ||
          d.manufacturer.toLowerCase().includes(q) ||
          d.deviceClass.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [drivers, filter, search]);

  const problemCount = drivers.filter((d) => d.status === "problem").length;
  const outdatedCount = drivers.filter((d) => d.status === "outdated").length;

  return (
    <div className="space-y-4 h-full flex flex-col overflow-hidden">
      <div className="win-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-4">
          <div className="flex h-12 w-12 items-center justify-center rounded-xl bg-accent-500/10 text-accent-600 dark:text-accent-400">
            <Cpu className="h-6 w-6" />
          </div>
          <div>
            <h1 className="text-lg font-semibold">Driver Updater</h1>
            <p className="text-xs text-neutral-500 dark:text-neutral-400">
              Inspect installed PnP hardware drivers, check Windows Update for driver packages, and
              export driver backups.
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button onClick={scan} disabled={loading} className="win-btn-secondary">
            <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
            Scan Drivers
          </button>
          <button
            onClick={checkWindowsUpdate}
            disabled={checkingWu}
            className="win-btn-primary"
          >
            <Download className={`h-4 w-4 ${checkingWu ? "animate-bounce" : ""}`} />
            {checkingWu ? "Checking WU..." : "Check Windows Update"}
          </button>
          <button
            onClick={() => handleBackup("")}
            disabled={backingUp !== null}
            className="win-btn-secondary"
          >
            <Archive className="h-4 w-4" />
            {backingUp === "ALL" ? "Exporting..." : "Backup All OEM Drivers"}
          </button>
          <button
            onClick={() => api.openWuDrivers()}
            className="win-btn-secondary"
            title="Open Windows 11 Optional Driver Updates"
          >
            <ExternalLink className="h-4 w-4" />
            Optional Updates
          </button>
        </div>
      </div>

      {wuUpdates.length > 0 && (
        <div className="win-card p-4 border-accent-500/30 bg-accent-500/5 space-y-1.5">
          <div className="text-sm font-semibold text-accent-600 dark:text-accent-400">
            Available Windows Update Driver Packages ({wuUpdates.length})
          </div>
          <ul className="text-xs space-y-1 text-neutral-700 dark:text-neutral-300">
            {wuUpdates.map((u, i) => (
              <li key={i}>• {u}</li>
            ))}
          </ul>
        </div>
      )}

      {/* Filter Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex gap-1.5">
          <button
            onClick={() => setFilter("all")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium ${
              filter === "all"
                ? "bg-accent-500 text-white"
                : "win-card hover:bg-black/5 dark:hover:bg-white/5"
            }`}
          >
            All ({drivers.length})
          </button>
          <button
            onClick={() => setFilter("attention")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium ${
              filter === "attention"
                ? "bg-amber-600 text-white"
                : "win-card hover:bg-black/5 dark:hover:bg-white/5"
            }`}
          >
            Outdated / Issues ({problemCount + outdatedCount})
          </button>
          <button
            onClick={() => setFilter("up_to_date")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium ${
              filter === "up_to_date"
                ? "bg-emerald-600 text-white"
                : "win-card hover:bg-black/5 dark:hover:bg-white/5"
            }`}
          >
            Up to Date ({drivers.length - problemCount - outdatedCount})
          </button>
        </div>

        <div className="relative w-64">
          <Search className="h-3.5 w-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-neutral-400" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter device, class, or vendor..."
            className="win-input w-full pl-8 text-xs"
          />
        </div>
      </div>

      {/* Drivers Table */}
      <div className="win-card flex-1 overflow-auto">
        <table className="w-full text-left text-xs">
          <thead className="sticky top-0 bg-neutral-50 dark:bg-[#252525] border-b border-black/5 dark:border-white/5 text-neutral-500">
            <tr>
              <th className="px-4 py-2.5 font-semibold">Device</th>
              <th className="px-3 py-2.5 font-semibold">Class</th>
              <th className="px-3 py-2.5 font-semibold">Manufacturer</th>
              <th className="px-3 py-2.5 font-semibold">Version</th>
              <th className="px-3 py-2.5 font-semibold">Date</th>
              <th className="px-3 py-2.5 font-semibold">Status</th>
              <th className="px-4 py-2.5 font-semibold text-right">Action</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-black/5 dark:divide-white/5">
            {filtered.map((d) => (
              <tr
                key={d.id}
                className="hover:bg-black/[0.02] dark:hover:bg-white/[0.02]"
              >
                <td className="px-4 py-2.5 font-medium max-w-xs truncate" title={d.deviceName}>
                  {d.deviceName}
                </td>
                <td className="px-3 py-2.5 text-neutral-500">{d.deviceClass}</td>
                <td className="px-3 py-2.5 text-neutral-500 max-w-[140px] truncate">
                  {d.manufacturer}
                </td>
                <td className="px-3 py-2.5 font-mono">{d.driverVersion}</td>
                <td className="px-3 py-2.5 text-neutral-500">{d.driverDate || "—"}</td>
                <td className="px-3 py-2.5">
                  {d.status === "problem" ? (
                    <span className="inline-flex items-center gap-1 rounded-full bg-red-500/15 px-2 py-0.5 text-[11px] font-medium text-red-600 dark:text-red-400">
                      <AlertCircle className="h-3 w-3" /> Error #{d.problemCode}
                    </span>
                  ) : d.status === "outdated" ? (
                    <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                      <Clock className="h-3 w-3" /> Older ({Math.floor(d.ageDays / 365)}y+)
                    </span>
                  ) : (
                    <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                      <CheckCircle2 className="h-3 w-3" /> Good
                    </span>
                  )}
                </td>
                <td className="px-4 py-2.5 text-right">
                  {d.infName.toLowerCase().startsWith("oem") ? (
                    <button
                      onClick={() => handleBackup(d.infName)}
                      disabled={backingUp === d.infName}
                      className="text-accent-600 dark:text-accent-400 hover:underline font-medium"
                    >
                      Backup ({d.infName})
                    </button>
                  ) : (
                    <span className="text-neutral-400">Inbox</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};
