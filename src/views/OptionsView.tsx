import React, { useEffect, useState } from "react";
import {
  Settings,
  Cookie,
  FolderPlus,
  ShieldOff,
  CalendarClock,
  Activity,
  Info,
  ArrowRight,
  ArrowLeft,
  Sparkles,
  FolderOpen,
  Trash2,
  Plus,
  RefreshCw,
} from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import { AppSettings, CookieDomainInfo, CustomRulePath, ScheduleConfig, SystemInfo } from "../types";

export type OptionsSubTab =
  | "settings"
  | "cookies"
  | "include"
  | "exclude"
  | "scheduling"
  | "smart_cleaning"
  | "about";

interface Props {
  initialTab?: OptionsSubTab;
  settings: AppSettings;
  systemInfo: SystemInfo | null;
  onUpdateSettings: (next: AppSettings) => void;
  notify: (msg: string, type?: "info" | "success" | "error") => void;
}

const OPTION_TABS: { id: OptionsSubTab; label: string; icon: React.FC<{ className?: string }> }[] = [
  { id: "settings", label: "Settings", icon: Settings },
  { id: "cookies", label: "Cookies", icon: Cookie },
  { id: "include", label: "Include", icon: FolderPlus },
  { id: "exclude", label: "Exclude", icon: ShieldOff },
  { id: "scheduling", label: "Scheduling", icon: CalendarClock },
  { id: "smart_cleaning", label: "Smart Cleaning", icon: Activity },
  { id: "about", label: "About & Backups", icon: Info },
];

export const OptionsView: React.FC<Props> = ({
  initialTab,
  settings,
  systemInfo,
  onUpdateSettings,
  notify,
}) => {
  const [subTab, setSubTab] = useState<OptionsSubTab>(initialTab || "settings");

  useEffect(() => {
    if (initialTab) setSubTab(initialTab);
  }, [initialTab]);

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left Options Menu */}
      <div className="win-card w-56 shrink-0 p-2 space-y-1">
        {OPTION_TABS.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            onClick={() => setSubTab(id)}
            className={`w-full flex items-center gap-2.5 rounded-md px-3 py-2 text-xs font-medium transition-all ${
              subTab === id
                ? "bg-accent-500 text-white shadow-sm"
                : "text-neutral-600 dark:text-neutral-300 hover:bg-black/5 dark:hover:bg-white/5"
            }`}
          >
            <Icon className="h-4 w-4" />
            {label}
          </button>
        ))}
      </div>

      {/* Right Content */}
      <div className="flex-1 overflow-y-auto pr-1">
        {subTab === "settings" && (
          <GeneralSettingsTab settings={settings} onUpdate={onUpdateSettings} notify={notify} />
        )}
        {subTab === "cookies" && (
          <CookiesManagerTab settings={settings} onUpdate={onUpdateSettings} notify={notify} />
        )}
        {subTab === "include" && (
          <CustomPathsTab
            title="Custom Files & Folders to Include"
            description="Files and folders added here will be cleaned whenever 'Custom Files and Folders' is checked in Custom Clean."
            items={settings.includePaths}
            allowRegistry={false}
            onChange={(includePaths) => onUpdateSettings({ ...settings, includePaths })}
          />
        )}
        {subTab === "exclude" && (
          <CustomPathsTab
            title="Files, Folders & Registry Keys to Exclude"
            description="Paths and Registry keys listed here will ALWAYS be skipped during Custom Clean and Registry Cleaner."
            items={settings.excludePaths}
            allowRegistry={true}
            onChange={(excludePaths) => onUpdateSettings({ ...settings, excludePaths })}
          />
        )}
        {subTab === "scheduling" && <SchedulingTab notify={notify} />}
        {subTab === "smart_cleaning" && (
          <SmartCleaningTab settings={settings} onUpdate={onUpdateSettings} />
        )}
        {subTab === "about" && (
          <AboutTab systemInfo={systemInfo} settings={settings} notify={notify} />
        )}
      </div>
    </div>
  );
};

