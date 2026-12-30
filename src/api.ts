import { invoke } from "@tauri-apps/api/core";
import type {
  ActionResult,
  AppSettings,
  BrowserPluginItem,
  CleanRuleDefinition,
  CleanSummary,
  CookieDomainInfo,
  DiskAnalysisResult,
  DriveWipeProgress,
  DriverItem,
  WuDriverUpdate,
  DuplicateSearchOptions,
  DuplicateSearchResult,
  HealthCheckFixResult,
  HealthCheckScan,
  InstalledApp,
  OptimizerApp,
  RegistryBackupInfo,
  RegistryFixResult,
  RegistryIssue,
  RestorePointItem,
  ScheduleConfig,
  SoftwareUpdateItem,
  StartupEntry,
  SystemInfo,
} from "./types";

export const api = {
  getSystemInfo: () => invoke<SystemInfo>("cmd_get_system_info"),
  restartAsAdmin: () => invoke<void>("cmd_restart_as_admin"),
  openInExplorer: (path: string) => invoke<void>("cmd_open_in_explorer", { path }),
  getBackupsDir: () => invoke<string>("cmd_get_backups_dir"),

  getSettings: () => invoke<AppSettings>("cmd_get_settings"),
  saveSettings: (newSettings: AppSettings) => invoke<void>("cmd_save_settings", { newSettings }),
  getSchedule: () => invoke<ScheduleConfig>("cmd_get_schedule"),
  saveSchedule: (config: ScheduleConfig) => invoke<ActionResult>("cmd_save_schedule", { config }),

  scanHealthCheck: () => invoke<HealthCheckScan>("cmd_scan_health_check"),
  fixHealthCheck: (cleanPrivacy: boolean, cleanSpace: boolean, updateApps = false) =>
    invoke<HealthCheckFixResult>("cmd_fix_health_check", { cleanPrivacy, cleanSpace, updateApps }),

  getCleanRules: () => invoke<CleanRuleDefinition[]>("cmd_get_clean_rules"),
  analyzeClean: (ruleIds: string[]) => invoke<CleanSummary>("cmd_analyze_clean", { ruleIds }),
  runClean: (ruleIds: string[]) => invoke<CleanSummary>("cmd_run_clean", { ruleIds }),
  closeBrowsers: (browsers: string[]) => invoke<number>("cmd_close_browsers", { browsers }),
  scanCookies: () => invoke<CookieDomainInfo[]>("cmd_scan_cookies"),
  intelligentCookieScan: () => invoke<string[]>("cmd_intelligent_cookie_scan"),

  scanOptimizer: () => invoke<OptimizerApp[]>("cmd_scan_optimizer"),
  sleepApp: (app: OptimizerApp) => invoke<ActionResult>("cmd_sleep_app", { app }),
  wakeApp: (app: OptimizerApp) => invoke<ActionResult>("cmd_wake_app", { app }),

  scanDrivers: () => invoke<DriverItem[]>("cmd_scan_drivers"),
  checkWuDrivers: () => invoke<WuDriverUpdate[]>("cmd_check_wu_drivers"),
  installWuDrivers: (updateIds: string[]) =>
    invoke<ActionResult>("cmd_install_wu_drivers", { updateIds }),
  rescanHardware: () => invoke<ActionResult>("cmd_rescan_hardware"),
  backupDriver: (infName: string) => invoke<ActionResult>("cmd_backup_driver", { infName }),
  openWuDrivers: () => invoke<void>("cmd_open_wu_drivers"),
  openDeviceManager: () => invoke<void>("cmd_open_device_manager"),
  searchDriverWeb: (deviceName: string, manufacturer: string) =>
    invoke<void>("cmd_search_driver_web", { deviceName, manufacturer }),

  scanRegistry: (categories: string[]) => invoke<RegistryIssue[]>("cmd_scan_registry", { categories }),
  fixRegistry: (issues: RegistryIssue[]) => invoke<RegistryFixResult>("cmd_fix_registry", { issues }),
  listRegistryBackups: () => invoke<RegistryBackupInfo[]>("cmd_list_registry_backups"),
  restoreRegistryBackup: (path: string) => invoke<string>("cmd_restore_registry_backup", { path }),

  listInstalledApps: () => invoke<InstalledApp[]>("cmd_list_installed_apps"),
  uninstallApp: (app: InstalledApp) => invoke<ActionResult>("cmd_uninstall_app", { app }),
  repairApp: (app: InstalledApp) => invoke<ActionResult>("cmd_repair_app", { app }),
  renameApp: (app: InstalledApp, newName: string) =>
    invoke<ActionResult>("cmd_rename_app", { app, newName }),
  deleteAppEntry: (app: InstalledApp) => invoke<ActionResult>("cmd_delete_app_entry", { app }),

  listSoftwareUpdates: () => invoke<SoftwareUpdateItem[]>("cmd_list_software_updates"),
  updateSoftware: (packageId: string, silent = true) =>
    invoke<ActionResult>("cmd_update_software", { packageId, silent }),
  cancelSoftwareUpdate: (packageId: string) =>
    invoke<void>("cmd_cancel_software_update", { packageId }),

  listStartup: (tab: string) => invoke<StartupEntry[]>("cmd_list_startup", { tab }),
  toggleStartup: (entry: StartupEntry, enable: boolean) =>
    invoke<ActionResult>("cmd_toggle_startup", { entry, enable }),
  deleteStartup: (entry: StartupEntry) => invoke<ActionResult>("cmd_delete_startup", { entry }),

  listBrowserPlugins: () => invoke<BrowserPluginItem[]>("cmd_list_browser_plugins"),
  removeBrowserPlugin: (plugin: BrowserPluginItem) =>
    invoke<ActionResult>("cmd_remove_browser_plugin", { plugin }),

  exportTextReport: (filename: string, content: string) =>
    invoke<string>("cmd_export_text_report", { filename, content }),

  analyzeDisk: (targetPath: string, categories: string[]) =>
    invoke<DiskAnalysisResult>("cmd_analyze_disk", { targetPath, categories }),

  findDuplicates: (options: DuplicateSearchOptions) =>
    invoke<DuplicateSearchResult>("cmd_find_duplicates", { options }),
  deleteFiles: (paths: string[], useRecycleBin: boolean) =>
    invoke<ActionResult>("cmd_delete_files", { paths, useRecycleBin }),

  listRestorePoints: () => invoke<RestorePointItem[]>("cmd_list_restore_points"),
  createRestorePoint: (description: string) =>
    invoke<ActionResult>("cmd_create_restore_point", { description }),
  removeRestorePoint: (sequenceNumber: number) =>
    invoke<ActionResult>("cmd_remove_restore_point", { sequenceNumber }),

  startDriveWipe: (drive: string, mode: string, passes: number) =>
    invoke<void>("cmd_start_drive_wipe", { drive, mode, passes }),
  getDriveWipeProgress: () => invoke<DriveWipeProgress>("cmd_get_drive_wipe_progress"),
  cancelDriveWipe: () => invoke<void>("cmd_cancel_drive_wipe"),
};
