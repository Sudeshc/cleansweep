import React, { useState } from "react";
import {
  ShieldCheck,
  HardDrive,
  Gauge,
  Lock,
  Sparkles,
  RefreshCw,
  CheckCircle2,
  ArrowRight,
} from "lucide-react";
import { api } from "../api";
import { AppSettings, formatBytes, formatNumber, HealthCheckFixResult, HealthCheckScan } from "../types";

interface Props {
  settings: AppSettings;
  onNavigate: (section: string, subTab?: string) => void;
  notify: (msg: string, type?: "info" | "success" | "error") => void;
}

export const HealthCheckView: React.FC<Props> = ({ settings, onNavigate, notify }) => {
  const [scanning, setScanning] = useState(false);
  const [fixing, setFixing] = useState(false);
  const [scan, setScan] = useState<HealthCheckScan | null>(null);
  const [fixResult, setFixResult] = useState<HealthCheckFixResult | null>(null);
  const [cleanPrivacy, setCleanPrivacy] = useState(true);
  const [cleanSpace, setCleanSpace] = useState(true);
  const [updateApps, setUpdateApps] = useState(false);

  const handleScan = async () => {
    setScanning(true);
    setFixResult(null);
    try {
      const res = await api.scanHealthCheck();
      setScan(res);
      notify(`Health Check complete — PC Score: ${res.score}/100`, "success");
    } catch (e: any) {
      notify(`Scan failed: ${e}`, "error");
    } finally {
      setScanning(false);
    }
  };

  const handleFix = async () => {
    setFixing(true);
    try {
      const res = await api.fixHealthCheck(cleanPrivacy, cleanSpace, updateApps);
      setFixResult(res);
      notify(
        `${res.dryRun ? "[Dry-Run] " : ""}PC tuned! Freed ${formatBytes(res.spaceFreedBytes)}${
          res.appsUpdated > 0 ? ` • Updated ${res.appsUpdated} app(s)` : ""
        }`,
        "success"
      );
      const refreshed = await api.scanHealthCheck();
      setScan(refreshed);
    } catch (e: any) {
      notify(`Health Check fix failed: ${e}`, "error");
    } finally {
      setFixing(false);
    }
  };

  const score = fixResult ? Math.max(scan?.score ?? 0, fixResult.newScore) : scan?.score ?? null;
  const ringColor =
    score === null
      ? "#0078d4"
      : score >= 80
      ? "#10b981"
      : score >= 55
      ? "#f59e0b"
      : "#ef4444";

  return (
    <div className="space-y-5">
      {/* Hero Banner */}
      <div className="win-card p-6 flex flex-col lg:flex-row items-center justify-between gap-6">
        <div className="flex items-center gap-6">
          {/* Circular Health Score Gauge */}
          <div className="relative flex h-28 w-28 shrink-0 items-center justify-center">
            <svg className="h-28 w-28 -rotate-90" viewBox="0 0 100 100">
              <circle
                cx="50"
                cy="50"
                r="42"
                fill="none"
                stroke="currentColor"
                strokeWidth="8"
                className="text-neutral-200 dark:text-neutral-700"
              />
              <circle
                cx="50"
                cy="50"
                r="42"
                fill="none"
                stroke={ringColor}
                strokeWidth="8"
                strokeLinecap="round"
                strokeDasharray={`${((score ?? 0) / 100) * 264} 264`}
                className="transition-all duration-700"
              />
            </svg>
            <div className="absolute inset-0 flex flex-col items-center justify-center">
              {scanning ? (
                <RefreshCw className="h-7 w-7 animate-spin text-accent-500" />
              ) : score !== null ? (
                <>
                  <span className="text-2xl font-bold tracking-tight">{score}</span>
                  <span className="text-[11px] text-neutral-500 dark:text-neutral-400">
                    / 100
                  </span>
                </>
              ) : (
                <Sparkles className="h-7 w-7 text-accent-500" />
              )}
            </div>
          </div>

          <div className="space-y-1.5">
            <h1 className="text-xl font-semibold tracking-tight">PC Health Check</h1>
            <p className="text-sm text-neutral-500 dark:text-neutral-400 max-w-xl">
              {scan
                ? score! >= 85
                  ? "Your Windows 11 PC is looking healthy and responsive."
                  : "We found junk files, trackers, startup items, or software updates that can improve your PC."
                : "Scan your PC across Privacy, Space, Speed, and Security in one click — just like CCleaner Health Check."}
            </p>
            {settings.dryRun && (
              <span className="inline-flex items-center rounded-full bg-amber-500/15 px-2.5 py-0.5 text-xs font-medium text-amber-700 dark:text-amber-300">
                Dry-Run Mode active — changes will be simulated safely
              </span>
            )}
          </div>
        </div>

        <div className="flex items-center gap-3 shrink-0">
          <button
            onClick={handleScan}
            disabled={scanning || fixing}
            className={scan ? "win-btn-secondary" : "win-btn-primary px-6 py-2.5"}
          >
            <RefreshCw className={`h-4 w-4 ${scanning ? "animate-spin" : ""}`} />
            {scanning ? "Scanning PC..." : scan ? "Rescan PC" : "Start Health Check"}
          </button>

          {scan && (
            <button
              onClick={handleFix}
              disabled={fixing || scanning || (!cleanPrivacy && !cleanSpace && !updateApps)}
              className="win-btn-primary px-6 py-2.5"
            >
              <Sparkles className="h-4 w-4" />
              {fixing ? "Making it Better..." : "Make it Better"}
            </button>
          )}
        </div>
      </div>

      {/* 4 Health Check Pillars */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {/* Privacy */}
        <div className="win-card p-5 flex flex-col justify-between gap-4">
          <div className="flex items-start justify-between">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-sky-500/10 text-sky-600 dark:text-sky-400">
                <Lock className="h-5 w-5" />
              </div>
              <div>
                <h3 className="font-semibold">Privacy</h3>
                <p className="text-xs text-neutral-500 dark:text-neutral-400">
                  Trackers, cookies & browser history
                </p>
              </div>
            </div>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={cleanPrivacy}
                onChange={(e) => setCleanPrivacy(e.target.checked)}
                className="h-4 w-4 accent-accent-500 rounded"
              />
              Clean
            </label>
          </div>
          <div className="flex items-baseline justify-between border-t border-black/5 dark:border-white/5 pt-3">
            <div>
              <div className="text-2xl font-bold">
                {scan ? formatNumber(scan.privacyTrackers) : "—"}
              </div>
              <div className="text-xs text-neutral-500 dark:text-neutral-400">
                {scan
                  ? `trackers to remove (${formatBytes(scan.privacyBytes)})`
                  : "Run scan to inspect"}
              </div>
            </div>
            <button
              onClick={() => onNavigate("options", "cookies")}
              className="text-xs font-medium text-accent-600 dark:text-accent-400 hover:underline flex items-center gap-1"
            >
              Manage Cookies <ArrowRight className="h-3 w-3" />
            </button>
          </div>
        </div>

        {/* Space */}
        <div className="win-card p-5 flex flex-col justify-between gap-4">
          <div className="flex items-start justify-between">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-emerald-500/10 text-emerald-600 dark:text-emerald-400">
                <HardDrive className="h-5 w-5" />
              </div>
              <div>
                <h3 className="font-semibold">Space</h3>
                <p className="text-xs text-neutral-500 dark:text-neutral-400">
                  Temp files, caches, Recycle Bin & logs
                </p>
              </div>
            </div>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={cleanSpace}
                onChange={(e) => setCleanSpace(e.target.checked)}
                className="h-4 w-4 accent-accent-500 rounded"
              />
              Clean
            </label>
          </div>
          <div className="flex items-baseline justify-between border-t border-black/5 dark:border-white/5 pt-3">
            <div>
              <div className="text-2xl font-bold">
                {scan ? formatBytes(scan.spaceJunkBytes) : "—"}
              </div>
              <div className="text-xs text-neutral-500 dark:text-neutral-400">
                {scan
                  ? `junk across ${formatNumber(scan.spaceJunkFiles)} files`
                  : "Run scan to inspect"}
              </div>
            </div>
            <button
              onClick={() => onNavigate("custom_clean")}
              className="text-xs font-medium text-accent-600 dark:text-accent-400 hover:underline flex items-center gap-1"
            >
              Custom Clean <ArrowRight className="h-3 w-3" />
            </button>
          </div>
        </div>

        {/* Speed */}
        <div className="win-card p-5 flex flex-col justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-amber-500/10 text-amber-600 dark:text-amber-400">
              <Gauge className="h-5 w-5" />
            </div>
            <div>
              <h3 className="font-semibold">Speed</h3>
              <p className="text-xs text-neutral-500 dark:text-neutral-400">
                Startup programs slowing down boot
              </p>
            </div>
          </div>
          <div className="flex items-baseline justify-between border-t border-black/5 dark:border-white/5 pt-3">
            <div>
              <div className="text-2xl font-bold">
                {scan ? formatNumber(scan.speedStartupApps) : "—"}
              </div>
              <div className="text-xs text-neutral-500 dark:text-neutral-400">
                {scan ? "active startup programs" : "Run scan to inspect"}
              </div>
            </div>
            <button
              onClick={() => onNavigate("optimizer")}
              className="text-xs font-medium text-accent-600 dark:text-accent-400 hover:underline flex items-center gap-1"
            >
              Optimize Speed <ArrowRight className="h-3 w-3" />
            </button>
          </div>
        </div>

        {/* Security */}
        <div className="win-card p-5 flex flex-col justify-between gap-4">
          <div className="flex items-start justify-between">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-purple-500/10 text-purple-600 dark:text-purple-400">
                <ShieldCheck className="h-5 w-5" />
              </div>
              <div>
                <h3 className="font-semibold">Security</h3>
                <p className="text-xs text-neutral-500 dark:text-neutral-400">
                  Outdated apps detected via winget
                </p>
              </div>
            </div>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={updateApps}
                onChange={(e) => setUpdateApps(e.target.checked)}
                className="h-4 w-4 accent-accent-500 rounded"
              />
              Update
            </label>
          </div>
          <div className="flex items-baseline justify-between border-t border-black/5 dark:border-white/5 pt-3">
            <div>
              <div className="text-2xl font-bold">
                {scan ? formatNumber(scan.securityOutdatedApps) : "—"}
              </div>
              <div className="text-xs text-neutral-500 dark:text-neutral-400">
                {scan ? "apps with updates available" : "Run scan to inspect"}
              </div>
            </div>
            <button
              onClick={() => onNavigate("tools", "updater")}
              className="text-xs font-medium text-accent-600 dark:text-accent-400 hover:underline flex items-center gap-1"
            >
              Software Updater <ArrowRight className="h-3 w-3" />
            </button>
          </div>
        </div>
      </div>

      {/* Fix Report or Scan Breakdown */}
      {fixResult && (
        <div className="win-card p-4 border-emerald-500/30 bg-emerald-500/5">
          <div className="flex items-center gap-2 font-semibold text-emerald-700 dark:text-emerald-300 mb-2">
            <CheckCircle2 className="h-5 w-5" />
            Health Check Optimization Complete {fixResult.dryRun ? "(Dry-Run)" : ""}
          </div>
          <ul className="space-y-1 text-sm text-neutral-700 dark:text-neutral-300">
            {fixResult.log.map((line, i) => (
              <li key={i}>• {line}</li>
            ))}
          </ul>
        </div>
      )}

      {scan && (
        <div className="win-card p-4 space-y-2">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-neutral-500">
            Scan Diagnostics
          </h4>
          <ul className="space-y-1 text-sm text-neutral-700 dark:text-neutral-300">
            {scan.details.map((d, i) => (
              <li key={i}>• {d}</li>
            ))}
          </ul>
          {scan.outdatedAppNames.length > 0 && (
            <div className="pt-2 flex flex-wrap gap-1.5">
              {scan.outdatedAppNames.slice(0, 12).map((name) => (
                <span
                  key={name}
                  className="rounded-md bg-purple-500/10 px-2 py-0.5 text-xs text-purple-700 dark:text-purple-300"
                >
                  {name}
                </span>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
