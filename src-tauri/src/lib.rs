mod cleaner;
mod disk_tools;
mod drivers;
mod health_check;
mod models;
mod optimizer;
mod registry_cleaner;
mod secure_delete;
mod settings;
mod system_info;
mod tools;

use disk_tools::DriveWipeState;
use models::*;
use std::sync::atomic::Ordering;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, State,
};
use tools::SoftwareUpdateManager;

#[tauri::command]
async fn cmd_get_system_info() -> Result<SystemInfo, String> {
    tokio::task::spawn_blocking(system_info::get_system_info)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_restart_as_admin(app: tauri::AppHandle) -> Result<(), String> {
    system_info::restart_as_admin()?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn cmd_open_in_explorer(path: String) -> Result<(), String> {
    system_info::open_in_explorer(&path)
}

#[tauri::command]
fn cmd_get_backups_dir() -> String {
    settings::backups_dir().to_string_lossy().to_string()
}

#[tauri::command]
fn cmd_get_settings() -> AppSettings {
    settings::load_settings()
}

#[tauri::command]
fn cmd_save_settings(new_settings: AppSettings) -> Result<(), String> {
    settings::save_settings(&new_settings)
}

#[tauri::command]
async fn cmd_get_schedule() -> Result<ScheduleConfig, String> {
    tokio::task::spawn_blocking(settings::get_schedule_config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_save_schedule(config: ScheduleConfig) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || settings::save_schedule_config(config, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

// Health Check
#[tauri::command]
async fn cmd_scan_health_check() -> Result<HealthCheckScan, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || health_check::scan_health_check(&s))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_fix_health_check(
    clean_privacy: bool,
    clean_space: bool,
    update_apps: Option<bool>,
) -> Result<HealthCheckFixResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || {
        health_check::fix_health_check(clean_privacy, clean_space, update_apps.unwrap_or(false), &s)
    })
    .await
    .map_err(|e| e.to_string())
}

// Custom Clean & Cookies
#[tauri::command]
fn cmd_get_clean_rules() -> Vec<CleanRuleDefinition> {
    cleaner::get_clean_rules()
}

#[tauri::command]
async fn cmd_analyze_clean(rule_ids: Vec<String>) -> Result<CleanSummary, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || cleaner::run_custom_clean(&rule_ids, false, &s))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_run_clean(rule_ids: Vec<String>) -> Result<CleanSummary, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || cleaner::run_custom_clean(&rule_ids, true, &s))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_close_browsers(browsers: Vec<String>) -> Result<usize, String> {
    let s = settings::load_settings();
    system_info::close_browsers(&browsers, s.dry_run)
}

#[tauri::command]
async fn cmd_scan_cookies() -> Result<Vec<CookieDomainInfo>, String> {
    tokio::task::spawn_blocking(cleaner::scan_browser_cookies)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_intelligent_cookie_scan() -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(cleaner::intelligent_cookie_domains)
        .await
        .map_err(|e| e.to_string())
}

