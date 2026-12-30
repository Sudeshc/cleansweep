export interface DriveInfo {
  letter: string;
  label: string;
  fileSystem: string;
  totalBytes: number;
  freeBytes: number;
  isSystem: boolean;
  driveType: string;
}

export interface SystemInfo {
  osName: string;
  osVersion: string;
  osBuild: string;
  cpuName: string;
  cpuCores: number;
  totalRamBytes: number;
  usedRamBytes: number;
  gpuName: string;
  computerName: string;
  username: string;
  isAdmin: boolean;
  drives: DriveInfo[];
}

export interface CustomRulePath {
  id: string;
  path: string;
  kind: "file" | "folder" | "registry";
  pattern: string;
  recursive: boolean;
}

export interface AppSettings {
  theme: "system" | "light" | "dark";
  dryRun: boolean;
  secureDeleteMode: "normal" | "simple_1" | "dod_3" | "nsa_7" | "gutmann_35";
  autoRegistryBackup: boolean;
  confirmDestructive: boolean;
  runAtStartup: boolean;
  minimizeToTray: boolean;
  smartCleaningEnabled: boolean;
  smartCleaningThresholdMb: number;
  smartCleaningBrowsers: Record<string, string>;
  includePaths: CustomRulePath[];
  excludePaths: CustomRulePath[];
  cookiesToKeep: string[];
  cleanRuleStates: Record<string, boolean>;
  allUsersMode: boolean;
  wipeAlternateDataStreams: boolean;
}

export interface CleanRuleDefinition {
  id: string;
  tab: "windows" | "applications";
  category: string;
  name: string;
  description: string;
  defaultChecked: boolean;
  requiresAdmin: boolean;
  warning?: string | null;
}

export interface CleanRuleScanResult {
  ruleId: string;
  category: string;
  name: string;
  fileCount: number;
  totalBytes: number;
  sampleFiles: string[];
  skippedLocked: number;
  notes?: string | null;
}

export interface CleanSummary {
  dryRun: boolean;
  totalFiles: number;
  totalBytes: number;
  skippedLocked: number;
  elapsedMs: number;
  runningBrowsers: string[];
  results: CleanRuleScanResult[];
}

export interface HealthCheckScan {
  score: number;
  privacyTrackers: number;
  privacyBytes: number;
  spaceJunkFiles: number;
  spaceJunkBytes: number;
  speedStartupApps: number;
  securityOutdatedApps: number;
  details: string[];
  outdatedAppNames: string[];
  startupAppNames: string[];
}

export interface HealthCheckFixResult {
  dryRun: boolean;
  newScore: number;
  trackersRemoved: number;
  spaceFreedBytes: number;
  appsSlept: number;
  appsUpdated: number;
  log: string[];
}

export interface CookieDomainInfo {
  domain: string;
  browser: string;
  count: number;
}

export interface RegistryIssue {
  id: string;
  category: string;
  problem: string;
  data: string;
  registryKey: string;
  valueName?: string | null;
  hive: string;
  subkey: string;
  deleteKeyInsteadOfValue: boolean;
}

export interface RegistryFixResult {
  dryRun: boolean;
  fixedCount: number;
  failedCount: number;
  backupPath?: string | null;
  errors: string[];
}

export interface RegistryBackupInfo {
  filename: string;
  path: string;
  createdAt: string;
  sizeBytes: number;
}

export interface OptimizerApp {
  id: string;
  name: string;
  publisher: string;
  impact: "High" | "Medium" | "Low" | string;
  memoryMb: number;
  status: "active" | "sleeping" | string;
  sourceType: string;
  identifier: string;
  originalValue: string;
}

export interface DriverItem {
  id: string;
  deviceName: string;
  deviceClass: string;
  manufacturer: string;
  driverVersion: string;
  driverDate: string;
  infName: string;
  isSigned: boolean;
  isInbox: boolean;
  status: "up_to_date" | "outdated" | "problem" | "update_available" | string;
  problemCode: number;
  ageDays: number;
  updateTitle?: string | null;
  updateId?: string | null;
}

