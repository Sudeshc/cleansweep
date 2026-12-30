import React, { useEffect, useMemo, useState } from "react";
import {
  Package,
  RefreshCw,
  Download,
  Rocket,
  Puzzle,
  PieChart,
  Copy,
  History,
  Eraser,
  Search,
  Trash2,
  FolderOpen,
  FileText,
  Plus,
  Wrench,
  Edit3,
  Power,
  StopCircle,
  ShieldAlert,
} from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import {
  AppSettings,
  BrowserPluginItem,
  DiskAnalysisResult,
  DriveWipeProgress,
  DuplicateSearchResult,
  formatBytes,
  formatNumber,
  InstalledApp,
  RestorePointItem,
  SoftwareUpdateItem,
  SoftwareUpdateProgress,
  StartupEntry,
  SystemInfo,
} from "../types";
import { ConfirmDialog } from "../components/ConfirmDialog";

export type ToolSubTab =
  | "uninstall"
  | "updater"
  | "startup"
  | "plugins"
  | "disk"
  | "duplicates"
  | "restore"
  | "wiper";

interface Props {
  initialTab?: ToolSubTab;
  systemInfo: SystemInfo | null;
  settings: AppSettings;
  notify: (msg: string, type?: "info" | "success" | "error") => void;
}

const TOOL_TABS: { id: ToolSubTab; label: string; icon: React.FC<{ className?: string }> }[] = [
  { id: "uninstall", label: "Uninstall", icon: Package },
  { id: "updater", label: "Software Updater", icon: Download },
  { id: "startup", label: "Startup", icon: Rocket },
  { id: "plugins", label: "Browser Plugins", icon: Puzzle },
  { id: "disk", label: "Disk Analyzer", icon: PieChart },
  { id: "duplicates", label: "Duplicate Finder", icon: Copy },
  { id: "restore", label: "System Restore", icon: History },
  { id: "wiper", label: "Drive Wiper", icon: Eraser },
];