// ==================== GENERAL SETTINGS ====================
const GeneralSettingsTab: React.FC<{
  settings: AppSettings;
  onUpdate: (s: AppSettings) => void;
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ settings, onUpdate, notify }) => {
  const patch = (partial: Partial<AppSettings>) => {
    onUpdate({ ...settings, ...partial });
    notify("Settings saved.", "success");
  };

  return (
    <div className="win-card p-5 space-y-5">
      <div>
        <h2 className="text-base font-semibold">General Settings</h2>
        <p className="text-xs text-neutral-500">
          Configure appearance, deletion security, safety backups, and Dry-Run simulation mode.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div className="space-y-1.5">
          <label className="text-xs font-semibold text-neutral-500">Windows 11 Theme</label>
          <select
            value={settings.theme}
            onChange={(e) => patch({ theme: e.target.value as any })}
            className="win-input w-full text-sm"
          >
            <option value="system">Use Windows System Theme</option>
            <option value="light">Light Mode</option>
            <option value="dark">Dark Mode</option>
          </select>
        </div>

        <div className="space-y-1.5">
          <label className="text-xs font-semibold text-neutral-500">Secure File Deletion Mode</label>
          <select
            value={settings.secureDeleteMode}
            onChange={(e) => patch({ secureDeleteMode: e.target.value as any })}
            className="win-input w-full text-sm"
          >
            <option value="normal">Normal File Deletion (Fast)</option>
            <option value="simple_1">Secure Overwrite — Simple (1 pass)</option>
            <option value="dod_3">Secure Overwrite — DOD 5220.22-M (3 passes)</option>
            <option value="nsa_7">Secure Overwrite — NSA (7 passes)</option>
            <option value="gutmann_35">Secure Overwrite — Gutmann (35 passes)</option>
          </select>
        </div>
      </div>

      <div className="space-y-3 border-t border-black/5 dark:border-white/5 pt-4">
        <ToggleRow
          title="Dry-Run / Simulation Mode"
          desc="When ON, scans real files & registry but simulates every destructive action without deleting or modifying anything on disk."
          checked={settings.dryRun}
          highlight={settings.dryRun}
          onChange={(v) => patch({ dryRun: v })}
        />
        <ToggleRow
          title="Automatic Registry .reg Backup"
          desc="Automatically export affected Windows Registry keys to %APPDATA%\\CleanSweep\\Backups before fixing issues."
          checked={settings.autoRegistryBackup}
          onChange={(v) => patch({ autoRegistryBackup: v })}
        />
        <ToggleRow
          title="Confirm Destructive Operations"
          desc="Display a confirmation modal before running Custom Clean, Registry fixes, or Drive Wiper."
          checked={settings.confirmDestructive}
          onChange={(v) => patch({ confirmDestructive: v })}
        />
        <ToggleRow
          title="Run CleanSweep when Windows starts"
          desc="Adds CleanSweep to HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run."
          checked={settings.runAtStartup}
          onChange={(v) => patch({ runAtStartup: v })}
        />
        <ToggleRow
          title="Minimize to System Tray on Close"
          desc="Keep CleanSweep running in the Windows 11 notification tray for Quick Clean."
          checked={settings.minimizeToTray}
          onChange={(v) => patch({ minimizeToTray: v })}
        />
      </div>
    </div>
  );
};

const ToggleRow: React.FC<{
  title: string;
  desc: string;
  checked: boolean;
  highlight?: boolean;
  onChange: (v: boolean) => void;
}> = ({ title, desc, checked, highlight, onChange }) => (
  <label
    className={`flex items-start justify-between gap-4 rounded-lg p-3 border cursor-pointer transition-all ${
      highlight
        ? "border-amber-500/40 bg-amber-500/10"
        : "border-black/5 dark:border-white/5 hover:bg-black/[0.02] dark:hover:bg-white/[0.02]"
    }`}
  >
    <div>
      <div className="text-sm font-medium">{title}</div>
      <div className="text-xs text-neutral-500 dark:text-neutral-400">{desc}</div>
    </div>
    <input
      type="checkbox"
      checked={checked}
      onChange={(e) => onChange(e.target.checked)}
      className="mt-1 h-4 w-4 accent-accent-500 shrink-0"
    />
  </label>
);