export interface WuDriverUpdate {
  updateId: string;
  title: string;
  driverModel: string;
  driverClass: string;
  driverManufacturer: string;
  driverVerDate: string;
  isDownloaded: boolean;
  isMandatory: boolean;
  rebootRequired: boolean;
}

export interface InstalledApp {
  id: string;
  name: string;
  publisher: string;
  version: string;
  installDate: string;
  sizeKb: number;
  uninstallString: string;
  quietUninstallString: string;
  modifyPath: string;
  registryPath: string;
  hive: string;
  isUwp: boolean;
  packageFullName?: string | null;
}

export interface SoftwareUpdateItem {
  name: string;
  id: string;
  installedVersion: string;
  availableVersion: string;
  source: string;
}

export interface StartupEntry {
  id: string;
  tab: string;
  enabled: boolean;
  key: string;
  program: string;
  publisher: string;
  command: string;
  location: string;
  rawIdentifier: string;
}

export interface BrowserPluginItem {
  id: string;
  browser: string;
  name: string;
  version: string;
  description: string;
  enabled: boolean;
  path: string;
}

export interface DiskCategoryStat {
  category: string;
  fileCount: number;
  totalBytes: number;
  percentage: number;
  color: string;
}

export interface DiskFileEntry {
  name: string;
  path: string;
  category: string;
  sizeBytes: number;
  modified: string;
}

export interface DiskFolderStat {
  path: string;
  name: string;
  totalBytes: number;
  fileCount: number;
}

export interface DiskAnalysisResult {
  targetPath: string;
  totalBytes: number;
  totalFiles: number;
  elapsedMs: number;
  categories: DiskCategoryStat[];
  topFiles: DiskFileEntry[];
  topFolders: DiskFolderStat[];
}

export interface DuplicateSearchOptions {
  paths: string[];
  matchName: boolean;
  matchSize: boolean;
  matchDate: boolean;
  matchContent: boolean;
  ignoreZeroByte: boolean;
  ignoreReadOnly: boolean;
  ignoreHidden: boolean;
  ignoreSystem: boolean;
  minSizeMb: number;
  maxSizeMb: number;
}

export interface DuplicateFileItem {
  path: string;
  name: string;
  sizeBytes: number;
  modified: string;
  groupId: string;
}

export interface DuplicateGroup {
  groupId: string;
  sizeBytes: number;
  wastedBytes: number;
  files: DuplicateFileItem[];
}

export interface DuplicateSearchResult {
  totalScanned: number;
  totalGroups: number;
  totalWastedBytes: number;
  elapsedMs: number;
  groups: DuplicateGroup[];
}

export interface RestorePointItem {
  sequenceNumber: number;
  description: string;
  creationTime: string;
  restorePointType: string;
  isLatest: boolean;
}

export interface DriveWipeProgress {
  running: boolean;
  drive: string;
  mode: string;
  passCurrent: number;
  passTotal: number;
  bytesWritten: number;
  totalBytes: number;
  percent: number;
  message: string;
  completed: boolean;
  cancelled: boolean;
  error?: string | null;
}

export interface ScheduleConfig {
  enabled: boolean;
  frequency: "DAILY" | "WEEKLY" | "MONTHLY" | string;
  time: string;
  dayOfWeek: string;
  statusText: string;
}

export interface ActionResult {
  success: boolean;
  dryRun: boolean;
  message: string;
  details: string[];
}

export interface SoftwareUpdateProgress {
  packageId: string;
  stage: "starting" | "downloading" | "verifying" | "installing" | "done" | "error" | "cancelled" | string;
  line: string;
  percent?: number | null;
}

export function formatBytes(bytes: number, decimals = 1): string {
  if (!bytes || bytes <= 0) return "0 B";
  const k = 1024;
  const dm = decimals < 0 ? 0 : decimals;
  const sizes = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(k)), sizes.length - 1);
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(dm))} ${sizes[i]}`;
}

export function formatNumber(n: number): string {
  return new Intl.NumberFormat().format(n || 0);
}