export const ToolsView: React.FC<Props> = ({ initialTab, systemInfo, settings, notify }) => {
  const [subTab, setSubTab] = useState<ToolSubTab>(initialTab || "uninstall");

  useEffect(() => {
    if (initialTab) setSubTab(initialTab);
  }, [initialTab]);

  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden">
      {/* Sub-tool Horizontal Pivot Bar */}
      <div className="win-card p-1.5 flex items-center gap-1 overflow-x-auto shrink-0">
        {TOOL_TABS.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            onClick={() => setSubTab(id)}
            className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-all ${
              subTab === id
                ? "bg-accent-500 text-white shadow-sm"
                : "text-neutral-600 dark:text-neutral-300 hover:bg-black/5 dark:hover:bg-white/5"
            }`}
          >
            <Icon className="h-3.5 w-3.5" />
            {label}
          </button>
        ))}
      </div>

      {/* Active Tool Content */}
      <div className="flex-1 overflow-hidden">
        {subTab === "uninstall" && <UninstallTool settings={settings} notify={notify} />}
        {subTab === "updater" && <SoftwareUpdaterTool notify={notify} />}
        {subTab === "startup" && <StartupTool notify={notify} />}
        {subTab === "plugins" && <BrowserPluginsTool notify={notify} />}
        {subTab === "disk" && <DiskAnalyzerTool systemInfo={systemInfo} notify={notify} />}
        {subTab === "duplicates" && <DuplicateFinderTool systemInfo={systemInfo} notify={notify} />}
        {subTab === "restore" && <SystemRestoreTool notify={notify} />}
        {subTab === "wiper" && <DriveWiperTool systemInfo={systemInfo} settings={settings} notify={notify} />}
      </div>
    </div>
  );
};

// ==================== 1. UNINSTALL ====================
const UninstallTool: React.FC<{
  settings: AppSettings;
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ notify }) => {
  const [apps, setApps] = useState<InstalledApp[]>([]);
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState<InstalledApp | null>(null);
  const [renameMode, setRenameMode] = useState(false);
  const [renameVal, setRenameVal] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      const list = await api.listInstalledApps();
      setApps(list);
    } catch (e: any) {
      notify(`Failed to load apps: ${e}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const filtered = useMemo(() => {
    const q = search.toLowerCase().trim();
    if (!q) return apps;
    return apps.filter(
      (a) =>
        a.name.toLowerCase().includes(q) ||
        a.publisher.toLowerCase().includes(q) ||
        a.version.toLowerCase().includes(q)
    );
  }, [apps, search]);

  const exportTxt = async () => {
    const lines = [
      "CleanSweep — Installed Programs Report",
      "======================================",
      ...apps.map((a) => `${a.name}\t${a.publisher}\t${a.version}\t${a.installDate}\t${a.sizeKb} KB`),
    ];
    try {
      const p = await api.exportTextReport("cleansweep-installed-programs.txt", lines.join("\r\n"));
      notify(`Saved list to ${p}`, "success");
    } catch (e: any) {
      notify(String(e), "error");
    }
  };

  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden">
      <div className="win-card p-3.5 flex flex-wrap items-center justify-between gap-2">
        <div className="relative w-72">
          <Search className="h-3.5 w-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-neutral-400" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={`Search ${apps.length} installed programs...`}
            className="win-input w-full pl-8 text-xs"
          />
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            disabled={!selected}
            onClick={async () => {
              if (!selected) return;
              const r = await api.uninstallApp(selected);
              notify(r.message, r.success ? "success" : "error");
            }}
            className="win-btn-danger text-xs py-1.5"
          >
            <Trash2 className="h-3.5 w-3.5" /> Uninstall
          </button>
          <button
            disabled={!selected || !selected.modifyPath}
            onClick={async () => {
              if (!selected) return;
              const r = await api.repairApp(selected);
              notify(r.message, r.success ? "success" : "error");
            }}
            className="win-btn-secondary text-xs py-1.5"
          >
            <Wrench className="h-3.5 w-3.5" /> Repair
          </button>
          <button
            disabled={!selected || selected.isUwp}
            onClick={() => {
              if (!selected) return;
              setRenameVal(selected.name);
              setRenameMode(true);
            }}
            className="win-btn-secondary text-xs py-1.5"
          >
            <Edit3 className="h-3.5 w-3.5" /> Rename
          </button>
          <button
            disabled={!selected || selected.isUwp}
            onClick={() => setConfirmDelete(true)}
            className="win-btn-secondary text-xs py-1.5"
          >
            Delete Entry
          </button>
          <button onClick={exportTxt} className="win-btn-secondary text-xs py-1.5">
            <FileText className="h-3.5 w-3.5" /> Save to Text
          </button>
          <button onClick={load} disabled={loading} className="win-btn-secondary text-xs py-1.5">
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          </button>
        </div>
      </div>

      {renameMode && selected && (
        <div className="win-card p-3 flex items-center gap-2 bg-accent-500/5 border-accent-500/30">
          <span className="text-xs font-medium">Rename "{selected.name}" to:</span>
          <input
            value={renameVal}
            onChange={(e) => setRenameVal(e.target.value)}
            className="win-input text-xs flex-1"
            autoFocus
          />
          <button
            onClick={async () => {
              const r = await api.renameApp(selected, renameVal);
              notify(r.message, r.success ? "success" : "error");
              setRenameMode(false);
              load();
            }}
            className="win-btn-primary text-xs py-1"
          >
            Save
          </button>
          <button onClick={() => setRenameMode(false)} className="win-btn-secondary text-xs py-1">
            Cancel
          </button>
        </div>
      )}

      <div className="win-card flex-1 overflow-auto">
        <table className="w-full text-left text-xs">
          <thead className="sticky top-0 bg-neutral-50 dark:bg-[#252525] border-b border-black/5 dark:border-white/5 text-neutral-500">
            <tr>
              <th className="px-4 py-2.5 font-semibold">Program</th>
              <th className="px-3 py-2.5 font-semibold">Publisher</th>
              <th className="px-3 py-2.5 font-semibold">Installed On</th>
              <th className="px-3 py-2.5 font-semibold">Size</th>
              <th className="px-4 py-2.5 font-semibold">Version</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-black/5 dark:divide-white/5">
            {filtered.map((a) => (
              <tr
                key={a.id}
                onClick={() => setSelected(a)}
                className={`cursor-pointer transition-colors ${
                  selected?.id === a.id
                    ? "bg-accent-500/15"
                    : "hover:bg-black/[0.02] dark:hover:bg-white/[0.02]"
                }`}
              >
                <td className="px-4 py-2 font-medium flex items-center gap-2">
                  <span className="truncate max-w-sm">{a.name}</span>
                  {a.isUwp && (
                    <span className="rounded bg-sky-500/15 px-1.5 py-0.5 text-[10px] text-sky-600 dark:text-sky-400">
                      Store
                    </span>
                  )}
                </td>
                <td className="px-3 py-2 text-neutral-500 max-w-[180px] truncate">{a.publisher || "—"}</td>
                <td className="px-3 py-2 text-neutral-500">{a.installDate || "—"}</td>
                <td className="px-3 py-2 text-neutral-500">
                  {a.sizeKb > 0 ? formatBytes(a.sizeKb * 1024) : "—"}
                </td>
                <td className="px-4 py-2 font-mono text-neutral-500">{a.version || "—"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <ConfirmDialog
        open={confirmDelete}
        title="Delete Uninstall Registry Entry?"
        description={`This removes "${selected?.name}" from the Windows Installed Programs list without running its uninstaller. Use only for already-removed leftover entries.`}
        confirmLabel="Delete Entry"
        danger
        onConfirm={async () => {
          setConfirmDelete(false);
          if (!selected) return;
          const r = await api.deleteAppEntry(selected);
          notify(r.message, r.success ? "success" : "error");
          setSelected(null);
          load();
        }}
        onCancel={() => setConfirmDelete(false)}
      />
    </div>
  );
};

// ==================== 2. SOFTWARE UPDATER ====================
type UpdateRowState = {
  state: "queued" | "updating" | "retry" | "ok" | "error" | "cancelled";
  text: string;
  stage?: string;
  percent?: number | null;
  startedAt?: number;
};

function formatElapsed(sec: number): string {
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${m}:${s.toString().padStart(2, "0")}`;
}

const SoftwareUpdaterTool: React.FC<{
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ notify }) => {
  const [items, setItems] = useState<SoftwareUpdateItem[]>([]);
  const [selectedIds, setSelectedIds] = useState<Record<string, boolean>>({});
  const [rowStatus, setRowStatus] = useState<Record<string, UpdateRowState>>({});
  const [logs, setLogs] = useState<string[]>([]);
  const [silentMode, setSilentMode] = useState(true);
  const [concurrency, setConcurrency] = useState<number>(3);
  const [loading, setLoading] = useState(false);
  const [batchRunning, setBatchRunning] = useState(false);
  const [nowMs, setNowMs] = useState<number>(() => Date.now());
  const stopRequestedRef = React.useRef(false);
  const [progress, setProgress] = useState<{
    done: number;
    total: number;
    active: number;
    retries: number;
  } | null>(null);

  const scan = async () => {
    setLoading(true);
    try {
      const list = await api.listSoftwareUpdates();
      setItems(list);
      setSelectedIds(Object.fromEntries(list.map((u) => [u.id, true])));
      notify(`Found ${list.length} software update(s) via winget.`, "success");
    } catch (e: any) {
      notify(`Software Updater error: ${e}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    scan();
  }, []);

  // Tick elapsed timer every second while updates are running
  useEffect(() => {
    if (!batchRunning) return;
    const t = setInterval(() => setNowMs(Date.now()), 1000);
    return () => clearInterval(t);
  }, [batchRunning]);

  // Listen to live winget stdout/download progress events from Rust backend
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<SoftwareUpdateProgress>("software-update-progress", (event) => {
      const p = event.payload;
      setRowStatus((prev) => {
        const cur = prev[p.packageId];
        if (!cur || (cur.state !== "updating" && cur.state !== "retry")) return prev;
        let label = cur.text;
        if (p.stage === "downloading") {
          label = p.percent != null ? `Downloading ${p.percent}%` : "Downloading...";
        } else if (p.stage === "verifying") {
          label = "Verifying hash...";
        } else if (p.stage === "installing") {
          label = "Installing...";
        } else if (p.line && p.stage === "starting") {
          label = p.line.length > 34 ? p.line.slice(0, 34) + "…" : p.line;
        }
        return {
          ...prev,
          [p.packageId]: {
            ...cur,
            stage: p.stage,
            percent: p.percent ?? cur.percent ?? null,
            text: label,
          },
        };
      });
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const updateOne = async (
    pkg: SoftwareUpdateItem,
    refreshAfter: boolean,
    isRetry = false
  ): Promise<"ok" | "retry" | "error" | "cancelled"> => {
    setRowStatus((prev) => ({
      ...prev,
      [pkg.id]: {
        state: isRetry ? "retry" : "updating",
        text: isRetry ? "Retrying..." : "Starting...",
        stage: "starting",
        percent: null,
        startedAt: Date.now(),
      },
    }));
    setLogs((prev) => [
      ...prev,
      `${isRetry ? "↻ Retrying" : "→ Upgrading"} ${pkg.name} (${pkg.id})...`,
    ]);
    try {
      const res = await api.updateSoftware(pkg.id, silentMode);
      if (
        !res.success &&
        res.message.toLowerCase().includes("cancelled by user")
      ) {
        setRowStatus((prev) => ({
          ...prev,
          [pkg.id]: { state: "cancelled", text: "Cancelled" },
        }));
        setLogs((prev) => [...prev, `  ⊘ ${res.message}`]);
        return "cancelled";
      }

      if (
        !res.success &&
        !isRetry &&
        (res.message.includes("queued for retry") ||
          res.message.toLowerCase().includes("another installation is already in progress"))
      ) {
        setRowStatus((prev) => ({
          ...prev,
          [pkg.id]: { state: "retry", text: "Queued (Installer busy)" },
        }));
        setLogs((prev) => [
          ...prev,
          `  ⏳ ${pkg.id} deferred — another Windows Installer is running, will retry sequentially.`,
        ]);
        return "retry";
      }

      setRowStatus((prev) => ({
        ...prev,
        [pkg.id]: {
          state: res.success ? "ok" : "error",
          text: res.success ? "Updated" : res.message,
          percent: res.success ? 100 : null,
        },
      }));
      setLogs((prev) => [
        ...prev,
        `  ${res.success ? "✓" : "✗"} ${res.message}`,
        ...res.details.slice(-3).map((d) => `    ${d}`),
      ]);
      if (refreshAfter) {
        notify(res.message, res.success ? "success" : "error");
        await scan();
      }
      return res.success ? "ok" : "error";
    } catch (e: any) {
      const msg = String(e);
      setRowStatus((prev) => ({
        ...prev,
        [pkg.id]: { state: "error", text: msg },
      }));
      setLogs((prev) => [...prev, `  ✗ ${pkg.id}: ${msg}`]);
      if (refreshAfter) notify(msg, "error");
      return "error";
    }
  };

  const runBatch = async (targets: SoftwareUpdateItem[]) => {
    if (targets.length === 0) return;
    setBatchRunning(true);
    const workers = Math.max(1, Math.min(concurrency, targets.length));
    setProgress({ done: 0, total: targets.length, active: 0, retries: 0 });
    setRowStatus((prev) => {
      const next = { ...prev };
      for (const pkg of targets) {
        next[pkg.id] = { state: "queued", text: "Queued" };
      }
      return next;
    });
    setLogs([
      `Starting parallel update of ${targets.length} app(s) (${workers} concurrent • ${
        silentMode ? "Silent" : "Interactive"
      } mode • 10 min timeout per app)...`,
    ]);

    let succeeded = 0;
    let failed = 0;
    let cancelled = 0;
    let done = 0;
    let active = 0;
    let nextIdx = 0;
    const retryQueue: SoftwareUpdateItem[] = [];
    stopRequestedRef.current = false;

    const syncProgress = () =>
      setProgress({ done, total: targets.length, active, retries: retryQueue.length });

    const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

    const runWorker = async (workerId: number) => {
      if (workerId > 0) await sleep(workerId * 300);
      while (!stopRequestedRef.current) {
        const idx = nextIdx++;
        if (idx >= targets.length) break;
        const pkg = targets[idx];
        active++;
        syncProgress();
        const outcome = await updateOne(pkg, false, false);
        active--;
        if (outcome === "ok") {
          succeeded++;
          done++;
        } else if (outcome === "retry") {
          retryQueue.push(pkg);
        } else if (outcome === "cancelled") {
          cancelled++;
          done++;
        } else {
          failed++;
          done++;
        }
        syncProgress();
      }
    };

    await Promise.all(Array.from({ length: workers }, (_, i) => runWorker(i)));

    if (retryQueue.length > 0 && !stopRequestedRef.current) {
      setLogs((prev) => [
        ...prev,
        `Running sequential retry pass for ${retryQueue.length} installer-locked package(s)...`,
      ]);
      for (const pkg of retryQueue) {
        if (stopRequestedRef.current) break;
        active = 1;
        syncProgress();
        const outcome = await updateOne(pkg, false, true);
        active = 0;
        if (outcome === "ok") succeeded++;
        else if (outcome === "cancelled") cancelled++;
        else failed++;
        done++;
        syncProgress();
      }
    }

    setBatchRunning(false);
    setProgress(null);
    notify(
      `Updates finished: ${succeeded} succeeded${failed > 0 ? `, ${failed} failed` : ""}${
        cancelled > 0 ? `, ${cancelled} cancelled` : ""
      }.`,
      failed === 0 && cancelled === 0 ? "success" : "info"
    );
    await scan();
  };

  const checkedItems = items.filter((i) => selectedIds[i.id]);

  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden">
      <div className="win-card p-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="font-semibold text-sm">Software Updater (Windows Package Manager)</h3>
          <p className="text-xs text-neutral-500">
            Live download progress, parallel workers, automatic MSI lock retry, and Cancel controls. Uncheck Silent Install if an app waits on a hidden prompt.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <label
            className="inline-flex items-center gap-1.5 text-xs text-neutral-600 dark:text-neutral-300"
            title="Number of apps to download and update simultaneously (MSI locks auto-retry sequentially)"
          >
            Parallel:
            <select
              value={concurrency}
              onChange={(e) => setConcurrency(Number(e.target.value))}
              disabled={batchRunning}
              className="win-input py-1 px-2 text-xs"
            >
              <option value={1}>1 (Sequential)</option>
              <option value={2}>2 at a time</option>
              <option value={3}>3 at a time</option>
              <option value={4}>4 at a time</option>
            </select>
          </label>
          <label
            className="inline-flex items-center gap-1.5 text-xs text-neutral-600 dark:text-neutral-300 cursor-pointer mx-1"
            title="Uncheck if an installer requires interactive prompts or refuses silent mode"
          >
            <input
              type="checkbox"
              checked={silentMode}
              onChange={(e) => setSilentMode(e.target.checked)}
              disabled={batchRunning}
              className="accent-accent-500"
            />
            Silent Install
          </label>
          <button onClick={scan} disabled={loading || batchRunning} className="win-btn-secondary text-xs">
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Check for Updates
          </button>
          {batchRunning ? (
            <button
              onClick={() => {
                stopRequestedRef.current = true;
                api.cancelSoftwareUpdate("--all");
              }}
              className="win-btn-danger text-xs"
            >
              <StopCircle className="h-3.5 w-3.5" />
              Stop All
            </button>
          ) : (
            <button
              onClick={() => runBatch(checkedItems)}
              disabled={checkedItems.length === 0}
              className="win-btn-primary text-xs"
            >
              <Download className="h-3.5 w-3.5" />
              Update Selected ({checkedItems.length})
            </button>
          )}
        </div>
      </div>

      {progress && (
        <div className="win-card p-3 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-medium">
            <span>
              {progress.active} active • {progress.done} of {progress.total} completed
              {progress.retries > 0 ? ` • ${progress.retries} queued for retry` : ""}
            </span>
            <span>{Math.round((progress.done / Math.max(progress.total, 1)) * 100)}%</span>
          </div>
          <div className="h-1.5 rounded-full bg-neutral-200 dark:bg-neutral-700 overflow-hidden">
            <div
              className="h-full bg-accent-500 transition-all duration-300"
              style={{ width: `${(progress.done / Math.max(progress.total, 1)) * 100}%` }}
            />
          </div>
        </div>
      )}

      <div className="win-card flex-1 overflow-auto">
        {items.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center text-neutral-400 text-xs gap-2 p-8">
            <Download className="h-8 w-8 opacity-40" />
            {loading ? "Querying winget catalog..." : "All tracked applications are up to date!"}
          </div>
        ) : (
          <table className="w-full table-fixed text-left text-xs">
            <thead className="sticky top-0 bg-neutral-50 dark:bg-[#252525] border-b border-black/5 dark:border-white/5 text-neutral-500 z-10">
              <tr>
                <th className="px-3 py-2.5 w-9">
                  <input
                    type="checkbox"
                    checked={checkedItems.length === items.length && items.length > 0}
                    onChange={() => {
                      const all = checkedItems.length === items.length;
                      setSelectedIds(Object.fromEntries(items.map((i) => [i.id, !all])));
                    }}
                    className="accent-accent-500"
                  />
                </th>
                <th className="px-2 py-2.5 font-semibold w-[22%]">Application</th>
                <th className="px-2 py-2.5 font-semibold w-[21%]">Package ID</th>
                <th className="px-2 py-2.5 font-semibold w-[11%]">Installed</th>
                <th className="px-2 py-2.5 font-semibold w-[11%]">Available</th>
                <th className="px-2 py-2.5 font-semibold w-[22%]">Status</th>
                <th className="px-3 py-2.5 font-semibold w-[100px] text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-black/5 dark:divide-white/5">
              {items.map((u) => {
                const st = rowStatus[u.id];
                const isActive =
                  st?.state === "updating" ||
                  (st?.state === "retry" && st.startedAt != null);
                const elapsed =
                  isActive && st?.startedAt
                    ? formatElapsed(Math.max(0, Math.floor((nowMs - st.startedAt) / 1000)))
                    : null;
                return (
                  <tr key={u.id} className="hover:bg-black/[0.02] dark:hover:bg-white/[0.02]">
                    <td className="px-3 py-2.5">
                      <input
                        type="checkbox"
                        checked={!!selectedIds[u.id]}
                        onChange={() =>
                          setSelectedIds((p) => ({ ...p, [u.id]: !p[u.id] }))
                        }
                        className="accent-accent-500"
                      />
                    </td>
                    <td className="px-2 py-2.5 font-medium truncate" title={u.name}>
                      {u.name}
                    </td>
                    <td className="px-2 py-2.5 font-mono text-neutral-500 truncate" title={u.id}>
                      {u.id}
                    </td>
                    <td className="px-2 py-2.5 font-mono text-neutral-500 truncate">
                      {u.installedVersion}
                    </td>
                    <td className="px-2 py-2.5 font-mono text-emerald-600 dark:text-emerald-400 font-semibold truncate">
                      {u.availableVersion}
                    </td>
                    <td className="px-2 py-2.5">
                      {st ? (
                        <div className="space-y-1">
                          <span
                            title={st.text}
                            className={`inline-block truncate max-w-full rounded-full px-2 py-0.5 text-[10px] font-medium ${
                              st.state === "ok"
                                ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                                : st.state === "error"
                                ? "bg-red-500/15 text-red-600 dark:text-red-400"
                                : st.state === "cancelled"
                                ? "bg-neutral-500/20 text-neutral-600 dark:text-neutral-300"
                                : st.state === "retry"
                                ? "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                                : st.state === "queued"
                                ? "bg-neutral-500/15 text-neutral-600 dark:text-neutral-300"
                                : "bg-accent-500/15 text-accent-600 dark:text-accent-400"
                            }`}
                          >
                            {st.text}
                            {elapsed ? ` • ${elapsed}` : ""}
                          </span>
                          {isActive && st.percent != null && (
                            <div className="h-1 w-full rounded-full bg-neutral-200 dark:bg-neutral-700 overflow-hidden">
                              <div
                                className="h-full bg-accent-500 transition-all duration-200"
                                style={{ width: `${st.percent}%` }}
                              />
                            </div>
                          )}
                        </div>
                      ) : (
                        <span className="text-neutral-400">Ready</span>
                      )}
                    </td>
                    <td className="px-3 py-2.5 text-right whitespace-nowrap">
                      {isActive ? (
                        <button
                          onClick={() => api.cancelSoftwareUpdate(u.id)}
                          className="win-btn-danger text-xs py-1 px-2.5"
                          title="Cancel this update"
                        >
                          Cancel
                        </button>
                      ) : (
                        <button
                          onClick={async () => {
                            setBatchRunning(true);
                            await updateOne(u, true, false);
                            setBatchRunning(false);
                          }}
                          disabled={batchRunning}
                          className="win-btn-primary text-xs py-1 px-2.5"
                        >
                          Update
                        </button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>

      {logs.length > 0 && (
        <div className="win-card p-3 max-h-36 overflow-y-auto font-mono text-[11px] bg-neutral-950/5 dark:bg-black/30 space-y-0.5">
          {logs.map((line, idx) => (
            <div key={idx} className="whitespace-pre-wrap break-all text-neutral-700 dark:text-neutral-300">
              {line}
            </div>
          ))}
        </div>
      )}
    </div>
  );
};

// ==================== 3. STARTUP MANAGER ====================
const StartupTool: React.FC<{
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ notify }) => {
  const [tab, setTab] = useState<"windows" | "scheduled_tasks" | "context_menu" | "services">("windows");
  const [entries, setEntries] = useState<StartupEntry[]>([]);
  const [loading, setLoading] = useState(false);

  const load = async (t = tab) => {
    setLoading(true);
    try {
      const list = await api.listStartup(t);
      setEntries(list);
    } catch (e: any) {
      notify(String(e), "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load(tab);
  }, [tab]);

  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden">
      <div className="win-card p-3 flex flex-wrap items-center justify-between gap-2">
        <div className="flex gap-1.5">
          {[
            ["windows", "Windows"],
            ["scheduled_tasks", "Scheduled Tasks"],
            ["context_menu", "Context Menu"],
            ["services", "Windows Services"],
          ].map(([id, label]) => (
            <button
              key={id}
              onClick={() => setTab(id as any)}
              className={`rounded-md px-3 py-1.5 text-xs font-medium ${
                tab === id
                  ? "bg-accent-500 text-white"
                  : "hover:bg-black/5 dark:hover:bg-white/5 text-neutral-600 dark:text-neutral-300"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
        <div className="flex gap-2">
          <button
            onClick={async () => {
              const txt = entries
                .map((e) => `${e.enabled ? "Yes" : "No"}\t${e.key}\t${e.program}\t${e.command}`)
                .join("\r\n");
              const p = await api.exportTextReport(`cleansweep-startup-${tab}.txt`, txt);
              notify(`Exported to ${p}`, "success");
            }}
            className="win-btn-secondary text-xs py-1.5"
          >
            <FileText className="h-3.5 w-3.5" /> Save to Text
          </button>
          <button onClick={() => load(tab)} disabled={loading} className="win-btn-secondary text-xs py-1.5">
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          </button>
        </div>
      </div>

      <div className="win-card flex-1 overflow-auto">
        <table className="w-full text-left text-xs">
          <thead className="sticky top-0 bg-neutral-50 dark:bg-[#252525] border-b border-black/5 dark:border-white/5 text-neutral-500">
            <tr>
              <th className="px-4 py-2.5 font-semibold">Enabled</th>
              <th className="px-3 py-2.5 font-semibold">Key / Type</th>
              <th className="px-3 py-2.5 font-semibold">Program</th>
              <th className="px-3 py-2.5 font-semibold">Command / Location</th>
              <th className="px-4 py-2.5 font-semibold text-right">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-black/5 dark:divide-white/5">
            {entries.map((e) => (
              <tr key={e.id} className="hover:bg-black/[0.02] dark:hover:bg-white/[0.02]">
                <td className="px-4 py-2">
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                      e.enabled
                        ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                        : "bg-neutral-500/15 text-neutral-500"
                    }`}
                  >
                    {e.enabled ? "Yes" : "No"}
                  </span>
                </td>
                <td className="px-3 py-2 text-neutral-500">{e.key}</td>
                <td className="px-3 py-2 font-medium max-w-[200px] truncate" title={e.program}>
                  {e.program}
                </td>
                <td className="px-3 py-2 font-mono text-[11px] text-neutral-500 max-w-md truncate" title={e.command}>
                  {e.command || e.location}
                </td>
                <td className="px-4 py-2 text-right space-x-2 whitespace-nowrap">
                  <button
                    onClick={async () => {
                      const r = await api.toggleStartup(e, !e.enabled);
                      notify(r.message, r.success ? "success" : "error");
                      load(tab);
                    }}
                    className="text-accent-600 dark:text-accent-400 hover:underline font-medium"
                  >
                    {e.enabled ? "Disable" : "Enable"}
                  </button>
                  {(tab === "windows" || tab === "scheduled_tasks") && (
                    <button
                      onClick={async () => {
                        const r = await api.deleteStartup(e);
                        notify(r.message, r.success ? "success" : "error");
                        load(tab);
                      }}
                      className="text-red-600 dark:text-red-400 hover:underline font-medium"
                    >
                      Delete
                    </button>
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

// ==================== 4. BROWSER PLUGINS ====================
const BrowserPluginsTool: React.FC<{
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ notify }) => {
  const [plugins, setPlugins] = useState<BrowserPluginItem[]>([]);
  const [loading, setLoading] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      setPlugins(await api.listBrowserPlugins());
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden">
      <div className="win-card p-3.5 flex items-center justify-between">
        <div>
          <h3 className="text-sm font-semibold">Browser Plugins & Extensions</h3>
          <p className="text-xs text-neutral-500">
            Detected extensions across Microsoft Edge, Google Chrome, Brave, Vivaldi, and Mozilla Firefox.
          </p>
        </div>
        <button onClick={load} disabled={loading} className="win-btn-secondary text-xs">
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} /> Refresh
        </button>
      </div>
      <div className="win-card flex-1 overflow-auto">
        {plugins.length === 0 ? (
          <div className="h-full flex items-center justify-center text-xs text-neutral-400">
            No browser extensions detected in default profiles.
          </div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="sticky top-0 bg-neutral-50 dark:bg-[#252525] border-b border-black/5 dark:border-white/5 text-neutral-500">
              <tr>
                <th className="px-4 py-2.5 font-semibold">Browser</th>
                <th className="px-3 py-2.5 font-semibold">Extension Name</th>
                <th className="px-3 py-2.5 font-semibold">Version</th>
                <th className="px-3 py-2.5 font-semibold">Description</th>
                <th className="px-4 py-2.5 font-semibold text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-black/5 dark:divide-white/5">
              {plugins.map((p) => (
                <tr key={p.id} className="hover:bg-black/[0.02] dark:hover:bg-white/[0.02]">
                  <td className="px-4 py-2.5 font-medium">{p.browser}</td>
                  <td className="px-3 py-2.5 font-medium">{p.name}</td>
                  <td className="px-3 py-2.5 font-mono text-neutral-500">{p.version}</td>
                  <td className="px-3 py-2.5 text-neutral-500 max-w-md truncate" title={p.description}>
                    {p.description || "—"}
                  </td>
                  <td className="px-4 py-2.5 text-right space-x-2 whitespace-nowrap">
                    <button
                      onClick={() => api.openInExplorer(p.path)}
                      className="text-accent-600 dark:text-accent-400 hover:underline"
                    >
                      Folder
                    </button>
                    <button
                      onClick={async () => {
                        const r = await api.removeBrowserPlugin(p);
                        notify(r.message, r.success ? "success" : "error");
                        load();
                      }}
                      className="text-red-600 dark:text-red-400 hover:underline"
                    >
                      Remove
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};

// ==================== 5. DISK ANALYZER ====================
const DISK_CATS = ["Everything", "Pictures", "Music", "Documents", "Video", "Compressed", "Email"];

const DiskAnalyzerTool: React.FC<{
  systemInfo: SystemInfo | null;
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ systemInfo, notify }) => {
  const [targetPath, setTargetPath] = useState(
    () => (systemInfo?.username ? `C:\\Users\\${systemInfo.username}` : "C:\\Users")
  );
  const [selectedCats, setSelectedCats] = useState<string[]>(["Everything"]);
  const [analyzing, setAnalyzing] = useState(false);
  const [result, setResult] = useState<DiskAnalysisResult | null>(null);

  const pickFolder = async () => {
    const dir = await openDialog({ directory: true, multiple: false });
    if (typeof dir === "string") setTargetPath(dir);
  };

  const runAnalysis = async () => {
    setAnalyzing(true);
    try {
      const res = await api.analyzeDisk(targetPath, selectedCats);
      setResult(res);
      notify(
        `Analyzed ${formatNumber(res.totalFiles)} files (${formatBytes(res.totalBytes)}) in ${(
          res.elapsedMs / 1000
        ).toFixed(1)}s`,
        "success"
      );
    } catch (e: any) {
      notify(String(e), "error");
    } finally {
      setAnalyzing(false);
    }
  };

  const toggleCat = (c: string) => {
    if (c === "Everything") {
      setSelectedCats(["Everything"]);
      return;
    }
    setSelectedCats((prev) => {
      const withoutAll = prev.filter((x) => x !== "Everything");
      if (withoutAll.includes(c)) {
        const next = withoutAll.filter((x) => x !== c);
        return next.length ? next : ["Everything"];
      }
      return [...withoutAll, c];
    });
  };

  // Compute SVG Donut segments
  const donutSegments = useMemo(() => {
    if (!result || result.totalBytes === 0) return [];
    let offset = 0;
    const radius = 40;
    const circ = 2 * Math.PI * radius;
    return result.categories.map((cat) => {
      const frac = cat.totalBytes / result.totalBytes;
      const len = frac * circ;
      const seg = { ...cat, dashArray: `${len} ${circ}`, dashOffset: -offset };
      offset += len;
      return seg;
    });
  }, [result]);

  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden">
      <div className="win-card p-4 space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <input
            value={targetPath}
            onChange={(e) => setTargetPath(e.target.value)}
            className="win-input flex-1 text-xs font-mono"
            placeholder="Drive or folder path (e.g. C:\Users\...)"
          />
          <button onClick={pickFolder} className="win-btn-secondary text-xs">
            <FolderOpen className="h-3.5 w-3.5" /> Browse
          </button>
          <button onClick={runAnalysis} disabled={analyzing} className="win-btn-primary text-xs">
            <PieChart className="h-3.5 w-3.5" />
            {analyzing ? "Analyzing..." : "Analyze"}
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-2 text-xs">
          <span className="text-neutral-500 font-medium">Categories:</span>
          {DISK_CATS.map((c) => (
            <button
              key={c}
              onClick={() => toggleCat(c)}
              className={`rounded-full px-2.5 py-0.5 text-xs transition-all ${
                selectedCats.includes(c)
                  ? "bg-accent-500 text-white"
                  : "bg-black/5 dark:bg-white/10 text-neutral-600 dark:text-neutral-300"
              }`}
            >
              {c}
            </button>
          ))}
        </div>
      </div>

      {result && (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-3 flex-1 overflow-hidden">
          {/* Donut + Category Breakdown */}
          <div className="win-card p-4 flex flex-col gap-4 overflow-y-auto">
            <div className="flex items-center gap-4">
              <svg viewBox="0 0 100 100" className="h-28 w-28 -rotate-90 shrink-0">
                <circle cx="50" cy="50" r="40" fill="none" stroke="currentColor" strokeWidth="14" className="text-neutral-200 dark:text-neutral-700" />
                {donutSegments.map((s) => (
                  <circle
                    key={s.category}
                    cx="50"
                    cy="50"
                    r="40"
                    fill="none"
                    stroke={s.color}
                    strokeWidth="14"
                    strokeDasharray={s.dashArray}
                    strokeDashoffset={s.dashOffset}
                  />
                ))}
              </svg>
              <div>
                <div className="text-xs text-neutral-500">Total Analyzed</div>
                <div className="text-xl font-bold">{formatBytes(result.totalBytes)}</div>
                <div className="text-xs text-neutral-500">{formatNumber(result.totalFiles)} files</div>
              </div>
            </div>

            <div className="space-y-2">
              {result.categories.map((c) => (
                <div key={c.category} className="space-y-1">
                  <div className="flex justify-between text-xs">
                    <span className="flex items-center gap-2 font-medium">
                      <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: c.color }} />
                      {c.category}
                    </span>
                    <span className="text-neutral-500">
                      {formatBytes(c.totalBytes)} ({c.percentage}%)
                    </span>
                  </div>
                  <div className="h-1.5 rounded-full bg-neutral-200 dark:bg-neutral-700 overflow-hidden">
                    <div
                      className="h-full rounded-full"
                      style={{ width: `${Math.max(c.percentage, 1)}%`, backgroundColor: c.color }}
                    />
                  </div>
                </div>
              ))}
            </div>

            <div className="border-t border-black/5 dark:border-white/5 pt-3 space-y-1.5">
              <div className="text-xs font-semibold text-neutral-500">Largest Subfolders</div>
              {result.topFolders.slice(0, 8).map((f) => (
                <div key={f.path} className="flex items-center justify-between text-xs gap-2">
                  <button
                    onClick={() => setTargetPath(f.path)}
                    className="truncate text-accent-600 dark:text-accent-400 hover:underline text-left"
                    title={f.path}
                  >
                    {f.name}
                  </button>
                  <span className="font-mono text-neutral-500 shrink-0">{formatBytes(f.totalBytes)}</span>
                </div>
              ))}
            </div>
          </div>

          {/* Largest Files Table */}
          <div className="win-card lg:col-span-2 overflow-auto">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-neutral-50 dark:bg-[#252525] border-b border-black/5 dark:border-white/5 text-neutral-500">
                <tr>
                  <th className="px-4 py-2.5 font-semibold">Largest Files</th>
                  <th className="px-3 py-2.5 font-semibold">Category</th>
                  <th className="px-3 py-2.5 font-semibold">Size</th>
                  <th className="px-4 py-2.5 font-semibold text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-black/5 dark:divide-white/5">
                {result.topFiles.map((f) => (
                  <tr key={f.path} className="hover:bg-black/[0.02] dark:hover:bg-white/[0.02]">
                    <td className="px-4 py-2 max-w-sm">
                      <div className="font-medium truncate">{f.name}</div>
                      <div className="text-[10px] font-mono text-neutral-400 truncate" title={f.path}>
                        {f.path}
                      </div>
                    </td>
                    <td className="px-3 py-2 text-neutral-500">{f.category}</td>
                    <td className="px-3 py-2 font-mono font-semibold">{formatBytes(f.sizeBytes)}</td>
                    <td className="px-4 py-2 text-right space-x-2 whitespace-nowrap">
                      <button
                        onClick={() => api.openInExplorer(f.path)}
                        className="text-accent-600 dark:text-accent-400 hover:underline"
                      >
                        Locate
                      </button>
                      <button
                        onClick={async () => {
                          const r = await api.deleteFiles([f.path], true);
                          notify(r.message, r.success ? "success" : "error");
                          if (r.success && !r.dryRun) {
                            setResult((prev) =>
                              prev
                                ? { ...prev, topFiles: prev.topFiles.filter((x) => x.path !== f.path) }
                                : null
                            );
                          }
                        }}
                        className="text-red-600 dark:text-red-400 hover:underline"
                      >
                        Recycle
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
};

// ==================== 6. DUPLICATE FINDER ====================
const DuplicateFinderTool: React.FC<{
  systemInfo: SystemInfo | null;
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ systemInfo, notify }) => {
  const [paths, setPaths] = useState<string[]>([
    systemInfo?.username ? `C:\\Users\\${systemInfo.username}\\Downloads` : "C:\\Users",
  ]);
  const [matchName, setMatchName] = useState(false);
  const [matchSize, setMatchSize] = useState(true);
  const [matchDate, setMatchDate] = useState(false);
  const [matchContent, setMatchContent] = useState(true);
  const [ignoreZeroByte, setIgnoreZeroByte] = useState(true);
  const [ignoreHidden, setIgnoreHidden] = useState(true);
  const [ignoreSystem, setIgnoreSystem] = useState(true);
  const [minSizeMb, setMinSizeMb] = useState(0);
  const [searching, setSearching] = useState(false);
  const [result, setResult] = useState<DuplicateSearchResult | null>(null);
  const [selectedPaths, setSelectedPaths] = useState<Record<string, boolean>>({});

  const addFolder = async () => {
    const dir = await openDialog({ directory: true, multiple: false });
    if (typeof dir === "string" && !paths.includes(dir)) {
      setPaths((p) => [...p, dir]);
    }
  };

  const search = async () => {
    if (paths.length === 0) return;
    setSearching(true);
    setSelectedPaths({});
    try {
      const res = await api.findDuplicates({
        paths,
        matchName,
        matchSize,
        matchDate,
        matchContent,
        ignoreZeroByte,
        ignoreReadOnly: false,
        ignoreHidden,
        ignoreSystem,
        minSizeMb,
        maxSizeMb: 0,
      });
      setResult(res);
      notify(
        `Found ${res.totalGroups} duplicate group(s) wasting ${formatBytes(res.totalWastedBytes)}.`,
        "success"
      );
    } catch (e: any) {
      notify(String(e), "error");
    } finally {
      setSearching(false);
    }
  };

  const autoSelectDuplicates = () => {
    if (!result) return;
    const next: Record<string, boolean> = {};
    for (const g of result.groups) {
      // Keep first file, select the rest
      g.files.slice(1).forEach((f) => {
        next[f.path] = true;
      });
    }
    setSelectedPaths(next);
  };

  const checkedList = Object.entries(selectedPaths)
    .filter(([, v]) => v)
    .map(([k]) => k);

  const deleteChecked = async (recycle: boolean) => {
    if (checkedList.length === 0) return;
    const res = await api.deleteFiles(checkedList, recycle);
    notify(res.message, res.success ? "success" : "error");
    if (res.success && !res.dryRun) search();
  };

  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden">
      <div className="win-card p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-1.5">
            {paths.map((p) => (
              <span
                key={p}
                className="inline-flex items-center gap-1.5 rounded-md bg-black/5 dark:bg-white/10 px-2.5 py-1 text-xs font-mono"
              >
                {p}
                <button
                  onClick={() => setPaths((prev) => prev.filter((x) => x !== p))}
                  className="text-neutral-400 hover:text-red-500"
                >
                  ×
                </button>
              </span>
            ))}
            <button onClick={addFolder} className="win-btn-secondary text-xs py-1">
              <Plus className="h-3.5 w-3.5" /> Add Folder
            </button>
          </div>

          <button onClick={search} disabled={searching || paths.length === 0} className="win-btn-primary text-xs">
            <Search className="h-3.5 w-3.5" />
            {searching ? "Hashing & Searching..." : "Search Duplicates"}
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-4 text-xs text-neutral-600 dark:text-neutral-300">
          <span className="font-semibold">Match by:</span>
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={matchName} onChange={(e) => setMatchName(e.target.checked)} className="accent-accent-500" /> Name</label>
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={matchSize} onChange={(e) => setMatchSize(e.target.checked)} className="accent-accent-500" /> Size</label>
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={matchDate} onChange={(e) => setMatchDate(e.target.checked)} className="accent-accent-500" /> Modified Date</label>
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={matchContent} onChange={(e) => setMatchContent(e.target.checked)} className="accent-accent-500" /> Content (SHA-256)</label>
          <span className="text-neutral-300 dark:text-neutral-600">|</span>
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={ignoreZeroByte} onChange={(e) => setIgnoreZeroByte(e.target.checked)} className="accent-accent-500" /> Ignore 0-byte</label>
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={ignoreHidden} onChange={(e) => setIgnoreHidden(e.target.checked)} className="accent-accent-500" /> Ignore Hidden</label>
          <label className="flex items-center gap-1.5"><input type="checkbox" checked={ignoreSystem} onChange={(e) => setIgnoreSystem(e.target.checked)} className="accent-accent-500" /> Ignore System</label>
          <label className="flex items-center gap-1.5">
            Min MB:
            <input
              type="number"
              min={0}
              value={minSizeMb}
              onChange={(e) => setMinSizeMb(Number(e.target.value) || 0)}
              className="win-input w-16 py-0.5 text-xs"
            />
          </label>
        </div>
      </div>

      {result && (
        <div className="win-card p-3 flex flex-wrap items-center justify-between gap-2 text-xs">
          <div>
            Scanned <strong>{formatNumber(result.totalScanned)}</strong> files • Found{" "}
            <strong>{result.totalGroups}</strong> duplicate groups wasting{" "}
            <strong className="text-amber-600 dark:text-amber-400">
              {formatBytes(result.totalWastedBytes)}
            </strong>
          </div>
          <div className="flex gap-2">
            <button onClick={autoSelectDuplicates} className="win-btn-secondary text-xs py-1">
              Auto-Select Duplicates (Keep 1st)
            </button>
            <button
              disabled={checkedList.length === 0}
              onClick={() => deleteChecked(true)}
              className="win-btn-primary text-xs py-1"
            >
              Move Selected to Recycle Bin ({checkedList.length})
            </button>
            <button
              disabled={checkedList.length === 0}
              onClick={() => deleteChecked(false)}
              className="win-btn-danger text-xs py-1"
            >
              Delete Permanently
            </button>
          </div>
        </div>
      )}

      <div className="win-card flex-1 overflow-auto p-3 space-y-3">
        {!result ? (
          <div className="h-full flex items-center justify-center text-xs text-neutral-400">
            Add one or more folders and click Search Duplicates to find exact duplicate files.
          </div>
        ) : result.groups.length === 0 ? (
          <div className="h-full flex items-center justify-center text-xs text-neutral-400">
            No duplicate files found matching your criteria.
          </div>
        ) : (
          result.groups.map((g, gi) => (
            <div key={g.groupId} className="rounded-lg border border-black/10 dark:border-white/10 overflow-hidden">
              <div className="bg-neutral-50 dark:bg-white/[0.03] px-3 py-1.5 text-xs font-semibold flex justify-between">
                <span>
                  Group #{gi + 1} — {g.files.length} identical copies ({formatBytes(g.sizeBytes)} each)
                </span>
                <span className="text-amber-600 dark:text-amber-400">
                  Wasting {formatBytes(g.wastedBytes)}
                </span>
              </div>
              <div className="divide-y divide-black/5 dark:divide-white/5">
                {g.files.map((f) => (
                  <label
                    key={f.path}
                    className="flex items-center justify-between gap-3 px-3 py-2 text-xs hover:bg-black/[0.02] dark:hover:bg-white/[0.02] cursor-pointer"
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <input
                        type="checkbox"
                        checked={!!selectedPaths[f.path]}
                        onChange={() =>
                          setSelectedPaths((p) => ({ ...p, [f.path]: !p[f.path] }))
                        }
                        className="accent-accent-500"
                      />
                      <div className="min-w-0">
                        <div className="font-medium truncate">{f.name}</div>
                        <div className="font-mono text-[11px] text-neutral-400 truncate">{f.path}</div>
                      </div>
                    </div>
                    <span className="text-neutral-500 shrink-0">{f.modified}</span>
                  </label>
                ))}
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};

// ==================== 7. SYSTEM RESTORE ====================
const SystemRestoreTool: React.FC<{
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ notify }) => {
  const [points, setPoints] = useState<RestorePointItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [desc, setDesc] = useState("CleanSweep Manual Restore Point");
  const [busy, setBusy] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      setPoints(await api.listRestorePoints());
    } catch (e: any) {
      notify(`System Restore query requires Administrator privileges: ${e}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const createPoint = async () => {
    if (!desc.trim()) return;
    setBusy(true);
    try {
      const r = await api.createRestorePoint(desc.trim());
      notify(r.message, r.success ? "success" : "error");
      await load();
    } finally {
      setBusy(false);
    }
  };

  const removePoint = async (seq: number) => {
    setBusy(true);
    try {
      const r = await api.removeRestorePoint(seq);
      notify(r.message, r.success ? "success" : "error");
      await load();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden">
      <div className="win-card p-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-sm font-semibold">Windows System Restore Points</h3>
          <p className="text-xs text-neutral-500">
            Manage VSS restore points to reclaim disk space. The most recent restore point is always
            locked for safety, just like CCleaner.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <input
            value={desc}
            onChange={(e) => setDesc(e.target.value)}
            className="win-input text-xs w-64"
            placeholder="Restore point description"
          />
          <button onClick={createPoint} disabled={busy} className="win-btn-primary text-xs">
            <Plus className="h-3.5 w-3.5" /> Create Point
          </button>
          <button onClick={load} disabled={loading} className="win-btn-secondary text-xs">
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          </button>
        </div>
      </div>

      <div className="win-card flex-1 overflow-auto">
        {points.length === 0 ? (
          <div className="h-full flex items-center justify-center text-xs text-neutral-400 p-8 text-center">
            No System Restore points found (or System Protection is disabled / app needs Administrator privileges to read VSS checkpoints).
          </div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="sticky top-0 bg-neutral-50 dark:bg-[#252525] border-b border-black/5 dark:border-white/5 text-neutral-500">
              <tr>
                <th className="px-4 py-2.5 font-semibold">#</th>
                <th className="px-3 py-2.5 font-semibold">Description</th>
                <th className="px-3 py-2.5 font-semibold">Type</th>
                <th className="px-3 py-2.5 font-semibold">Date Created</th>
                <th className="px-4 py-2.5 font-semibold text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-black/5 dark:divide-white/5">
              {points.map((pt) => (
                <tr key={pt.sequenceNumber} className="hover:bg-black/[0.02] dark:hover:bg-white/[0.02]">
                  <td className="px-4 py-2.5 font-mono">#{pt.sequenceNumber}</td>
                  <td className="px-3 py-2.5 font-medium">{pt.description}</td>
                  <td className="px-3 py-2.5 text-neutral-500">{pt.restorePointType}</td>
                  <td className="px-3 py-2.5 text-neutral-500">{pt.creationTime}</td>
                  <td className="px-4 py-2.5 text-right">
                    {pt.isLatest ? (
                      <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold text-emerald-700 dark:text-emerald-300">
                        Protected (Latest)
                      </span>
                    ) : (
                      <button
                        disabled={busy}
                        onClick={() => removePoint(pt.sequenceNumber)}
                        className="text-red-600 dark:text-red-400 hover:underline font-medium"
                      >
                        Remove
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};

// ==================== 8. DRIVE WIPER ====================
const DriveWiperTool: React.FC<{
  systemInfo: SystemInfo | null;
  settings: AppSettings;
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ systemInfo, settings, notify }) => {
  const drives = systemInfo?.drives || [];
  const [selectedDrive, setSelectedDrive] = useState(drives[0]?.letter || "C:");
  const [mode, setMode] = useState<"free_space" | "entire_drive">("free_space");
  const [passes, setPasses] = useState<number>(1);
  const [progress, setProgress] = useState<DriveWipeProgress | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);

  useEffect(() => {
    if (!selectedDrive && drives.length > 0) setSelectedDrive(drives[0].letter);
  }, [drives]);

  useEffect(() => {
    const timer = setInterval(async () => {
      try {
        const p = await api.getDriveWipeProgress();
        if (p.running || p.completed || p.cancelled || p.error) {
          setProgress(p);
        }
      } catch {}
    }, 600);
    return () => clearInterval(timer);
  }, []);

  const currentDriveObj = drives.find((d) => d.letter === selectedDrive);

  const startWipe = async () => {
    setConfirmOpen(false);
    try {
      await api.startDriveWipe(selectedDrive, mode, passes);
      notify(`Started ${passes}-pass ${mode.replace("_", " ")} wipe on ${selectedDrive}`, "info");
    } catch (e: any) {
      notify(String(e), "error");
    }
  };

  return (
    <div className="space-y-4 overflow-y-auto h-full pr-1">
      <div className="win-card p-5 space-y-4">
        <div className="flex items-start justify-between gap-4">
          <div>
            <h3 className="text-base font-semibold flex items-center gap-2">
              <Eraser className="h-5 w-5 text-accent-500" /> Drive Wiper
            </h3>
            <p className="text-xs text-neutral-500 mt-0.5">
              Securely overwrite deleted data in Free Space Only, or securely erase an entire
              non-system secondary drive.
            </p>
          </div>
          {settings.dryRun && (
            <span className="rounded-full bg-amber-500/15 px-2.5 py-1 text-xs font-medium text-amber-700 dark:text-amber-300">
              Dry-Run Mode Active
            </span>
          )}
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <label className="text-xs font-semibold text-neutral-500">Wipe Mode</label>
            <select
              value={mode}
              onChange={(e) => setMode(e.target.value as any)}
              disabled={progress?.running}
              className="win-input w-full text-sm"
            >
              <option value="free_space">Free Space Only (safe for active OS drive)</option>
              <option value="entire_drive">Entire Drive (All data will be erased — non-OS drives only)</option>
            </select>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-semibold text-neutral-500">Security Overwrite Standard</label>
            <select
              value={passes}
              onChange={(e) => setPasses(Number(e.target.value))}
              disabled={progress?.running}
              className="win-input w-full text-sm"
            >
              <option value={1}>Simple Overwrite (1 pass — Fast)</option>
              <option value={3}>Advanced Overwrite — DOD 5220.22-M (3 passes)</option>
              <option value={7}>Complex Overwrite — NSA (7 passes)</option>
              <option value={35}>Very Complex Overwrite — Gutmann (35 passes)</option>
            </select>
          </div>
        </div>

        {/* Drive Selector Cards */}
        <div className="space-y-1.5">
          <label className="text-xs font-semibold text-neutral-500">Select Target Drive</label>
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
            {drives.map((d) => {
              const usedPct = d.totalBytes > 0 ? ((d.totalBytes - d.freeBytes) / d.totalBytes) * 100 : 0;
              return (
                <button
                  key={d.letter}
                  disabled={progress?.running}
                  onClick={() => setSelectedDrive(d.letter)}
                  className={`text-left p-3 rounded-lg border transition-all ${
                    selectedDrive === d.letter
                      ? "border-accent-500 bg-accent-500/10"
                      : "border-black/10 dark:border-white/10 hover:bg-black/[0.02] dark:hover:bg-white/[0.02]"
                  }`}
                >
                  <div className="flex items-center justify-between text-xs font-semibold">
                    <span>
                      {d.label} ({d.letter})
                    </span>
                    {d.isSystem && (
                      <span className="rounded bg-accent-500/20 px-1.5 py-0.5 text-[10px] text-accent-600 dark:text-accent-300">
                        System OS
                      </span>
                    )}
                  </div>
                  <div className="h-1.5 rounded-full bg-neutral-200 dark:bg-neutral-700 my-2 overflow-hidden">
                    <div className="h-full bg-accent-500" style={{ width: `${usedPct}%` }} />
                  </div>
                  <div className="text-[11px] text-neutral-500 flex justify-between">
                    <span>{formatBytes(d.freeBytes)} free</span>
                    <span>{formatBytes(d.totalBytes)} total</span>
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        {mode === "entire_drive" && currentDriveObj?.isSystem && (
          <div className="flex items-center gap-2 rounded-lg bg-red-500/10 border border-red-500/30 p-3 text-xs text-red-700 dark:text-red-300">
            <ShieldAlert className="h-4 w-4 shrink-0" />
            Entire Drive wipe is blocked on the active Windows OS drive ({selectedDrive}). Switch to
            "Free Space Only" or choose a secondary drive.
          </div>
        )}

        <div className="flex items-center justify-end gap-2 pt-2">
          {progress?.running ? (
            <button onClick={() => api.cancelDriveWipe()} className="win-btn-danger">
              <StopCircle className="h-4 w-4" /> Cancel Wipe
            </button>
          ) : (
            <button
              onClick={() => setConfirmOpen(true)}
              disabled={mode === "entire_drive" && !!currentDriveObj?.isSystem}
              className="win-btn-danger"
            >
              <Power className="h-4 w-4" /> Wipe {selectedDrive}
            </button>
          )}
        </div>
      </div>

      {/* Live Progress Card */}
      {progress && (
        <div className="win-card p-4 space-y-2.5">
          <div className="flex items-center justify-between text-xs font-semibold">
            <span>{progress.message}</span>
            <span>{progress.percent.toFixed(1)}%</span>
          </div>
          <div className="h-2.5 rounded-full bg-neutral-200 dark:bg-neutral-700 overflow-hidden">
            <div
              className={`h-full transition-all duration-300 ${
                progress.error
                  ? "bg-red-500"
                  : progress.completed
                  ? "bg-emerald-500"
                  : "bg-accent-500"
              }`}
              style={{ width: `${progress.percent}%` }}
            />
          </div>
          <div className="flex justify-between text-[11px] text-neutral-500">
            <span>
              Pass {progress.passCurrent} of {progress.passTotal}
            </span>
            <span>
              {formatBytes(progress.bytesWritten)} / {formatBytes(progress.totalBytes)}
            </span>
          </div>
          {progress.error && (
            <div className="text-xs text-red-600 dark:text-red-400">{progress.error}</div>
          )}
        </div>
      )}

      <ConfirmDialog
        open={confirmOpen}
        title={
          mode === "entire_drive"
            ? `ERASE ENTIRE DRIVE ${selectedDrive}?`
            : `Wipe Free Space on ${selectedDrive}?`
        }
        description={
          mode === "entire_drive"
            ? `WARNING: This will permanently delete ALL files on ${selectedDrive} and overwrite the drive with ${passes} security pass(es). This cannot be undone!`
            : `CleanSweep will overwrite unallocated free space on ${selectedDrive} using ${passes} pass(es) (leaving a 64 MB safety buffer) and automatically delete its temporary wipe files when finished.`
        }
        confirmLabel={mode === "entire_drive" ? "ERASE DRIVE" : "Start Free Space Wipe"}
        danger
        requireTypedText={mode === "entire_drive" ? "ERASE" : undefined}
        onConfirm={startWipe}
        onCancel={() => setConfirmOpen(false)}
      />
    </div>
  );
};