// ==================== COOKIES MANAGER ====================
const CookiesManagerTab: React.FC<{
  settings: AppSettings;
  onUpdate: (s: AppSettings) => void;
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ settings, onUpdate, notify }) => {
  const [cookies, setCookies] = useState<CookieDomainInfo[]>([]);
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");
  const [newDomain, setNewDomain] = useState("");
  const [selLeft, setSelLeft] = useState<string | null>(null);
  const [selRight, setSelRight] = useState<string | null>(null);

  const load = async () => {
    setLoading(true);
    try {
      setCookies(await api.scanCookies());
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, []);

  const keepSet = new Set(settings.cookiesToKeep.map((d) => d.toLowerCase()));
  const deletable = cookies.filter(
    (c) =>
      !keepSet.has(c.domain.toLowerCase()) &&
      (!search || c.domain.toLowerCase().includes(search.toLowerCase()))
  );

  const moveToKeep = (domain: string) => {
    if (!domain || keepSet.has(domain.toLowerCase())) return;
    onUpdate({
      ...settings,
      cookiesToKeep: [...settings.cookiesToKeep, domain.toLowerCase()].sort(),
    });
    setSelLeft(null);
  };

  const removeFromKeep = (domain: string) => {
    onUpdate({
      ...settings,
      cookiesToKeep: settings.cookiesToKeep.filter((d) => d !== domain),
    });
    setSelRight(null);
  };

  const runIntelligent = async () => {
    const suggested = await api.intelligentCookieScan();
    const merged = Array.from(new Set([...settings.cookiesToKeep, ...suggested])).sort();
    onUpdate({ ...settings, cookiesToKeep: merged });
    notify(`Intelligent Scan protected ${suggested.length} common login domain(s).`, "success");
  };

  return (
    <div className="win-card p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-base font-semibold">Browser Cookies Manager</h2>
          <p className="text-xs text-neutral-500">
            Move domains to "Cookies to Keep" to stay signed in to favorite sites during cleaning.
          </p>
        </div>
        <div className="flex gap-2">
          <button onClick={runIntelligent} className="win-btn-primary text-xs">
            <Sparkles className="h-3.5 w-3.5" /> Intelligent Scan
          </button>
          <button onClick={load} disabled={loading} className="win-btn-secondary text-xs">
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} /> Rescan
          </button>
        </div>
      </div>

      <input
        value={search}
        onChange={(e) => setSearch(e.target.value)}
        placeholder="Filter cookie domains..."
        className="win-input w-full text-xs"
      />

      <div className="grid grid-cols-[1fr_auto_1fr] gap-3 items-center">
        {/* Cookies on Computer */}
        <div className="win-layer flex flex-col h-80 overflow-hidden">
          <div className="border-b border-black/5 dark:border-white/5 px-3 py-2 text-xs font-semibold text-neutral-500">
            Cookies to Delete ({deletable.length})
          </div>
          <div className="flex-1 overflow-y-auto divide-y divide-black/5 dark:divide-white/5 text-xs">
            {deletable.map((c) => (
              <button
                key={`${c.browser}-${c.domain}`}
                onClick={() => setSelLeft(c.domain)}
                onDoubleClick={() => moveToKeep(c.domain)}
                className={`w-full px-3 py-1.5 text-left flex justify-between ${
                  selLeft === c.domain
                    ? "bg-accent-500 text-white"
                    : "hover:bg-black/5 dark:hover:bg-white/5"
                }`}
              >
                <span className="truncate">{c.domain}</span>
                <span className="text-[10px] opacity-75 shrink-0 ml-2">{c.browser}</span>
              </button>
            ))}
          </div>
        </div>

        {/* Arrow Controls */}
        <div className="flex flex-col gap-2">
          <button
            disabled={!selLeft}
            onClick={() => selLeft && moveToKeep(selLeft)}
            className="win-btn-secondary p-2"
            title="Keep selected domain"
          >
            <ArrowRight className="h-4 w-4" />
          </button>
          <button
            disabled={!selRight}
            onClick={() => selRight && removeFromKeep(selRight)}
            className="win-btn-secondary p-2"
            title="Remove from Keep list"
          >
            <ArrowLeft className="h-4 w-4" />
          </button>
        </div>

        {/* Cookies to Keep */}
        <div className="win-layer flex flex-col h-80 overflow-hidden">
          <div className="border-b border-black/5 dark:border-white/5 px-3 py-2 text-xs font-semibold text-emerald-600 dark:text-emerald-400">
            Cookies to Keep ({settings.cookiesToKeep.length})
          </div>
          <div className="flex-1 overflow-y-auto divide-y divide-black/5 dark:divide-white/5 text-xs">
            {settings.cookiesToKeep.map((dom) => (
              <button
                key={dom}
                onClick={() => setSelRight(dom)}
                onDoubleClick={() => removeFromKeep(dom)}
                className={`w-full px-3 py-1.5 text-left ${
                  selRight === dom
                    ? "bg-accent-500 text-white"
                    : "hover:bg-black/5 dark:hover:bg-white/5"
                }`}
              >
                {dom}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Manual add domain */}
      <div className="flex gap-2">
        <input
          value={newDomain}
          onChange={(e) => setNewDomain(e.target.value)}
          placeholder="Add domain manually (e.g. example.com)"
          className="win-input flex-1 text-xs"
        />
        <button
          onClick={() => {
            if (newDomain.trim()) {
              moveToKeep(newDomain.trim());
              setNewDomain("");
            }
          }}
          className="win-btn-secondary text-xs"
        >
          <Plus className="h-3.5 w-3.5" /> Add to Keep
        </button>
      </div>
    </div>
  );
};

// ==================== INCLUDE / EXCLUDE ====================
const CustomPathsTab: React.FC<{
  title: string;
  description: string;
  items: CustomRulePath[];
  allowRegistry: boolean;
  onChange: (items: CustomRulePath[]) => void;
}> = ({ title, description, items, allowRegistry, onChange }) => {
  const [regInput, setRegInput] = useState("");

  const addFile = async () => {
    const file = await openDialog({ directory: false, multiple: false });
    if (typeof file === "string") {
      onChange([
        ...items,
        { id: crypto.randomUUID(), path: file, kind: "file", pattern: "*.*", recursive: false },
      ]);
    }
  };

  const addFolder = async () => {
    const dir = await openDialog({ directory: true, multiple: false });
    if (typeof dir === "string") {
      onChange([
        ...items,
        { id: crypto.randomUUID(), path: dir, kind: "folder", pattern: "*.*", recursive: true },
      ]);
    }
  };

  const addRegistry = () => {
    if (!regInput.trim()) return;
    onChange([
      ...items,
      { id: crypto.randomUUID(), path: regInput.trim(), kind: "registry", pattern: "", recursive: true },
    ]);
    setRegInput("");
  };

  return (
    <div className="win-card p-5 space-y-4">
      <div>
        <h2 className="text-base font-semibold">{title}</h2>
        <p className="text-xs text-neutral-500">{description}</p>
      </div>

      <div className="flex flex-wrap gap-2">
        <button onClick={addFolder} className="win-btn-primary text-xs">
          <FolderPlus className="h-3.5 w-3.5" /> Add Folder
        </button>
        <button onClick={addFile} className="win-btn-secondary text-xs">
          <Plus className="h-3.5 w-3.5" /> Add File
        </button>
      </div>

      {allowRegistry && (
        <div className="flex gap-2">
          <input
            value={regInput}
            onChange={(e) => setRegInput(e.target.value)}
            placeholder="Registry key prefix to exclude (e.g. HKCU\Software\MyApp)"
            className="win-input flex-1 text-xs font-mono"
          />
          <button onClick={addRegistry} className="win-btn-secondary text-xs">
            Add Registry Key
          </button>
        </div>
      )}

      <div className="win-layer divide-y divide-black/5 dark:divide-white/5">
        {items.length === 0 ? (
          <div className="p-8 text-center text-xs text-neutral-400">
            No custom entries configured yet.
          </div>
        ) : (
          items.map((item) => (
            <div key={item.id} className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-xs">
              <div className="min-w-0">
                <span className="inline-block uppercase text-[10px] font-bold px-1.5 py-0.5 rounded bg-black/5 dark:bg-white/10 mr-2">
                  {item.kind}
                </span>
                <span className="font-mono">{item.path}</span>
              </div>
              <button
                onClick={() => onChange(items.filter((x) => x.id !== item.id))}
                className="text-red-500 hover:text-red-700"
              >
                <Trash2 className="h-3.5 w-3.5" />
              </button>
            </div>
          ))
        )}
      </div>
    </div>
  );
};

// ==================== SCHEDULING ====================
const SchedulingTab: React.FC<{
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ notify }) => {
  const [cfg, setCfg] = useState<ScheduleConfig>({
    enabled: false,
    frequency: "WEEKLY",
    time: "03:00",
    dayOfWeek: "SUN",
    statusText: "Checking Windows Task Scheduler...",
  });
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    api.getSchedule().then(setCfg);
  }, []);

  const save = async () => {
    setSaving(true);
    try {
      const r = await api.saveSchedule(cfg);
      notify(r.message, r.success ? "success" : "error");
      setCfg(await api.getSchedule());
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="win-card p-5 space-y-4">
      <div>
        <h2 className="text-base font-semibold">Scheduled Automatic Cleaning</h2>
        <p className="text-xs text-neutral-500">
          Creates a real Windows Scheduled Task (`CleanSweepAutoClean`) that runs Custom Clean
          automatically on your schedule.
        </p>
      </div>

      <div className="rounded-md bg-black/5 dark:bg-white/5 px-3.5 py-2 text-xs font-medium">
        Status: {cfg.statusText}
      </div>

      <ToggleRow
        title="Enable Scheduled Cleaning"
        desc="Automatically clean checked Custom Clean rules in the background."
        checked={cfg.enabled}
        onChange={(v) => setCfg({ ...cfg, enabled: v })}
      />

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
        <div className="space-y-1">
          <label className="text-xs font-semibold text-neutral-500">Frequency</label>
          <select
            value={cfg.frequency}
            onChange={(e) => setCfg({ ...cfg, frequency: e.target.value })}
            disabled={!cfg.enabled}
            className="win-input w-full text-sm"
          >
            <option value="DAILY">Daily</option>
            <option value="WEEKLY">Weekly</option>
            <option value="MONTHLY">Monthly</option>
          </select>
        </div>

        {cfg.frequency === "WEEKLY" && (
          <div className="space-y-1">
            <label className="text-xs font-semibold text-neutral-500">Day of Week</label>
            <select
              value={cfg.dayOfWeek}
              onChange={(e) => setCfg({ ...cfg, dayOfWeek: e.target.value })}
              disabled={!cfg.enabled}
              className="win-input w-full text-sm"
            >
              {["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"].map((d) => (
                <option key={d} value={d}>{d}</option>
              ))}
            </select>
          </div>
        )}

        <div className="space-y-1">
          <label className="text-xs font-semibold text-neutral-500">Run Time (24h)</label>
          <input
            type="time"
            value={cfg.time}
            onChange={(e) => setCfg({ ...cfg, time: e.target.value })}
            disabled={!cfg.enabled}
            className="win-input w-full text-sm"
          />
        </div>
      </div>

      <button onClick={save} disabled={saving} className="win-btn-primary text-xs">
        {saving ? "Applying to Task Scheduler..." : "Apply Schedule"}
      </button>
    </div>
  );
};

