import React, { useState } from "react";
import {
  Database,
  Search,
  Wrench,
  History,
  FolderOpen,
  RotateCcw,
  CheckCircle2,
  X,
} from "lucide-react";
import { api } from "../api";
import {
  AppSettings,
  formatBytes,
  RegistryBackupInfo,
  RegistryFixResult,
  RegistryIssue,
} from "../types";
import { ConfirmDialog } from "../components/ConfirmDialog";

const REGISTRY_CATEGORIES = [
  "Missing Shared DLLs",
  "Unused File Extensions",
  "ActiveX and Class Issues",
  "Type Libraries",
  "Applications",
  "Fonts",
  "Application Paths",
  "Help Files",
  "Installer",
  "Obsolete Software",
  "Run At Startup",
  "Start Menu Ordering",
  "MUI Cache",
  "Sound Events",
  "Windows Services",
];

interface Props {
  settings: AppSettings;
  notify: (msg: string, type?: "info" | "success" | "error") => void;
}

export const RegistryCleanerView: React.FC<Props> = ({ settings, notify }) => {
  const [selectedCats, setSelectedCats] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(REGISTRY_CATEGORIES.map((c) => [c, true]))
  );
  const [issues, setIssues] = useState<RegistryIssue[]>([]);
  const [checkedIssues, setCheckedIssues] = useState<Record<string, boolean>>({});
  const [scanning, setScanning] = useState(false);
  const [fixing, setFixing] = useState(false);
  const [fixResult, setFixResult] = useState<RegistryFixResult | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [backupsOpen, setBackupsOpen] = useState(false);
  const [backups, setBackups] = useState<RegistryBackupInfo[]>([]);

  const handleScan = async () => {
    const cats = REGISTRY_CATEGORIES.filter((c) => selectedCats[c]);
    if (cats.length === 0) {
      notify("Select at least one registry category.", "info");
      return;
    }
    setScanning(true);
    setFixResult(null);
    try {
      const found = await api.scanRegistry(cats);
      setIssues(found);
      setCheckedIssues(Object.fromEntries(found.map((i) => [i.id, true])));
      notify(`Registry scan found ${found.length} issue(s).`, "success");
    } catch (e: any) {
      notify(`Registry scan failed: ${e}`, "error");
    } finally {
      setScanning(false);
    }
  };

  const selectedIssues = issues.filter((i) => checkedIssues[i.id]);

  const executeFix = async () => {
    setConfirmOpen(false);
    setFixing(true);
    try {
      const res = await api.fixRegistry(selectedIssues);
      setFixResult(res);
      notify(
        `${res.dryRun ? "[Dry-Run] " : ""}Fixed ${res.fixedCount} registry issue(s)${
          res.failedCount > 0 ? ` (${res.failedCount} require Admin)` : ""
        }.`,
        res.failedCount === 0 ? "success" : "info"
      );
      if (!res.dryRun) {
        const fixedIds = new Set(selectedIssues.map((i) => i.id));
        setIssues((prev) => prev.filter((i) => !fixedIds.has(i.id)));
      }
    } catch (e: any) {
      notify(`Registry fix failed: ${e}`, "error");
    } finally {
      setFixing(false);
    }
  };

  const openBackups = async () => {
    const list = await api.listRegistryBackups();
    setBackups(list);
    setBackupsOpen(true);
  };

  const handleRestore = async (path: string) => {
    try {
      const msg = await api.restoreRegistryBackup(path);
      notify(msg, "success");
    } catch (e: any) {
      notify(String(e), "error");
    }
  };

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left Categories Panel */}
      <div className="win-card w-72 shrink-0 flex flex-col overflow-hidden">
        <div className="border-b border-black/5 dark:border-white/5 px-4 py-3 flex items-center justify-between">
          <span className="text-xs font-semibold uppercase tracking-wider text-neutral-500">
            Registry Integrity
          </span>
          <button
            onClick={() => {
              const all = REGISTRY_CATEGORIES.every((c) => selectedCats[c]);
              setSelectedCats(Object.fromEntries(REGISTRY_CATEGORIES.map((c) => [c, !all])));
            }}
            className="text-xs text-accent-600 dark:text-accent-400 hover:underline"
          >
            Toggle All
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-3 space-y-1">
          {REGISTRY_CATEGORIES.map((cat) => (
            <label
              key={cat}
              className="flex items-center gap-2.5 rounded px-2 py-1.5 text-xs cursor-pointer hover:bg-black/5 dark:hover:bg-white/5"
            >
              <input
                type="checkbox"
                checked={!!selectedCats[cat]}
                onChange={() =>
                  setSelectedCats((p) => ({ ...p, [cat]: !p[cat] }))
                }
                className="h-3.5 w-3.5 accent-accent-500 rounded"
              />
              <span>{cat}</span>
            </label>
          ))}
        </div>

        <div className="border-t border-black/5 dark:border-white/5 p-3">
          <button onClick={openBackups} className="win-btn-secondary w-full text-xs">
            <History className="h-3.5 w-3.5" />
            Manage .reg Backups
          </button>
        </div>
      </div>

      {/* Right Issues Panel */}
      <div className="flex-1 flex flex-col gap-4 overflow-hidden">
        <div className="win-card p-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold">Registry Cleaner</h2>
            <p className="text-xs text-neutral-500 dark:text-neutral-400">
              Scans all 15 Windows Registry integrity categories.{" "}
              {settings.autoRegistryBackup
                ? "Automatic .reg backup is ENABLED before fixing."
                : "Automatic .reg backup is disabled in Options."}
            </p>
          </div>
          <div className="flex items-center gap-2.5">
            <button onClick={handleScan} disabled={scanning || fixing} className="win-btn-secondary">
              <Search className="h-4 w-4" />
              {scanning ? "Scanning..." : "Scan for Issues"}
            </button>
            <button
              onClick={() =>
                settings.confirmDestructive && !settings.dryRun
                  ? setConfirmOpen(true)
                  : executeFix()
              }
              disabled={fixing || selectedIssues.length === 0}
              className="win-btn-primary"
            >
              <Wrench className="h-4 w-4" />
              {fixing ? "Fixing..." : `Fix Selected (${selectedIssues.length})`}
            </button>
          </div>
        </div>

        {fixResult && (
          <div className="win-card p-3.5 border-emerald-500/30 bg-emerald-500/5 text-xs space-y-1">
            <div className="flex items-center gap-2 font-semibold text-emerald-700 dark:text-emerald-300">
              <CheckCircle2 className="h-4 w-4" />
              Fixed {fixResult.fixedCount} issue(s){" "}
              {fixResult.failedCount > 0 ? `(${fixResult.failedCount} failed — try Admin mode)` : ""}
            </div>
            {fixResult.backupPath && (
              <div className="text-neutral-600 dark:text-neutral-300 font-mono truncate">
                Backup saved: {fixResult.backupPath}
              </div>
            )}
          </div>
        )}

        <div className="win-card flex-1 overflow-auto">
          {issues.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-neutral-400 gap-2 p-8">
              <Database className="h-10 w-10 opacity-40" />
              <div className="text-sm font-medium text-neutral-600 dark:text-neutral-300">
                No Registry Issues Listed
              </div>
              <p className="text-xs">Click "Scan for Issues" to inspect the Windows Registry.</p>
            </div>
          ) : (
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-neutral-50 dark:bg-[#252525] border-b border-black/5 dark:border-white/5 text-neutral-500">
                <tr>
                  <th className="px-3 py-2.5 w-8">
                    <input
                      type="checkbox"
                      checked={selectedIssues.length === issues.length && issues.length > 0}
                      onChange={() => {
                        const all = selectedIssues.length === issues.length;
                        setCheckedIssues(Object.fromEntries(issues.map((i) => [i.id, !all])));
                      }}
                      className="accent-accent-500"
                    />
                  </th>
                  <th className="px-3 py-2.5 font-semibold">Problem</th>
                  <th className="px-3 py-2.5 font-semibold">Data</th>
                  <th className="px-3 py-2.5 font-semibold">Registry Key</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-black/5 dark:divide-white/5">
                {issues.map((iss) => (
                  <tr
                    key={iss.id}
                    className="hover:bg-black/[0.02] dark:hover:bg-white/[0.02]"
                  >
                    <td className="px-3 py-2">
                      <input
                        type="checkbox"
                        checked={!!checkedIssues[iss.id]}
                        onChange={() =>
                          setCheckedIssues((p) => ({ ...p, [iss.id]: !p[iss.id] }))
                        }
                        className="accent-accent-500"
                      />
                    </td>
                    <td className="px-3 py-2 font-medium">
                      <div>{iss.problem}</div>
                      <div className="text-[10px] text-neutral-400">{iss.category}</div>
                    </td>
                    <td className="px-3 py-2 font-mono text-[11px] max-w-xs truncate" title={iss.data}>
                      {iss.data}
                    </td>
                    <td
                      className="px-3 py-2 font-mono text-[11px] text-neutral-500 max-w-xs truncate"
                      title={iss.registryKey}
                    >
                      {iss.registryKey}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>

      <ConfirmDialog
        open={confirmOpen}
        title="Fix Selected Registry Issues?"
        description={`You are about to fix ${selectedIssues.length} registry issue(s).\n\n${
          settings.autoRegistryBackup
            ? "CleanSweep will automatically export a standard Windows .reg backup file before modifying any keys so you can restore at any time."
            : "Warning: Automatic .reg backup is currently OFF."
        }`}
        confirmLabel="Backup & Fix Selected"
        danger
        onConfirm={executeFix}
        onCancel={() => setConfirmOpen(false)}
      />

      {/* Backups Manager Modal */}
      {backupsOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4">
          <div className="win-card w-full max-w-xl shadow-fluent-lg overflow-hidden">
            <div className="flex items-center justify-between border-b border-black/5 dark:border-white/5 px-5 py-3.5">
              <h3 className="font-semibold text-sm">Registry Backups (.reg)</h3>
              <button
                onClick={() => setBackupsOpen(false)}
                className="rounded p-1 hover:bg-black/5 dark:hover:bg-white/10"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="max-h-80 overflow-y-auto divide-y divide-black/5 dark:divide-white/5">
              {backups.length === 0 ? (
                <div className="p-8 text-center text-xs text-neutral-400">
                  No registry backups created yet.
                </div>
              ) : (
                backups.map((b) => (
                  <div
                    key={b.path}
                    className="flex items-center justify-between px-5 py-3 text-xs"
                  >
                    <div>
                      <div className="font-mono font-medium">{b.filename}</div>
                      <div className="text-neutral-500">
                        {b.createdAt} • {formatBytes(b.sizeBytes)}
                      </div>
                    </div>
                    <button
                      onClick={() => handleRestore(b.path)}
                      className="win-btn-secondary py-1 px-2.5 text-xs"
                    >
                      <RotateCcw className="h-3.5 w-3.5" /> Restore
                    </button>
                  </div>
                ))
              )}
            </div>
            <div className="flex justify-between items-center border-t border-black/5 dark:border-white/5 px-5 py-3 bg-neutral-50/70 dark:bg-black/15">
              <button
                onClick={async () => {
                  const dir = await api.getBackupsDir();
                  await api.openInExplorer(dir);
                }}
                className="win-btn-secondary text-xs"
              >
                <FolderOpen className="h-3.5 w-3.5" /> Open Backups Folder
              </button>
              <button onClick={() => setBackupsOpen(false)} className="win-btn-primary text-xs">
                Done
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
