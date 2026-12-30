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
  Wrench,
  Globe,
  Info,
  HardDrive,
} from "lucide-react";
import { api } from "../api";
import { DriverItem, WuDriverUpdate } from "../types";

interface Props {
  notify: (msg: string, type?: "info" | "success" | "error") => void;
}

export const DriverUpdaterView: React.FC<Props> = ({ notify }) => {
  const [drivers, setDrivers] = useState<DriverItem[]>([]);
  const [wuUpdates, setWuUpdates] = useState<WuDriverUpdate[]>([]);
  const [selectedWuIds, setSelectedWuIds] = useState<Record<string, boolean>>({});
  const [wuChecked, setWuChecked] = useState(false);
  const [loading, setLoading] = useState(false);
  const [checkingWu, setCheckingWu] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [rescanning, setRescanning] = useState(false);
  const [installLog, setInstallLog] = useState<string[]>([]);
  const [filter, setFilter] = useState<"all" | "updates" | "attention" | "up_to_date">("all");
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
      setWuChecked(true);
      setSelectedWuIds(Object.fromEntries(updates.map((u) => [u.updateId, true])));
      notify(
        updates.length > 0
          ? `Windows Update found ${updates.length} installable driver update(s)!`
          : "Windows Update confirms all hardware drivers are currently up to date.",
        "success"
      );
    } catch (e: any) {
      notify(`Windows Update check failed: ${e}`, "error");
    } finally {
      setCheckingWu(false);
    }
  };

  const handleInstallUpdates = async (ids: string[]) => {
    if (ids.length === 0) return;
    setInstalling(true);
    setInstallLog([`Downloading and installing ${ids.length} Windows Update driver(s)...`]);
    try {
      const res = await api.installWuDrivers(ids);
      setInstallLog([res.message, ...res.details]);
      notify(res.message, res.success ? "success" : "error");
      if (res.success && !res.dryRun) {
        await scan();
        await checkWindowsUpdate();
      }
    } catch (e: any) {
      const msg = String(e);
      setInstallLog([msg]);
      notify(`Driver install failed: ${msg}`, "error");
    } finally {
      setInstalling(false);
    }
  };

  const handleRescanHardware = async () => {
    setRescanning(true);
    try {
      const res = await api.rescanHardware();
      notify(res.message, res.success ? "success" : "error");
      await scan();
    } finally {
      setRescanning(false);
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

  // Cross-match available Windows Update drivers onto the installed device rows
  const enrichedDrivers = useMemo(() => {
    if (wuUpdates.length === 0) return drivers;
    return drivers
      .map((d) => {
        const dName = d.deviceName.toLowerCase();
        const match = wuUpdates.find((u) => {
          const model = u.driverModel.trim().toLowerCase();
          const title = u.title.toLowerCase();
          return (
            (model.length >= 4 && (dName.includes(model) || model.includes(dName))) ||
            (dName.length >= 6 && title.includes(dName))
          );
        });
        if (match) {
          return {
            ...d,
            status: "update_available",
            updateTitle: match.title,
            updateId: match.updateId,
          };
        }
        return d;
      })
      .sort((a, b) => {
        const rank = (s: string) =>
          s === "update_available" ? 0 : s === "problem" ? 1 : s === "outdated" ? 2 : 3;
        return rank(a.status) - rank(b.status) || a.deviceName.localeCompare(b.deviceName);
      });
  }, [drivers, wuUpdates]);

  const filtered = useMemo(() => {
    return enrichedDrivers.filter((d) => {
      if (filter === "updates" && d.status !== "update_available") return false;
      if (filter === "attention" && d.status !== "problem" && d.status !== "outdated") return false;
      if (filter === "up_to_date" && d.status !== "up_to_date") return false;
      if (search.trim()) {
        const q = search.toLowerCase();
        return (
          d.deviceName.toLowerCase().includes(q) ||
          d.manufacturer.toLowerCase().includes(q) ||
          d.deviceClass.toLowerCase().includes(q) ||
          d.infName.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [enrichedDrivers, filter, search]);

  const updateAvailCount = enrichedDrivers.filter((d) => d.status === "update_available").length;
  const problemCount = enrichedDrivers.filter((d) => d.status === "problem").length;
  const outdatedCount = enrichedDrivers.filter((d) => d.status === "outdated").length;
  const upToDateCount = enrichedDrivers.filter((d) => d.status === "up_to_date").length;
  const checkedWuIds = wuUpdates.filter((u) => selectedWuIds[u.updateId]).map((u) => u.updateId);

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
              Checks official Windows Update driver packages, installs updates directly, backs up OEM
              drivers, and filters out Windows inbox/chipset placeholder dates.
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={checkWindowsUpdate}
            disabled={checkingWu || installing}
            className="win-btn-primary"
          >
            <Download className={`h-4 w-4 ${checkingWu ? "animate-bounce" : ""}`} />
            {checkingWu ? "Checking Windows Update..." : "Check Windows Update"}
          </button>
          <button onClick={scan} disabled={loading} className="win-btn-secondary">
            <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
            Rescan List
          </button>
          <button onClick={handleRescanHardware} disabled={rescanning} className="win-btn-secondary">
            <HardDrive className={`h-4 w-4 ${rescanning ? "animate-pulse" : ""}`} />
            {rescanning ? "Scanning..." : "Scan Hardware"}
          </button>
          <button
            onClick={() => handleBackup("")}
            disabled={backingUp !== null}
            className="win-btn-secondary"
          >
            <Archive className="h-4 w-4" />
            {backingUp === "ALL" ? "Exporting..." : "Backup OEM"}
          </button>
          <button
            onClick={() => api.openDeviceManager()}
            className="win-btn-secondary"
            title="Open Windows Device Manager"
          >
            <Wrench className="h-4 w-4" />
            Device Mgr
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

      {/* Windows Update Results Banner */}
      {wuUpdates.length > 0 ? (
        <div className="win-card p-4 border-accent-500/40 bg-accent-500/5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="text-sm font-semibold text-accent-700 dark:text-accent-300">
              {wuUpdates.length} Official Windows Update Driver Package(s) Ready to Install
            </div>
            <div className="flex gap-2">
              <button
                onClick={() => handleInstallUpdates(checkedWuIds)}
                disabled={installing || checkedWuIds.length === 0}
                className="win-btn-primary text-xs py-1.5"
              >
                <Download className="h-3.5 w-3.5" />
                {installing
                  ? "Downloading & Installing..."
                  : `Install Selected (${checkedWuIds.length})`}
              </button>
              <button
                onClick={() => handleInstallUpdates(wuUpdates.map((u) => u.updateId))}
                disabled={installing}
                className="win-btn-secondary text-xs py-1.5"
              >
                Install All
              </button>
            </div>
          </div>
          <div className="space-y-1.5 max-h-40 overflow-y-auto">
            {wuUpdates.map((u) => (
              <div
                key={u.updateId}
                className="flex items-center justify-between gap-3 rounded-md bg-white/60 dark:bg-black/20 px-3 py-2 text-xs"
              >
                <label className="flex items-center gap-2.5 min-w-0 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={!!selectedWuIds[u.updateId]}
                    onChange={() =>
                      setSelectedWuIds((p) => ({ ...p, [u.updateId]: !p[u.updateId] }))
                    }
                    className="accent-accent-500"
                  />
                  <div className="min-w-0">
                    <div className="font-medium truncate">{u.title}</div>
                    <div className="text-[10px] text-neutral-500">
                      {[u.driverManufacturer, u.driverClass, u.driverVerDate]
                        .filter(Boolean)
                        .join(" • ")}
                    </div>
                  </div>
                </label>
                <button
                  onClick={() => handleInstallUpdates([u.updateId])}
                  disabled={installing}
                  className="win-btn-primary text-xs py-1 px-2.5 shrink-0"
                >
                  Install
                </button>
              </div>
            ))}
          </div>
        </div>
      ) : (
        <div className="win-card px-4 py-2.5 flex items-center gap-2.5 text-xs text-neutral-600 dark:text-neutral-300 bg-sky-500/5 border-sky-500/20">
          <Info className="h-4 w-4 shrink-0 text-sky-600 dark:text-sky-400" />
          <span>
            {wuChecked
              ? "Windows Update reports 0 pending driver updates. Older OEM drivers listed below may already be the latest vendor release — use 'Find Driver' to check the manufacturer's website directly."
              : "Click 'Check Windows Update' to query Microsoft for installable driver updates. Built-in Windows drivers (2006-06-21) and Intel chipset placeholders (1968-07-17) are intentionally kept current and are no longer falsely flagged as outdated."}
          </span>
        </div>
      )}

      {installLog.length > 0 && (
        <div className="win-card p-3 max-h-28 overflow-y-auto font-mono text-[11px] bg-neutral-950/5 dark:bg-black/30 space-y-0.5">
          {installLog.map((line, i) => (
            <div key={i} className="whitespace-pre-wrap break-all">
              {line}
            </div>
          ))}
        </div>
      )}

      {/* Filter Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap gap-1.5">
          <button
            onClick={() => setFilter("all")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium ${
              filter === "all"
                ? "bg-accent-500 text-white"
                : "win-card hover:bg-black/5 dark:hover:bg-white/5"
            }`}
          >
            All ({enrichedDrivers.length})
          </button>
          {updateAvailCount > 0 && (
            <button
              onClick={() => setFilter("updates")}
              className={`rounded-md px-3 py-1.5 text-xs font-medium ${
                filter === "updates"
                  ? "bg-sky-600 text-white"
                  : "win-card hover:bg-black/5 dark:hover:bg-white/5"
              }`}
            >
              Updates Available ({updateAvailCount})
            </button>
          )}
          <button
            onClick={() => setFilter("attention")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium ${
              filter === "attention"
                ? "bg-amber-600 text-white"
                : "win-card hover:bg-black/5 dark:hover:bg-white/5"
            }`}
          >
            Older OEM / Issues ({problemCount + outdatedCount})
          </button>
          <button
            onClick={() => setFilter("up_to_date")}
            className={`rounded-md px-3 py-1.5 text-xs font-medium ${
              filter === "up_to_date"
                ? "bg-emerald-600 text-white"
                : "win-card hover:bg-black/5 dark:hover:bg-white/5"
            }`}
          >
            Up to Date ({upToDateCount})
          </button>
        </div>

        <div className="relative w-64">
          <Search className="h-3.5 w-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-neutral-400" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter device, class, vendor, inf..."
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
              <th className="px-4 py-2.5 font-semibold text-right">Actions</th>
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
                <td className="px-3 py-2.5 text-neutral-500">
                  {d.driverDate === "2006-06-21" || d.driverDate === "1968-07-17" ? (
                    <span title="Standard Windows/Intel placeholder timestamp">
                      {d.driverDate} <span className="text-[10px] opacity-60">(sys)</span>
                    </span>
                  ) : (
                    d.driverDate || "—"
                  )}
                </td>
                <td className="px-3 py-2.5">
                  {d.status === "update_available" ? (
                    <span
                      title={d.updateTitle || "Windows Update driver available"}
                      className="inline-flex items-center gap-1 rounded-full bg-sky-500/15 px-2 py-0.5 text-[11px] font-medium text-sky-700 dark:text-sky-300"
                    >
                      <Download className="h-3 w-3" /> Update Available
                    </span>
                  ) : d.status === "problem" ? (
                    <span className="inline-flex items-center gap-1 rounded-full bg-red-500/15 px-2 py-0.5 text-[11px] font-medium text-red-600 dark:text-red-400">
                      <AlertCircle className="h-3 w-3" /> Error #{d.problemCode}
                    </span>
                  ) : d.status === "outdated" ? (
                    <span
                      title="OEM driver is over 3 years old. Click 'Find Driver' to check vendor site."
                      className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300"
                    >
                      <Clock className="h-3 w-3" /> Older OEM ({Math.floor(d.ageDays / 365)}y+)
                    </span>
                  ) : (
                    <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                      <CheckCircle2 className="h-3 w-3" /> {d.isInbox ? "System" : "Good"}
                    </span>
                  )}
                </td>
                <td className="px-4 py-2.5 text-right whitespace-nowrap space-x-2.5">
                  {d.status === "update_available" && d.updateId && (
                    <button
                      onClick={() => handleInstallUpdates([d.updateId!])}
                      disabled={installing}
                      className="text-sky-600 dark:text-sky-400 hover:underline font-semibold"
                    >
                      Install Update
                    </button>
                  )}
                  {(d.status === "outdated" || d.status === "problem") && (
                    <button
                      onClick={() =>
                        api.searchDriverWeb(d.deviceName, d.manufacturer)
                      }
                      className="inline-flex items-center gap-1 text-accent-600 dark:text-accent-400 hover:underline font-medium"
                      title="Search manufacturer site for newer Windows 11 driver"
                    >
                      <Globe className="h-3 w-3" /> Find Driver
                    </button>
                  )}
                  {!d.isInbox ? (
                    <button
                      onClick={() => handleBackup(d.infName)}
                      disabled={backingUp === d.infName}
                      className="text-neutral-500 dark:text-neutral-400 hover:underline font-medium"
                    >
                      Backup
                    </button>
                  ) : (
                    d.status !== "update_available" &&
                    d.status !== "problem" && (
                      <span className="text-neutral-400">Inbox</span>
                    )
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