// ==================== SMART CLEANING ====================
const SmartCleaningTab: React.FC<{
  settings: AppSettings;
  onUpdate: (s: AppSettings) => void;
}> = ({ settings, onUpdate }) => {
  const setBrowserAction = (browser: string, action: string) => {
    onUpdate({
      ...settings,
      smartCleaningBrowsers: { ...settings.smartCleaningBrowsers, [browser]: action },
    });
  };

  return (
    <div className="win-card p-5 space-y-4">
      <div>
        <h2 className="text-base font-semibold">Smart Cleaning</h2>
        <p className="text-xs text-neutral-500">
          Configure junk threshold alerts and automatic browser-close cleaning policies.
        </p>
      </div>

      <ToggleRow
        title="Enable Smart Cleaning Monitoring"
        desc="Track temporary file buildup and alert when reclaimable junk exceeds your threshold."
        checked={settings.smartCleaningEnabled}
        onChange={(v) => onUpdate({ ...settings, smartCleaningEnabled: v })}
      />

      <div className="space-y-1.5">
        <label className="text-xs font-semibold text-neutral-500">
          Alert when junk files exceed (MB):
        </label>
        <input
          type="number"
          min={50}
          step={50}
          value={settings.smartCleaningThresholdMb}
          onChange={(e) =>
            onUpdate({ ...settings, smartCleaningThresholdMb: Number(e.target.value) || 500 })
          }
          className="win-input w-40 text-sm"
        />
      </div>

      <div className="space-y-2 border-t border-black/5 dark:border-white/5 pt-4">
        <div className="text-xs font-semibold text-neutral-500">Browser Cleaning on Close</div>
        {["edge", "chrome", "firefox", "brave"].map((b) => (
          <div key={b} className="flex items-center justify-between text-sm py-1">
            <span className="capitalize font-medium">{b}</span>
            <select
              value={settings.smartCleaningBrowsers[b] || "off"}
              onChange={(e) => setBrowserAction(b, e.target.value)}
              className="win-input text-xs w-52"
            >
              <option value="off">Do not monitor</option>
              <option value="notify">Notify me to clean on close</option>
              <option value="clean">Auto-clean silently on close</option>
            </select>
          </div>
        ))}
      </div>
    </div>
  );
};

