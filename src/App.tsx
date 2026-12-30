import React, { useEffect, useState } from "react";
import {
  Sparkles,
  Brush,
  Gauge,
  Cpu,
  Database,
  Wrench,
  Settings,
  Shield,
  ShieldAlert,
  Sun,
  Moon,
  Monitor,
  FlaskConical,
  CheckCircle2,
  AlertCircle,
  Info,
} from "lucide-react";
import { api } from "./api";
import { AppSettings, formatBytes, SystemInfo } from "./types";
import { HealthCheckView } from "./views/HealthCheckView";
import { CustomCleanView } from "./views/CustomCleanView";
import { PerformanceOptimizerView } from "./views/PerformanceOptimizerView";
import { DriverUpdaterView } from "./views/DriverUpdaterView";
import { RegistryCleanerView } from "./views/RegistryCleanerView";
import { ToolsView, ToolSubTab } from "./views/ToolsView";
import { OptionsSubTab, OptionsView } from "./views/OptionsView";

type Section =
  | "health_check"
  | "custom_clean"
  | "optimizer"
  | "drivers"
  | "registry"
  | "tools"
  | "options";

interface Toast {
  id: number;
  message: string;
  type: "info" | "success" | "error";
}

const NAV_ITEMS: {
  id: Section;
  label: string;
  icon: React.FC<{ className?: string }>;
}[] = [
  { id: "health_check", label: "Health Check", icon: Sparkles },
  { id: "custom_clean", label: "Custom Clean", icon: Brush },
  { id: "optimizer", label: "Performance Optimizer", icon: Gauge },
  { id: "drivers", label: "Driver Updater", icon: Cpu },
  { id: "registry", label: "Registry", icon: Database },
  { id: "tools", label: "Tools", icon: Wrench },
  { id: "options", label: "Options", icon: Settings },
];

