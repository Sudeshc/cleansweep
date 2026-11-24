import React, { useEffect, useMemo, useState } from "react";
import {
  Search,
  Trash2,
  ChevronDown,
  ChevronRight,
  AlertTriangle,
  Shield,
  CheckSquare,
  Square,
  XCircle,
} from "lucide-react";
import { api } from "../api";
import {
  AppSettings,
  CleanRuleDefinition,
  CleanSummary,
  formatBytes,
  formatNumber,
} from "../types";
import { ConfirmDialog } from "../components/ConfirmDialog";

interface Props {
  settings: AppSettings;
  onUpdateSettings: (next: AppSettings) => void;
  notify: (msg: string, type?: "info" | "success" | "error") => void;
}

export const CustomCleanView: React.FC<Props> = ({ settings, onUpdateSettings, notify }) => {
  const [rules, setRules] = useState<CleanRuleDefinition[]>([]);
  const [activeTab, setActiveTab] = useState<"windows" | "applications">("windows");
  const [checkedMap, setCheckedMap] = useState<Record<string, boolean>>({});
  const [collapsedCats, setCollapsedCats] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState<"analyze" | "clean" | null>(null);
  const [summary, setSummary] = useState<CleanSummary | null>(null);
  const [expandedResults, setExpandedResults] = useState<Record<string, boolean>>({});
  const [confirmOpen, setConfirmOpen] = useState(false);

  useEffect(() => {
    api.getCleanRules().then((list) => {
      setRules(list);
      const initial: Record<string, boolean> = {};
      for (const r of list) {
        initial[r.id] =
          settings.cleanRuleStates[r.id] !== undefined
            ? settings.cleanRuleStates[r.id]
            : r.defaultChecked;
      }
      setCheckedMap(initial);
    });
  }, []);

  const groupedRules = useMemo(() => {
    const filtered = rules.filter((r) => r.tab === activeTab);
    const map = new Map<string, CleanRuleDefinition[]>();
    for (const r of filtered) {
      if (!map.has(r.category)) map.set(r.category, []);
      map.get(r.category)!.push(r);
    }
    return Array.from(map.entries());
  }, [rules, activeTab]);

  const selectedIds = useMemo(
    () => Object.entries(checkedMap).filter(([, v]) => v).map(([k]) => k),
    [checkedMap]
  );

  const toggleRule = (id: string) => {
    const next = { ...checkedMap, [id]: !checkedMap[id] };
    setCheckedMap(next);
    onUpdateSettings({ ...settings, cleanRuleStates: next });
  };

  const toggleCategory = (catRules: CleanRuleDefinition[]) => {
    const allChecked = catRules.every((r) => checkedMap[r.id]);
    const next = { ...checkedMap };
    for (const r of catRules) next[r.id] = !allChecked;
    setCheckedMap(next);
    onUpdateSettings({ ...settings, cleanRuleStates: next });
  };

  const handleAnalyze = async () => {
    if (selectedIds.length === 0) {
      notify("Select at least one category rule to analyze.", "info");
      return;
    }
    setBusy("analyze");
    try {
      const res = await api.analyzeClean(selectedIds);
      setSummary(res);
      notify(
        `Analysis complete: ${formatBytes(res.totalBytes)} across ${formatNumber(res.totalFiles)} items`,
        "success"
      );
    } catch (e: any) {
      notify(`Analysis failed: ${e}`, "error");
    } finally {
      setBusy(null);
    }
  };

  const executeClean = async () => {
    setConfirmOpen(false);
    setBusy("clean");
    try {
      const res = await api.runClean(selectedIds);
      setSummary(res);
      notify(
        `${res.dryRun ? "[Dry-Run] " : ""}Cleaned ${formatBytes(res.totalBytes)} (${formatNumber(
          res.totalFiles
        )} items)`,
        "success"
      );
    } catch (e: any) {
      notify(`Clean failed: ${e}`, "error");
    } finally {
      setBusy(null);
    }
  };

  const handleCloseBrowsers = async () => {
    if (!summary?.runningBrowsers.length) return;
    try {
      const closed = await api.closeBrowsers(summary.runningBrowsers);
      notify(`Closed ${closed} running browser process group(s).`, "success");
      setSummary({ ...summary, runningBrowsers: [] });
    } catch (e: any) {
      notify(`Failed to close browsers: ${e}`, "error");
    }
  };

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left Rule Selector Panel (Windows / Applications) */}
      <div className="win-card w-80 shrink-0 flex flex-col overflow-hidden">
        <div className="grid grid-cols-2 border-b border-black/5 dark:border-white/5 bg-neutral-50/70 dark:bg-black/15 p-1.5 gap-1">
          {(["windows", "applications"] as const).map((tab) => (
            <button
              key={tab}
              onClick={() => setActiveTab(tab)}
              className={`rounded-md py-1.5 text-xs font-semibold capitalize transition-all ${
                activeTab === tab
                  ? "bg-white dark:bg-[#383838] text-accent-600 dark:text-accent-400 shadow-sm"
                  : "text-neutral-600 dark:text-neutral-400 hover:text-neutral-900 dark:hover:text-white"
              }`}
            >
              {tab}
            </button>
          ))}
        </div>

        <div className="flex-1 overflow-y-auto p-3 space-y-3">
          {groupedRules.map(([cat, catRules]) => {
            const isCollapsed = collapsedCats[cat];
            const allChecked = catRules.every((r) => checkedMap[r.id]);
            return (
              <div key={cat} className="space-y-1">
                <div className="flex items-center justify-between py-1">
                  <button
                    onClick={() =>
                      setCollapsedCats((p) => ({ ...p, [cat]: !p[cat] }))
                    }
                    className="flex items-center gap-1.5 text-xs font-semibold text-neutral-700 dark:text-neutral-200 hover:text-accent-600"
                  >
                    {isCollapsed ? (
                      <ChevronRight className="h-3.5 w-3.5" />
                    ) : (
                      <ChevronDown className="h-3.5 w-3.5" />
                    )}
                    {cat}
                  </button>
                  <button
                    onClick={() => toggleCategory(catRules)}
                    className="text-neutral-400 hover:text-accent-500"
                    title="Toggle entire category"
                  >
                    {allChecked ? (
                      <CheckSquare className="h-3.5 w-3.5 text-accent-500" />
                    ) : (
                      <Square className="h-3.5 w-3.5" />
                    )}
                  </button>
                </div>

                {!isCollapsed && (
                  <div className="pl-4 space-y-1">
                    {catRules.map((r) => (
                      <label
                        key={r.id}
                        title={r.description}
                        className="flex items-center gap-2 rounded px-1.5 py-1 text-xs cursor-pointer hover:bg-black/5 dark:hover:bg-white/5"
                      >
                        <input
                          type="checkbox"
                          checked={!!checkedMap[r.id]}
                          onChange={() => toggleRule(r.id)}
                          className="h-3.5 w-3.5 accent-accent-500 rounded shrink-0"
                        />
                        <span className="truncate flex-1">{r.name}</span>
                        {r.requiresAdmin && (
                          <span title="Administrator recommended">
                            <Shield className="h-3 w-3 text-amber-500 shrink-0" />
                          </span>
                        )}
                      </label>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </div>

        <div className="border-t border-black/5 dark:border-white/5 px-3 py-2 text-[11px] text-neutral-500 flex items-center justify-between">
          <span>{selectedIds.length} rules checked</span>
          <span className="capitalize">
            Mode: {settings.secureDeleteMode.replace("_", " ")}
          </span>
        </div>
      </div>

      {/* Right Results & Actions Panel */}
      <div className="flex-1 flex flex-col gap-4 overflow-hidden">
        {/* Action Header */}
        <div className="win-card p-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold">Custom Clean</h2>
            <p className="text-xs text-neutral-500 dark:text-neutral-400">
              Analyze first to preview files safely, or run cleaner immediately.
              {settings.cookiesToKeep.length > 0 &&
                ` Preserving ${settings.cookiesToKeep.length} cookie domains.`}
            </p>
          </div>
          <div className="flex items-center gap-2.5">
            <button
              onClick={handleAnalyze}
              disabled={busy !== null}
              className="win-btn-secondary"
            >
              <Search className="h-4 w-4" />
              {busy === "analyze" ? "Analyzing..." : "Analyze"}
            </button>
            <button
              onClick={() =>
                settings.confirmDestructive && !settings.dryRun
                  ? setConfirmOpen(true)
                  : executeClean()
              }
              disabled={busy !== null}
              className="win-btn-primary"
            >
              <Trash2 className="h-4 w-4" />
              {busy === "clean" ? "Cleaning..." : "Run Cleaner"}
            </button>
          </div>
        </div>

        {/* Running Browsers Alert */}
        {summary && summary.runningBrowsers.length > 0 && (
          <div className="win-card p-3.5 border-amber-500/40 bg-amber-500/10 flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5 text-xs text-amber-800 dark:text-amber-200">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>
                Running browsers detected ({summary.runningBrowsers.join(", ")}). Close them to
                clean locked cache, history, and cookie databases completely.
              </span>
            </div>
            <button
              onClick={handleCloseBrowsers}
              className="win-btn-secondary py-1 px-2.5 text-xs shrink-0"
            >
              <XCircle className="h-3.5 w-3.5" /> Close Browsers
            </button>
          </div>
        )}

        {/* Summary Stats */}
        {summary && (
          <div className="grid grid-cols-3 gap-3">
            <div className="win-card p-3.5">
              <div className="text-xs text-neutral-500">
                {summary.dryRun ? "Space to be Removed" : "Space Freed"}
              </div>
              <div className="text-xl font-bold text-accent-600 dark:text-accent-400">
                {formatBytes(summary.totalBytes)}
              </div>
            </div>
            <div className="win-card p-3.5">
              <div className="text-xs text-neutral-500">
                {summary.dryRun ? "Files Found" : "Files Cleaned"}
              </div>
              <div className="text-xl font-bold">{formatNumber(summary.totalFiles)}</div>
            </div>
            <div className="win-card p-3.5">
              <div className="text-xs text-neutral-500">Locked / Skipped • Time</div>
              <div className="text-xl font-bold">
                {formatNumber(summary.skippedLocked)}{" "}
                <span className="text-xs font-normal text-neutral-500">
                  ({(summary.elapsedMs / 1000).toFixed(2)}s)
                </span>
              </div>
            </div>
          </div>
        )}

        {/* Detailed Results Table */}
        <div className="win-card flex-1 overflow-y-auto p-4">
          {!summary ? (
            <div className="h-full flex flex-col items-center justify-center text-center text-neutral-400 gap-2">
              <Search className="h-10 w-10 opacity-40" />
              <div className="text-sm font-medium text-neutral-600 dark:text-neutral-300">
                Ready to Analyze
              </div>
              <p className="text-xs max-w-sm">
                Choose the Windows and Application rules on the left, then click Analyze to inspect
                reclaimable files or Run Cleaner to clean them.
              </p>
            </div>
          ) : summary.results.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-neutral-400 text-sm">
              Your system is already spotless for the selected categories!
            </div>
          ) : (
            <div className="space-y-2">
              {summary.results.map((r) => {
                const open = !!expandedResults[r.ruleId];
                return (
                  <div
                    key={r.ruleId}
                    className="rounded-lg border border-black/5 dark:border-white/5 bg-neutral-50/50 dark:bg-white/[0.02]"
                  >
                    <button
                      onClick={() =>
                        setExpandedResults((p) => ({ ...p, [r.ruleId]: !p[r.ruleId] }))
                      }
                      className="w-full flex items-center justify-between px-3.5 py-2.5 text-left hover:bg-black/[0.03] dark:hover:bg-white/[0.03]"
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        {open ? (
                          <ChevronDown className="h-4 w-4 text-neutral-400" />
                        ) : (
                          <ChevronRight className="h-4 w-4 text-neutral-400" />
                        )}
                        <span className="text-xs font-semibold text-neutral-500">
                          {r.category}
                        </span>
                        <span className="text-xs text-neutral-400">•</span>
                        <span className="text-sm font-medium truncate">{r.name}</span>
                        {r.notes && (
                          <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] text-amber-700 dark:text-amber-300">
                            {r.notes}
                          </span>
                        )}
                      </div>
                      <div className="flex items-center gap-4 text-xs shrink-0">
                        <span className="text-neutral-500">{formatNumber(r.fileCount)} files</span>
                        <span className="font-semibold w-20 text-right">
                          {formatBytes(r.totalBytes)}
                        </span>
                      </div>
                    </button>

                    {open && r.sampleFiles.length > 0 && (
                      <div className="border-t border-black/5 dark:border-white/5 px-4 py-2 space-y-1 font-mono text-[11px] text-neutral-500 dark:text-neutral-400">
                        {r.sampleFiles.map((f, idx) => (
                          <div key={idx} className="truncate">
                            {f}
                          </div>
                        ))}
                        {r.fileCount > r.sampleFiles.length && (
                          <div className="italic text-neutral-400">
                            ...and {formatNumber(r.fileCount - r.sampleFiles.length)} more items
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>

      <ConfirmDialog
        open={confirmOpen}
        title="Run Custom Cleaner?"
        description={`This will permanently clean ${selectedIds.length} selected Windows & Application rule(s) using "${settings.secureDeleteMode}" deletion mode.\n\nCookies in your "Cookies to Keep" list (${settings.cookiesToKeep.length} domains) and paths in your Exclude list will be preserved.`}
        confirmLabel="Run Cleaner"
        danger
        onConfirm={executeClean}
        onCancel={() => setConfirmOpen(false)}
      />
    </div>
  );
};