// ==================== ABOUT & BACKUPS ====================
const AboutTab: React.FC<{
  systemInfo: SystemInfo | null;
  settings: AppSettings;
  notify: (m: string, t?: "info" | "success" | "error") => void;
}> = ({ systemInfo, settings, notify }) => (
  <div className="win-card p-5 space-y-4">
    <div>
      <h2 className="text-base font-semibold">CleanSweep for Windows 11</h2>
      <p className="text-xs text-neutral-500">
        Version 1.4.0 • Native Rust + Tauri v2 + React Fluent Desktop Application
      </p>
    </div>

    <div className="grid grid-cols-2 gap-3 text-xs">
      <div className="win-layer p-3">
        <div className="text-neutral-500">Operating System</div>
        <div className="font-semibold">
          {systemInfo ? `${systemInfo.osName} ${systemInfo.osVersion} (${systemInfo.osBuild})` : "—"}
        </div>
      </div>
      <div className="win-layer p-3">
        <div className="text-neutral-500">Privilege Level</div>
        <div className="font-semibold">
          {systemInfo?.isAdmin ? "Administrator (Elevated)" : "Standard User"}
        </div>
      </div>
    </div>

    <div className="flex flex-wrap gap-2 pt-2">
      <button
        onClick={async () => {
          const dir = await api.getBackupsDir();
          await api.openInExplorer(dir);
        }}
        className="win-btn-secondary text-xs"
      >
        <FolderOpen className="h-3.5 w-3.5" /> Open Backups & Config Folder
      </button>
      <button
        onClick={async () => {
          const p = await api.exportTextReport(
            "cleansweep-settings-export.json",
            JSON.stringify(settings, null, 2)
          );
          notify(`Exported settings to ${p}`, "success");
        }}
        className="win-btn-secondary text-xs"
      >
        Export Settings JSON
      </button>
    </div>
  </div>
);
