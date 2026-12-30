use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub os_name: String,
    pub os_version: String,
    pub os_build: String,
    pub cpu_name: String,
    pub cpu_cores: usize,
    pub total_ram_bytes: u64,
    pub used_ram_bytes: u64,
    pub gpu_name: String,
    pub computer_name: String,
    pub username: String,
    pub is_admin: bool,
    pub drives: Vec<DriveInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub letter: String,
    pub label: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub is_system: bool,
    pub drive_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String, // "system" | "light" | "dark"
    pub dry_run: bool, // OFF by default per user choice
    pub secure_delete_mode: String, // "normal" | "simple_1" | "dod_3" | "nsa_7" | "gutmann_35"
    pub auto_registry_backup: bool,
    pub confirm_destructive: bool,
    pub run_at_startup: bool,
    pub minimize_to_tray: bool,
    pub smart_cleaning_enabled: bool,
    pub smart_cleaning_threshold_mb: u64,
    pub smart_cleaning_browsers: HashMap<String, String>, // browser -> "off" | "notify" | "clean"
    pub include_paths: Vec<CustomRulePath>,
    pub exclude_paths: Vec<CustomRulePath>,
    pub cookies_to_keep: Vec<String>,
    pub clean_rule_states: HashMap<String, bool>,
    pub all_users_mode: bool,
    pub wipe_alternate_data_streams: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomRulePath {
    pub id: String,
    pub path: String,
    pub kind: String, // "file" | "folder" | "registry"
    pub pattern: String, // "*.*" default
    pub recursive: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut browsers = HashMap::new();
        browsers.insert("edge".into(), "notify".into());
        browsers.insert("chrome".into(), "notify".into());
        browsers.insert("firefox".into(), "notify".into());
        browsers.insert("brave".into(), "off".into());

        let default_keep_cookies = vec![
            "google.com".into(),
            "microsoft.com".into(),
            "live.com".into(),
            "github.com".into(),
            "login.microsoftonline.com".into(),
            "accounts.google.com".into(),
        ];

        Self {
            theme: "system".into(),
            dry_run: false,
            secure_delete_mode: "normal".into(),
            auto_registry_backup: true,
            confirm_destructive: true,
            run_at_startup: false,
            minimize_to_tray: false,
            smart_cleaning_enabled: false,
            smart_cleaning_threshold_mb: 500,
            smart_cleaning_browsers: browsers,
            include_paths: Vec::new(),
            exclude_paths: Vec::new(),
            cookies_to_keep: default_keep_cookies,
            clean_rule_states: HashMap::new(),
            all_users_mode: false,
            wipe_alternate_data_streams: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanRuleDefinition {
    pub id: String,
    pub tab: String, // "windows" | "applications"
    pub category: String,
    pub name: String,
    pub description: String,
    pub default_checked: bool,
    pub requires_admin: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanRuleScanResult {
    pub rule_id: String,
    pub category: String,
    pub name: String,
    pub file_count: u64,
    pub total_bytes: u64,
    pub sample_files: Vec<String>,
    pub skipped_locked: u64,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanSummary {
    pub dry_run: bool,
    pub total_files: u64,
    pub total_bytes: u64,
    pub skipped_locked: u64,
    pub elapsed_ms: u64,
    pub running_browsers: Vec<String>,
    pub results: Vec<CleanRuleScanResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckScan {
    pub score: u32, // 0..100
    pub privacy_trackers: u64,
    pub privacy_bytes: u64,
    pub space_junk_files: u64,
    pub space_junk_bytes: u64,
    pub speed_startup_apps: u64,
    pub security_outdated_apps: u64,
    pub details: Vec<String>,
    pub outdated_app_names: Vec<String>,
    pub startup_app_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckFixResult {
    pub dry_run: bool,
    pub new_score: u32,
    pub trackers_removed: u64,
    pub space_freed_bytes: u64,
    pub apps_slept: u64,
    pub apps_updated: u64,
    pub log: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CookieDomainInfo {
    pub domain: String,
    pub browser: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryIssue {
    pub id: String,
    pub category: String,
    pub problem: String,
    pub data: String,
    pub registry_key: String,
    pub value_name: Option<String>,
    pub hive: String, // "HKCU" | "HKLM" | "HKCR"
    pub subkey: String,
    pub delete_key_instead_of_value: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryFixResult {
    pub dry_run: bool,
    pub fixed_count: u64,
    pub failed_count: u64,
    pub backup_path: Option<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryBackupInfo {
    pub filename: String,
    pub path: String,
    pub created_at: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizerApp {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub impact: String, // "High" | "Medium" | "Low"
    pub memory_mb: f64,
    pub status: String, // "active" | "sleeping"
    pub source_type: String, // "startup_reg" | "service" | "scheduled_task" | "process"
    pub identifier: String,
    pub original_value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverItem {
    pub id: String,
    pub device_name: String,
    pub device_class: String,
    pub manufacturer: String,
    pub driver_version: String,
    pub driver_date: String,
    pub inf_name: String,
    pub is_signed: bool,
    pub is_inbox: bool,
    pub status: String, // "update_available" | "problem" | "outdated" | "up_to_date"
    pub problem_code: u32,
    pub age_days: i64,
    pub update_title: Option<String>,
    pub update_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WuDriverUpdate {
    pub update_id: String,
    pub title: String,
    pub driver_model: String,
    pub driver_class: String,
    pub driver_manufacturer: String,
    pub driver_ver_date: String,
    pub is_downloaded: bool,
    pub is_mandatory: bool,
    pub reboot_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub install_date: String,
    pub size_kb: u64,
    pub uninstall_string: String,
    pub quiet_uninstall_string: String,
    pub modify_path: String,
    pub registry_path: String,
    pub hive: String,
    pub is_uwp: bool,
    pub package_full_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoftwareUpdateItem {
    pub name: String,
    pub id: String,
    pub installed_version: String,
    pub available_version: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub id: String,
    pub tab: String, // "windows" | "scheduled_tasks" | "context_menu" | "services"
    pub enabled: bool,
    pub key: String,
    pub program: String,
    pub publisher: String,
    pub command: String,
    pub location: String,
    pub raw_identifier: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPluginItem {
    pub id: String,
    pub browser: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskCategoryStat {
    pub category: String,
    pub file_count: u64,
    pub total_bytes: u64,
    pub percentage: f64,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskFileEntry {
    pub name: String,
    pub path: String,
    pub category: String,
    pub size_bytes: u64,
    pub modified: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskFolderStat {
    pub path: String,
    pub name: String,
    pub total_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskAnalysisResult {
    pub target_path: String,
    pub total_bytes: u64,
    pub total_files: u64,
    pub elapsed_ms: u64,
    pub categories: Vec<DiskCategoryStat>,
    pub top_files: Vec<DiskFileEntry>,
    pub top_folders: Vec<DiskFolderStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateSearchOptions {
    pub paths: Vec<String>,
    pub match_name: bool,
    pub match_size: bool,
    pub match_date: bool,
    pub match_content: bool,
    pub ignore_zero_byte: bool,
    pub ignore_read_only: bool,
    pub ignore_hidden: bool,
    pub ignore_system: bool,
    pub min_size_mb: u64,
    pub max_size_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFileItem {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub modified: String,
    pub group_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub group_id: String,
    pub size_bytes: u64,
    pub wasted_bytes: u64,
    pub files: Vec<DuplicateFileItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateSearchResult {
    pub total_scanned: u64,
    pub total_groups: u64,
    pub total_wasted_bytes: u64,
    pub elapsed_ms: u64,
    pub groups: Vec<DuplicateGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePointItem {
    pub sequence_number: u32,
    pub description: String,
    pub creation_time: String,
    pub restore_point_type: String,
    pub is_latest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveWipeProgress {
    pub running: bool,
    pub drive: String,
    pub mode: String,
    pub pass_current: u32,
    pub pass_total: u32,
    pub bytes_written: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub message: String,
    pub completed: bool,
    pub cancelled: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleConfig {
    pub enabled: bool,
    pub frequency: String, // "DAILY" | "WEEKLY" | "MONTHLY"
    pub time: String,      // "HH:MM"
    pub day_of_week: String,
    pub status_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub success: bool,
    pub dry_run: bool,
    pub message: String,
    pub details: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoftwareUpdateProgress {
    pub package_id: String,
    pub stage: String, // "starting" | "downloading" | "verifying" | "installing" | "done" | "error" | "cancelled"
    pub line: String,
    pub percent: Option<u32>,
}