export default function App() {
  const [section, setSection] = useState<Section>("health_check");
  const [toolSubTab, setToolSubTab] = useState<ToolSubTab | undefined>(undefined);
  const [optSubTab, setOptSubTab] = useState<OptionsSubTab | undefined>(undefined);
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);

  const notify = (message: string, type: "info" | "success" | "error" = "info") => {
    const id = Date.now() + Math.random();
    setToasts((prev) => [...prev.slice(-3), { id, message, type }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4500);
  };

  useEffect(() => {
    api.getSystemInfo().then(setSystemInfo).catch(() => {});
    api.getSettings().then(setSettings).catch(() => {});
  }, []);

  // Apply Light / Dark / System theme class
  useEffect(() => {
    if (!settings) return;
    const root = document.documentElement;
    const apply = (dark: boolean) => {
      root.classList.toggle("dark", dark);
    };
    if (settings.theme === "dark") {
      apply(true);
    } else if (settings.theme === "light") {
      apply(false);
    } else {
      const mq = window.matchMedia("(prefers-color-scheme: dark)");
      apply(mq.matches);
      const handler = (e: MediaQueryListEvent) => apply(e.matches);
      mq.addEventListener("change", handler);
      return () => mq.removeEventListener("change", handler);
    }
  }, [settings?.theme]);

  const updateSettings = async (next: AppSettings) => {
    setSettings(next);
    try {
      await api.saveSettings(next);
    } catch (e: any) {
      notify(`Failed to save settings: ${e}`, "error");
    }
  };

  const navigate = (target: string, sub?: string) => {
    setSection(target as Section);
    if (target === "tools" && sub) setToolSubTab(sub as ToolSubTab);
    if (target === "options" && sub) setOptSubTab(sub as OptionsSubTab);
  };

  const cycleTheme = () => {
    if (!settings) return;
    const order: AppSettings["theme"][] = ["system", "light", "dark"];
    const next = order[(order.indexOf(settings.theme) + 1) % order.length];
    updateSettings({ ...settings, theme: next });
  };

  const toggleDryRun = () => {
    if (!settings) return;
    const next = !settings.dryRun;
    updateSettings({ ...settings, dryRun: next });
    notify(
      next
        ? "Dry-Run Mode ENABLED — destructive actions will be simulated safely."
        : "Dry-Run Mode DISABLED — live Windows actions are active.",
      "info"
    );
  };

  if (!settings) {
    return (
      <div className="h-screen w-screen flex items-center justify-center text-sm text-neutral-500">
        Loading CleanSweep...
      </div>
    );
  }

  return (
    <div className="h-screen w-screen flex flex-col overflow-hidden bg-[var(--bg-mica)] text-[var(--text-primary)]">
      {/* Top Windows 11 System Specs Bar */}
      <header className="h-14 shrink-0 border-b border-black/5 dark:border-white/5 bg-white/70 dark:bg-[#242424]/90 backdrop-blur-md px-4 flex items-center justify-between gap-4">
        <div className="flex items-center gap-3 min-w-0">
          <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br from-accent-500 to-sky-400 text-white font-bold shadow-sm">
            C
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <span className="font-semibold text-sm tracking-tight">CleanSweep</span>
              <span className="text-[11px] text-neutral-400">v1.4.1</span>
            </div>
            <div className="text-[11px] text-neutral-500 dark:text-neutral-400 truncate max-w-[540px]">
              {systemInfo
                ? `${systemInfo.osName} ${systemInfo.osVersion} • ${systemInfo.cpuName} • ${formatBytes(
                    systemInfo.totalRamBytes,
                    0
                  )} RAM • ${systemInfo.gpuName}`
                : "Detecting Windows 11 hardware..."}
            </div>
          </div>
        </div>

        {/* Top Right Quick Controls: Dry-Run, Admin UAC, Theme */}
        <div className="flex items-center gap-2 shrink-0">
          <button
            onClick={toggleDryRun}
            title="Toggle Dry-Run Simulation Mode"
            className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium border transition-all ${
              settings.dryRun
                ? "border-amber-500/50 bg-amber-500/15 text-amber-700 dark:text-amber-300"
                : "border-black/10 dark:border-white/10 hover:bg-black/5 dark:hover:bg-white/5 text-neutral-600 dark:text-neutral-300"
            }`}
          >
            <FlaskConical className="h-3.5 w-3.5" />
            {settings.dryRun ? "Dry-Run: ON" : "Dry-Run: OFF"}
          </button>

          {systemInfo?.isAdmin ? (
            <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 px-3 py-1 text-xs font-medium text-emerald-700 dark:text-emerald-300">
              <Shield className="h-3.5 w-3.5" /> Administrator
            </span>
          ) : (
            <button
              onClick={() =>
                api.restartAsAdmin().catch((e) => notify(String(e), "error"))
              }
              title="Restart CleanSweep with Administrator privileges for Event Logs, System Restore, Services & HKLM Registry"
              className="inline-flex items-center gap-1.5 rounded-full border border-accent-500/40 bg-accent-500/10 px-3 py-1 text-xs font-medium text-accent-700 dark:text-accent-300 hover:bg-accent-500/20"
            >
              <ShieldAlert className="h-3.5 w-3.5" /> Run as Admin
            </button>
          )}

          <button
            onClick={cycleTheme}
            title={`Theme: ${settings.theme} (click to switch)`}
            className="flex h-8 w-8 items-center justify-center rounded-md border border-black/10 dark:border-white/10 hover:bg-black/5 dark:hover:bg-white/5"
          >
            {settings.theme === "dark" ? (
              <Moon className="h-4 w-4" />
            ) : settings.theme === "light" ? (
              <Sun className="h-4 w-4" />
            ) : (
              <Monitor className="h-4 w-4" />
            )}
          </button>
        </div>
      </header>

      {/* Main Shell: Fluent Left Navigation Rail + Content */}
      <div className="flex flex-1 overflow-hidden">
        <aside className="w-56 shrink-0 border-r border-black/5 dark:border-white/5 bg-white/40 dark:bg-[#1f1f1f]/60 p-2.5 flex flex-col justify-between">
          <nav className="space-y-1">
            {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
              const active = section === id;
              return (
                <button
                  key={id}
                  onClick={() => setSection(id)}
                  className={`relative w-full flex items-center gap-3 rounded-md px-3 py-2.5 text-[13px] font-medium transition-all ${
                    active
                      ? "bg-white dark:bg-[#2f2f2f] text-accent-600 dark:text-accent-400 shadow-sm"
                      : "text-neutral-700 dark:text-neutral-300 hover:bg-black/[0.04] dark:hover:bg-white/[0.05]"
                  }`}
                >
                  {active && (
                    <span className="absolute left-0 top-2 bottom-2 w-[3px] rounded-full bg-accent-500" />
                  )}
                  <Icon className="h-4 w-4 shrink-0" />
                  <span className="truncate">{label}</span>
                </button>
              );
            })}
          </nav>

          {/* Primary Drive Mini Storage Widget */}
          {systemInfo?.drives[0] && (
            <div className="win-card p-3 space-y-1.5 text-[11px]">
              <div className="flex justify-between font-medium">
                <span>
                  {systemInfo.drives[0].label} ({systemInfo.drives[0].letter})
                </span>
                <span className="text-neutral-500">
                  {formatBytes(systemInfo.drives[0].freeBytes, 0)} free
                </span>
              </div>
              <div className="h-1.5 rounded-full bg-neutral-200 dark:bg-neutral-700 overflow-hidden">
                <div
                  className="h-full bg-accent-500"
                  style={{
                    width: `${
                      ((systemInfo.drives[0].totalBytes - systemInfo.drives[0].freeBytes) /
                        Math.max(systemInfo.drives[0].totalBytes, 1)) *
                      100
                    }%`,
                  }}
                />
              </div>
            </div>
          )}
        </aside>

        {/* Active View Surface */}
        <main className="flex-1 overflow-y-auto p-5">
          {section === "health_check" && (
            <HealthCheckView settings={settings} onNavigate={navigate} notify={notify} />
          )}
          {section === "custom_clean" && (
            <CustomCleanView
              settings={settings}
              onUpdateSettings={updateSettings}
              notify={notify}
            />
          )}
          {section === "optimizer" && <PerformanceOptimizerView notify={notify} />}
          {section === "drivers" && <DriverUpdaterView notify={notify} />}
          {section === "registry" && (
            <RegistryCleanerView settings={settings} notify={notify} />
          )}
          {section === "tools" && (
            <ToolsView
              initialTab={toolSubTab}
              systemInfo={systemInfo}
              settings={settings}
              notify={notify}
            />
          )}
          {section === "options" && (
            <OptionsView
              initialTab={optSubTab}
              settings={settings}
              systemInfo={systemInfo}
              onUpdateSettings={updateSettings}
              notify={notify}
            />
          )}
        </main>
      </div>

      {/* Fluent Toast Stack */}
      <div className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-md pointer-events-none">
        {toasts.map((t) => (
          <div
            key={t.id}
            className={`pointer-events-auto win-card shadow-fluent-lg px-4 py-2.5 text-xs flex items-center gap-2.5 border ${
              t.type === "error"
                ? "border-red-500/40 bg-red-50 dark:bg-[#3a2020] text-red-800 dark:text-red-200"
                : t.type === "success"
                ? "border-emerald-500/40 bg-emerald-50 dark:bg-[#1e3328] text-emerald-800 dark:text-emerald-200"
                : "border-accent-500/30"
            }`}
          >
            {t.type === "error" ? (
              <AlertCircle className="h-4 w-4 shrink-0" />
            ) : t.type === "success" ? (
              <CheckCircle2 className="h-4 w-4 shrink-0" />
            ) : (
              <Info className="h-4 w-4 shrink-0 text-accent-500" />
            )}
            <span>{t.message}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