// Performance Optimizer
#[tauri::command]
async fn cmd_scan_optimizer() -> Result<Vec<OptimizerApp>, String> {
    tokio::task::spawn_blocking(optimizer::scan_optimizer_apps)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_sleep_app(app: OptimizerApp) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || optimizer::sleep_optimizer_app(app, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_wake_app(app: OptimizerApp) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || optimizer::wake_optimizer_app(app, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

// Driver Updater
#[tauri::command]
async fn cmd_scan_drivers() -> Result<Vec<DriverItem>, String> {
    tokio::task::spawn_blocking(drivers::scan_drivers)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_check_wu_drivers() -> Result<Vec<WuDriverUpdate>, String> {
    tokio::task::spawn_blocking(drivers::check_windows_update_drivers)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_install_wu_drivers(update_ids: Vec<String>) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || drivers::install_wu_drivers(update_ids, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_rescan_hardware() -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || drivers::rescan_hardware_devices(s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_open_device_manager() -> Result<(), String> {
    drivers::open_device_manager()
}

#[tauri::command]
fn cmd_search_driver_web(device_name: String, manufacturer: String) -> Result<(), String> {
    drivers::open_driver_search(&device_name, &manufacturer)
}

#[tauri::command]
async fn cmd_backup_driver(inf_name: String) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || drivers::backup_driver(&inf_name, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_open_wu_drivers() -> Result<(), String> {
    drivers::open_windows_update_drivers()
}

// Registry Cleaner
#[tauri::command]
async fn cmd_scan_registry(categories: Vec<String>) -> Result<Vec<RegistryIssue>, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || registry_cleaner::scan_registry(&categories, &s))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_fix_registry(issues: Vec<RegistryIssue>) -> Result<RegistryFixResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || registry_cleaner::fix_registry_issues(&issues, &s))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_list_registry_backups() -> Vec<RegistryBackupInfo> {
    registry_cleaner::list_registry_backups()
}

#[tauri::command]
async fn cmd_restore_registry_backup(path: String) -> Result<String, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || {
        registry_cleaner::restore_registry_backup(&path, s.dry_run)
    })
    .await
    .map_err(|e| e.to_string())?
}

// Tools: Uninstall, Software Updater, Startup, Browser Plugins
#[tauri::command]
async fn cmd_list_installed_apps() -> Result<Vec<InstalledApp>, String> {
    tokio::task::spawn_blocking(tools::list_installed_apps)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_uninstall_app(app: InstalledApp) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || tools::uninstall_app(app, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_repair_app(app: InstalledApp) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || tools::repair_app(app, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_rename_app(app: InstalledApp, new_name: String) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || tools::rename_app_entry(app, &new_name, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_delete_app_entry(app: InstalledApp) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || tools::delete_app_entry(app, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_list_software_updates() -> Result<Vec<SoftwareUpdateItem>, String> {
    tokio::task::spawn_blocking(tools::list_software_updates)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_update_software(
    app: tauri::AppHandle,
    manager: State<'_, SoftwareUpdateManager>,
    package_id: String,
    silent: Option<bool>,
) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    let mgr = manager.inner().clone();
    tokio::task::spawn_blocking(move || {
        tools::update_software_package_with_progress(
            &package_id,
            silent.unwrap_or(true),
            s.dry_run,
            600,
            &mgr,
            move |prog| {
                let _ = app.emit("software-update-progress", prog);
            },
        )
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_cancel_software_update(manager: State<'_, SoftwareUpdateManager>, package_id: String) {
    manager.cancel(&package_id);
}

#[tauri::command]
async fn cmd_list_startup(tab: String) -> Result<Vec<StartupEntry>, String> {
    tokio::task::spawn_blocking(move || tools::list_startup_entries(&tab))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_toggle_startup(entry: StartupEntry, enable: bool) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || tools::toggle_startup_entry(entry, enable, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_delete_startup(entry: StartupEntry) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || tools::delete_startup_entry(entry, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_list_browser_plugins() -> Result<Vec<BrowserPluginItem>, String> {
    tokio::task::spawn_blocking(tools::list_browser_plugins)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_remove_browser_plugin(plugin: BrowserPluginItem) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || tools::remove_browser_plugin(plugin, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_export_text_report(filename: String, content: String) -> Result<String, String> {
    tools::export_text_report(&filename, &content)
}

// Disk Analyzer, Duplicate Finder, System Restore, Drive Wiper
#[tauri::command]
async fn cmd_analyze_disk(
    target_path: String,
    categories: Vec<String>,
) -> Result<DiskAnalysisResult, String> {
    tokio::task::spawn_blocking(move || disk_tools::analyze_disk(&target_path, &categories))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_find_duplicates(
    options: DuplicateSearchOptions,
) -> Result<DuplicateSearchResult, String> {
    tokio::task::spawn_blocking(move || disk_tools::find_duplicates(options))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_delete_files(
    paths: Vec<String>,
    use_recycle_bin: bool,
) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || {
        disk_tools::delete_selected_files(&paths, use_recycle_bin, &s.secure_delete_mode, s.dry_run)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_list_restore_points() -> Result<Vec<RestorePointItem>, String> {
    tokio::task::spawn_blocking(disk_tools::list_restore_points)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_create_restore_point(description: String) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || disk_tools::create_restore_point(&description, s.dry_run))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_remove_restore_point(sequence_number: u32) -> Result<ActionResult, String> {
    let s = settings::load_settings();
    tokio::task::spawn_blocking(move || {
        disk_tools::remove_restore_point(sequence_number, s.dry_run)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_start_drive_wipe(
    state: State<'_, DriveWipeState>,
    drive: String,
    mode: String,
    passes: u32,
) -> Result<(), String> {
    let s = settings::load_settings();
    disk_tools::start_drive_wipe(&state, drive, mode, passes, s.dry_run)
}

#[tauri::command]
fn cmd_get_drive_wipe_progress(state: State<'_, DriveWipeState>) -> DriveWipeProgress {
    state.progress.lock().unwrap().clone()
}

#[tauri::command]
fn cmd_cancel_drive_wipe(state: State<'_, DriveWipeState>) {
    state.cancel_flag.store(true, Ordering::SeqCst);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(DriveWipeState::default())
        .manage(SoftwareUpdateManager::default())
        .setup(|app| {
            // Setup System Tray with Quick Clean & Show Window
            let show_i = MenuItem::with_id(app, "show", "Open CleanSweep", true, None::<&str>)?;
            let quick_i = MenuItem::with_id(app, "quick_clean", "Run Quick Clean (Temp & Cache)", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Exit CleanSweep", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quick_i, &quit_i])?;

            if let Some(icon) = app.default_window_icon().cloned() {
                let _ = TrayIconBuilder::new()
                    .icon(icon)
                    .tooltip("CleanSweep — Windows 11 Cleaner & Optimizer")
                    .menu(&menu)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => {
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        "quick_clean" => {
                            std::thread::spawn(|| {
                                let s = settings::load_settings();
                                let rules = vec![
                                    "win_sys_temp".into(),
                                    "win_sys_recycle".into(),
                                    "app_edge_cache".into(),
                                    "app_chrome_cache".into(),
                                ];
                                let _ = cleaner::run_custom_clean(&rules, true, &s);
                            });
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let app = tray.app_handle();
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                    })
                    .build(app);
            }

            // Support headless `--auto-clean` CLI trigger for Windows Scheduled Tasks
            if std::env::args().any(|a| a == "--auto-clean") {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    let s = settings::load_settings();
                    let rules: Vec<String> = cleaner::get_clean_rules()
                        .into_iter()
                        .filter(|r| {
                            s.clean_rule_states
                                .get(&r.id)
                                .copied()
                                .unwrap_or(r.default_checked)
                        })
                        .map(|r| r.id)
                        .collect();
                    let _ = cleaner::run_custom_clean(&rules, true, &s);
                    handle.exit(0);
                });
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let s = settings::load_settings();
                if s.minimize_to_tray {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            cmd_get_system_info,
            cmd_restart_as_admin,
            cmd_open_in_explorer,
            cmd_get_backups_dir,
            cmd_get_settings,
            cmd_save_settings,
            cmd_get_schedule,
            cmd_save_schedule,
            cmd_scan_health_check,
            cmd_fix_health_check,
            cmd_get_clean_rules,
            cmd_analyze_clean,
            cmd_run_clean,
            cmd_close_browsers,
            cmd_scan_cookies,
            cmd_intelligent_cookie_scan,
            cmd_scan_optimizer,
            cmd_sleep_app,
            cmd_wake_app,
            cmd_scan_drivers,
            cmd_check_wu_drivers,
            cmd_install_wu_drivers,
            cmd_rescan_hardware,
            cmd_backup_driver,
            cmd_open_wu_drivers,
            cmd_open_device_manager,
            cmd_search_driver_web,
            cmd_scan_registry,
            cmd_fix_registry,
            cmd_list_registry_backups,
            cmd_restore_registry_backup,
            cmd_list_installed_apps,
            cmd_uninstall_app,
            cmd_repair_app,
            cmd_rename_app,
            cmd_delete_app_entry,
            cmd_list_software_updates,
            cmd_update_software,
            cmd_cancel_software_update,
            cmd_list_startup,
            cmd_toggle_startup,
            cmd_delete_startup,
            cmd_list_browser_plugins,
            cmd_remove_browser_plugin,
            cmd_export_text_report,
            cmd_analyze_disk,
            cmd_find_duplicates,
            cmd_delete_files,
            cmd_list_restore_points,
            cmd_create_restore_point,
            cmd_remove_restore_point,
            cmd_start_drive_wipe,
            cmd_get_drive_wipe_progress,
            cmd_cancel_drive_wipe,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CleanSweep");
}
