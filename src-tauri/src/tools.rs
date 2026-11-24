use crate::models::{
    ActionResult, BrowserPluginItem, InstalledApp, SoftwareUpdateItem, StartupEntry,
};
use crate::system_info::run_powershell;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

// ==================== UNINSTALL ====================

pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let sources = [
        ("HKLM", RegKey::predef(HKEY_LOCAL_MACHINE), "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        ("HKLM", RegKey::predef(HKEY_LOCAL_MACHINE), "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        ("HKCU", RegKey::predef(HKEY_CURRENT_USER), "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ];

    for (hive_name, hive, base) in sources {
        if let Ok(uk) = hive.open_subkey(base) {
            for sub_name in uk.enum_keys().flatten() {
                if let Ok(ak) = uk.open_subkey(&sub_name) {
                    let display_name: String = ak.get_value("DisplayName").unwrap_or_default();
                    let sys_comp: u32 = ak.get_value("SystemComponent").unwrap_or(0);
                    let parent: String = ak.get_value("ParentKeyName").unwrap_or_default();
                    if display_name.trim().is_empty() || sys_comp == 1 || !parent.is_empty() {
                        continue;
                    }
                    let version: String = ak.get_value("DisplayVersion").unwrap_or_default();
                    let dedup_key = format!("{}|{}", display_name.to_lowercase(), version);
                    if seen.contains(&dedup_key) {
                        continue;
                    }
                    seen.insert(dedup_key);

                    let publisher: String = ak.get_value("Publisher").unwrap_or_default();
                    let install_date: String = ak.get_value("InstallDate").unwrap_or_default();
                    let size_kb: u32 = ak.get_value("EstimatedSize").unwrap_or(0);
                    let uninstall_string: String = ak.get_value("UninstallString").unwrap_or_default();
                    let quiet_uninstall_string: String = ak.get_value("QuietUninstallString").unwrap_or_default();
                    let modify_path: String = ak.get_value("ModifyPath").unwrap_or_default();

                    let reg_path = format!("{}\\{}", base, sub_name);
                    apps.push(InstalledApp {
                        id: format!("{}\\{}", hive_name, reg_path),
                        name: display_name,
                        publisher,
                        version,
                        install_date: format_install_date(&install_date),
                        size_kb: size_kb as u64,
                        uninstall_string,
                        quiet_uninstall_string,
                        modify_path,
                        registry_path: reg_path,
                        hive: hive_name.into(),
                        is_uwp: false,
                        package_full_name: None,
                    });
                }
            }
        }
    }

    // Also include UWP/MSIX Store Apps (non-framework)
    if let Ok(raw) = run_powershell(
        "Get-AppxPackage | Where-Object { -not $_.IsFramework -and -not $_.NonRemovable -and $_.SignatureKind -eq 'Store' } | Select-Object Name, Publisher, Version, PackageFullName | ConvertTo-Json -Compress",
    ) {
        if let Ok(parsed) = serde_json::from_str::<Value>(raw.trim()) {
            let arr = match parsed {
                Value::Array(a) => a,
                o @ Value::Object(_) => vec![o],
                _ => vec![],
            };
            for v in arr {
                let name = v["Name"].as_str().unwrap_or("").to_string();
                let full = v["PackageFullName"].as_str().unwrap_or("").to_string();
                if name.is_empty() || full.is_empty() {
                    continue;
                }
                let clean_pub = v["Publisher"]
                    .as_str()
                    .unwrap_or("")
                    .split(',')
                    .next()
                    .unwrap_or("")
                    .trim_start_matches("CN=")
                    .to_string();
                apps.push(InstalledApp {
                    id: format!("UWP::{}", full),
                    name: name.clone(),
                    publisher: clean_pub,
                    version: v["Version"].as_str().unwrap_or("").to_string(),
                    install_date: "Store App".into(),
                    size_kb: 0,
                    uninstall_string: String::new(),
                    quiet_uninstall_string: String::new(),
                    modify_path: String::new(),
                    registry_path: String::new(),
                    hive: "UWP".into(),
                    is_uwp: true,
                    package_full_name: Some(full),
                });
            }
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

fn format_install_date(raw: &str) -> String {
    if raw.len() == 8 && raw.chars().all(|c| c.is_ascii_digit()) {
        format!("{}-{}-{}", &raw[0..4], &raw[4..6], &raw[6..8])
    } else {
        raw.to_string()
    }
}

pub fn uninstall_app(app: InstalledApp, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would uninstall '{}'.", app.name),
            details: vec![],
        };
    }
    if app.is_uwp {
        if let Some(full) = app.package_full_name {
            let safe = full.replace('\'', "''");
            match run_powershell(&format!("Remove-AppxPackage -Package '{}'", safe)) {
                Ok(_) => ActionResult {
                    success: true,
                    dry_run: false,
                    message: format!("Uninstalled Store app '{}'.", app.name),
                    details: vec![],
                },
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: format!("Failed to remove Store app: {}", e),
                    details: vec![],
                },
            }
        } else {
            ActionResult {
                success: false,
                dry_run: false,
                message: "Missing UWP PackageFullName.".into(),
                details: vec![],
            }
        }
    } else {
        let cmd_str = if !app.uninstall_string.trim().is_empty() {
            app.uninstall_string
        } else {
            app.quiet_uninstall_string
        };
        if cmd_str.trim().is_empty() {
            return ActionResult {
                success: false,
                dry_run: false,
                message: "No uninstall command registered for this program.".into(),
                details: vec![],
            };
        }
        match Command::new("cmd").args(["/C", &cmd_str]).spawn() {
            Ok(_) => ActionResult {
                success: true,
                dry_run: false,
                message: format!("Launched uninstaller for '{}'.", app.name),
                details: vec![cmd_str],
            },
            Err(e) => ActionResult {
                success: false,
                dry_run: false,
                message: format!("Failed to start uninstaller: {}", e),
                details: vec![],
            },
        }
    }
}

pub fn repair_app(app: InstalledApp, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would launch repair/modify for '{}'.", app.name),
            details: vec![],
        };
    }
    if app.modify_path.trim().is_empty() {
        return ActionResult {
            success: false,
            dry_run: false,
            message: format!("'{}' does not provide a Repair/Modify command.", app.name),
            details: vec![],
        };
    }
    match Command::new("cmd").args(["/C", &app.modify_path]).spawn() {
        Ok(_) => ActionResult {
            success: true,
            dry_run: false,
            message: format!("Launched Repair/Modify wizard for '{}'.", app.name),
            details: vec![app.modify_path],
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Failed to launch repair: {}", e),
            details: vec![],
        },
    }
}

pub fn rename_app_entry(app: InstalledApp, new_name: &str, dry_run: bool) -> ActionResult {
    if app.is_uwp {
        return ActionResult {
            success: false,
            dry_run,
            message: "Store apps cannot be renamed in the registry.".into(),
            details: vec![],
        };
    }
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would rename '{}' to '{}'.", app.name, new_name),
            details: vec![],
        };
    }
    let hive = if app.hive == "HKCU" {
        RegKey::predef(HKEY_CURRENT_USER)
    } else {
        RegKey::predef(HKEY_LOCAL_MACHINE)
    };
    match hive.open_subkey_with_flags(&app.registry_path, KEY_WRITE) {
        Ok(k) => match k.set_value("DisplayName", &new_name.to_string()) {
            Ok(_) => ActionResult {
                success: true,
                dry_run: false,
                message: format!("Renamed entry to '{}'.", new_name),
                details: vec![],
            },
            Err(e) => ActionResult {
                success: false,
                dry_run: false,
                message: format!("Rename failed: {}", e),
                details: vec![],
            },
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Cannot open registry key (Run as Administrator): {}", e),
            details: vec![],
        },
    }
}

pub fn delete_app_entry(app: InstalledApp, dry_run: bool) -> ActionResult {
    if app.is_uwp {
        return ActionResult {
            success: false,
            dry_run,
            message: "Use Uninstall for Microsoft Store apps.".into(),
            details: vec![],
        };
    }
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would delete uninstall registry entry for '{}'.", app.name),
            details: vec![],
        };
    }
    let hive = if app.hive == "HKCU" {
        RegKey::predef(HKEY_CURRENT_USER)
    } else {
        RegKey::predef(HKEY_LOCAL_MACHINE)
    };
    match hive.delete_subkey_all(&app.registry_path) {
        Ok(_) => ActionResult {
            success: true,
            dry_run: false,
            message: format!("Deleted uninstall list entry for '{}'.", app.name),
            details: vec![],
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Failed to delete entry (Run as Administrator): {}", e),
            details: vec![],
        },
    }
}

// ==================== SOFTWARE UPDATER (WINGET) ====================

pub fn list_software_updates() -> Result<Vec<SoftwareUpdateItem>, String> {
    let mut cmd = Command::new("winget");
    cmd.args([
        "upgrade",
        "--accept-source-agreements",
        "--disable-interactivity",
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().map_err(|e| format!("winget not available: {}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();

    let mut items = Vec::new();
    let lines: Vec<&str> = stdout.lines().collect();
    let sep_idx = lines.iter().position(|l| l.starts_with("---"));
    let Some(idx) = sep_idx else {
        return Ok(items);
    };

    // Parse column boundaries from header line right above "---"
    if idx == 0 {
        return Ok(items);
    }
    let header = lines[idx - 1];
    let id_col = header.find("Id").unwrap_or(30);
    let ver_col = header.find("Version").unwrap_or(55);
    let avail_col = header.find("Available").unwrap_or(72);
    let src_col = header.find("Source").unwrap_or(90);

    for line in &lines[idx + 1..] {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.contains("upgrades available")
            || trimmed.starts_with("The following packages")
            || trimmed.starts_with("No installed package")
        {
            break;
        }
        let chars: Vec<char> = line.chars().collect();
        if chars.len() < id_col + 2 {
            continue;
        }
        let slice = |start: usize, end: usize| -> String {
            let s = start.min(chars.len());
            let e = end.min(chars.len());
            chars[s..e].iter().collect::<String>().trim().to_string()
        };

        let name = slice(0, id_col);
        let id = slice(id_col, ver_col);
        let installed = slice(ver_col, avail_col);
        let available = slice(avail_col, src_col);
        let source = if src_col < chars.len() {
            slice(src_col, chars.len())
        } else {
            "winget".into()
        };

        if !id.is_empty() && !available.is_empty() && !name.is_empty() {
            items.push(SoftwareUpdateItem {
                name,
                id,
                installed_version: installed,
                available_version: available,
                source,
            });
        }
    }

    Ok(items)
}

pub fn update_software_package(package_id: &str, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would upgrade '{}' via winget.", package_id),
            details: vec![],
        };
    }

    let mut cmd = Command::new("winget");
    let args = if package_id == "--all" {
        vec![
            "upgrade",
            "--all",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ]
    } else {
        vec![
            "upgrade",
            "--id",
            package_id,
            "--exact",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ]
    };
    cmd.args(&args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(out) if out.status.success() => ActionResult {
            success: true,
            dry_run: false,
            message: format!("Successfully updated {}.", package_id),
            details: vec![String::from_utf8_lossy(&out.stdout).trim().to_string()],
        },
        Ok(out) => ActionResult {
            success: false,
            dry_run: false,
            message: format!(
                "winget returned status {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stdout).lines().last().unwrap_or("")
            ),
            details: vec![],
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Failed to run winget: {}", e),
            details: vec![],
        },
    }
}

// ==================== STARTUP MANAGER ====================

pub fn list_startup_entries(tab: &str) -> Vec<StartupEntry> {
    match tab {
        "scheduled_tasks" => list_scheduled_tasks(),
        "context_menu" => list_context_menu_entries(),
        "services" => list_services_entries(),
        _ => list_windows_startup_entries(),
    }
}

fn list_windows_startup_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    let reg_sources = [
        ("HKCU:Run", HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", true),
        ("HKCU:RunOnce", HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce", true),
        ("HKLM:Run", HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", true),
        ("HKLM:Run (x86)", HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run", true),
        ("HKCU:Run (Disabled)", HKEY_CURRENT_USER, "Software\\CleanSweep\\DisabledStartup\\HKCU_Run", false),
        ("HKLM:Run (Disabled)", HKEY_LOCAL_MACHINE, "SOFTWARE\\CleanSweep\\DisabledStartup\\HKLM_Run", false),
    ];

    for (label, hive_id, sub, enabled) in reg_sources {
        let hive = RegKey::predef(hive_id);
        if let Ok(rk) = hive.open_subkey(sub) {
            for (name, val) in rk.enum_values().flatten() {
                let cmd = val.to_string();
                let hive_str = if hive_id == HKEY_CURRENT_USER { "HKCU" } else { "HKLM" };
                entries.push(StartupEntry {
                    id: format!("REG|{}|{}|{}", hive_str, sub, name),
                    tab: "windows".into(),
                    enabled,
                    key: label.into(),
                    program: name.clone(),
                    publisher: if hive_str == "HKCU" { "Current User".into() } else { "All Users".into() },
                    command: cmd,
                    location: format!("{}\\{}", hive_str, sub),
                    raw_identifier: format!("{}|{}|{}", hive_str, sub, name),
                });
            }
        }
    }

    // Startup Folders
    if let Ok(appdata) = std::env::var("APPDATA") {
        let folder = PathBuf::from(appdata)
            .join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        if let Ok(rd) = fs::read_dir(&folder) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() {
                    let fname = e.file_name().to_string_lossy().to_string();
                    if fname.eq_ignore_ascii_case("desktop.ini") {
                        continue;
                    }
                    let enabled = !fname.ends_with(".disabled");
                    entries.push(StartupEntry {
                        id: format!("FOLDER|{}", p.to_string_lossy()),
                        tab: "windows".into(),
                        enabled,
                        key: "Startup Folder".into(),
                        program: fname.trim_end_matches(".disabled").to_string(),
                        publisher: "User Startup Folder".into(),
                        command: p.to_string_lossy().to_string(),
                        location: folder.to_string_lossy().to_string(),
                        raw_identifier: p.to_string_lossy().to_string(),
                    });
                }
            }
        }
    }

    entries
}

fn list_scheduled_tasks() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    let script = r#"
Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\Microsoft\*' } | Select-Object -First 80 TaskName, TaskPath, State, @{Name='Action';Expression={($_.Actions | Select-Object -First 1).Execute}} | ConvertTo-Json -Compress
"#;
    if let Ok(raw) = run_powershell(script) {
        if let Ok(parsed) = serde_json::from_str::<Value>(raw.trim()) {
            let arr = match parsed {
                Value::Array(a) => a,
                o @ Value::Object(_) => vec![o],
                _ => vec![],
            };
            for v in arr {
                let name = v["TaskName"].as_str().unwrap_or("").to_string();
                let path = v["TaskPath"].as_str().unwrap_or("\\").to_string();
                let state_num = v["State"].as_i64().unwrap_or(3);
                // PowerShell ScheduledTask State enum: 1=Disabled, 3=Ready, 4=Running
                let enabled = state_num != 1;
                let action = v["Action"].as_str().unwrap_or("").to_string();
                let full_id = format!("{}{}", path, name);
                entries.push(StartupEntry {
                    id: format!("TASK|{}", full_id),
                    tab: "scheduled_tasks".into(),
                    enabled,
                    key: "Task Scheduler".into(),
                    program: name,
                    publisher: path.clone(),
                    command: action,
                    location: path,
                    raw_identifier: full_id,
                });
            }
        }
    }
    entries
}

fn list_context_menu_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);
    let roots = [
        ("File", "*\\shellex\\ContextMenuHandlers"),
        ("Directory", "Directory\\shellex\\ContextMenuHandlers"),
        ("Folder Background", "Directory\\Background\\shellex\\ContextMenuHandlers"),
        ("Drive", "Drive\\shellex\\ContextMenuHandlers"),
    ];
    for (label, sub) in roots {
        if let Ok(k) = hkcr.open_subkey(sub) {
            for handler in k.enum_keys().flatten() {
                if let Ok(hk) = k.open_subkey(&handler) {
                    let val: String = hk.get_value("").unwrap_or_default();
                    let enabled = !val.starts_with('-');
                    entries.push(StartupEntry {
                        id: format!("CTX|{}|{}", sub, handler),
                        tab: "context_menu".into(),
                        enabled,
                        key: label.into(),
                        program: handler.clone(),
                        publisher: "Explorer Shell Extension".into(),
                        command: val,
                        location: format!("HKCR\\{}\\{}", sub, handler),
                        raw_identifier: format!("{}\\{}", sub, handler),
                    });
                }
            }
        }
    }
    entries
}

fn list_services_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(svcs) = hklm.open_subkey("SYSTEM\\CurrentControlSet\\Services") {
        for name in svcs.enum_keys().flatten() {
            if let Ok(k) = svcs.open_subkey(&name) {
                let img: String = k.get_value("ImagePath").unwrap_or_default();
                let lower = img.to_lowercase();
                if lower.is_empty()
                    || lower.contains("\\windows\\system32\\")
                    || lower.ends_with(".sys")
                    || lower.contains("svchost")
                {
                    continue;
                }
                let start: u32 = k.get_value("Start").unwrap_or(3);
                let display: String = k.get_value("DisplayName").unwrap_or_else(|_| name.clone());
                let start_label = match start {
                    2 => "Automatic",
                    3 => "Manual",
                    4 => "Disabled",
                    _ => "Other",
                };
                entries.push(StartupEntry {
                    id: format!("SVC|{}", name),
                    tab: "services".into(),
                    enabled: start != 4,
                    key: start_label.into(),
                    program: display,
                    publisher: name.clone(),
                    command: img,
                    location: format!("HKLM\\SYSTEM\\CurrentControlSet\\Services\\{}", name),
                    raw_identifier: name,
                });
            }
        }
    }
    entries.sort_by(|a, b| a.program.to_lowercase().cmp(&b.program.to_lowercase()));
    entries
}

pub fn toggle_startup_entry(entry: StartupEntry, enable: bool, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!(
                "[Dry-Run] Would {} '{}'.",
                if enable { "enable" } else { "disable" },
                entry.program
            ),
            details: vec![],
        };
    }

    match entry.tab.as_str() {
        "windows" => {
            if entry.id.starts_with("FOLDER|") {
                let p = PathBuf::from(&entry.raw_identifier);
                let new_p = if enable {
                    PathBuf::from(entry.raw_identifier.trim_end_matches(".disabled"))
                } else {
                    PathBuf::from(format!("{}.disabled", entry.raw_identifier))
                };
                match fs::rename(&p, &new_p) {
                    Ok(_) => ActionResult {
                        success: true,
                        dry_run: false,
                        message: format!("Updated startup folder item '{}'.", entry.program),
                        details: vec![],
                    },
                    Err(e) => ActionResult {
                        success: false,
                        dry_run: false,
                        message: format!("Failed to rename startup item: {}", e),
                        details: vec![],
                    },
                }
            } else {
                let parts: Vec<&str> = entry.raw_identifier.splitn(3, '|').collect();
                if parts.len() != 3 {
                    return ActionResult {
                        success: false,
                        dry_run: false,
                        message: "Invalid startup entry identifier.".into(),
                        details: vec![],
                    };
                }
                let (hive_str, src_sub, name) = (parts[0], parts[1], parts[2]);
                let hive = if hive_str == "HKCU" {
                    RegKey::predef(HKEY_CURRENT_USER)
                } else {
                    RegKey::predef(HKEY_LOCAL_MACHINE)
                };
                let dst_sub = if enable {
                    if hive_str == "HKCU" {
                        "Software\\Microsoft\\Windows\\CurrentVersion\\Run"
                    } else {
                        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run"
                    }
                } else if hive_str == "HKCU" {
                    "Software\\CleanSweep\\DisabledStartup\\HKCU_Run"
                } else {
                    "SOFTWARE\\CleanSweep\\DisabledStartup\\HKLM_Run"
                };

                if let Ok((dst, _)) = hive.create_subkey(dst_sub) {
                    if let Err(e) = dst.set_value(name, &entry.command) {
                        return ActionResult {
                            success: false,
                            dry_run: false,
                            message: format!("Failed to write destination key: {}", e),
                            details: vec![],
                        };
                    }
                }
                if let Ok(src) = hive.open_subkey_with_flags(src_sub, KEY_WRITE) {
                    let _ = src.delete_value(name);
                }
                ActionResult {
                    success: true,
                    dry_run: false,
                    message: format!(
                        "{} startup item '{}'.",
                        if enable { "Enabled" } else { "Disabled" },
                        entry.program
                    ),
                    details: vec![],
                }
            }
        }
        "scheduled_tasks" => {
            let flag = if enable { "/ENABLE" } else { "/DISABLE" };
            let mut cmd = Command::new("schtasks");
            cmd.args(["/Change", "/TN", &entry.raw_identifier, flag]);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            match cmd.output() {
                Ok(o) if o.status.success() => ActionResult {
                    success: true,
                    dry_run: false,
                    message: format!(
                        "{} scheduled task '{}'.",
                        if enable { "Enabled" } else { "Disabled" },
                        entry.program
                    ),
                    details: vec![],
                },
                Ok(o) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: format!(
                        "Failed (Run as Administrator): {}",
                        String::from_utf8_lossy(&o.stderr).trim()
                    ),
                    details: vec![],
                },
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: e.to_string(),
                    details: vec![],
                },
            }
        }
        "context_menu" => {
            let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);
            match hkcr.open_subkey_with_flags(&entry.raw_identifier, KEY_READ | KEY_WRITE) {
                Ok(k) => {
                    let cur: String = k.get_value("").unwrap_or_default();
                    let next = if enable {
                        cur.trim_start_matches('-').to_string()
                    } else if cur.starts_with('-') {
                        cur
                    } else {
                        format!("-{}", cur)
                    };
                    let _ = k.set_value("", &next);
                    ActionResult {
                        success: true,
                        dry_run: false,
                        message: format!(
                            "{} context menu handler '{}'.",
                            if enable { "Enabled" } else { "Disabled" },
                            entry.program
                        ),
                        details: vec![],
                    }
                }
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: format!("Requires Administrator privileges: {}", e),
                    details: vec![],
                },
            }
        }
        "services" => {
            let mode = if enable { "demand" } else { "disabled" };
            let mut cmd = Command::new("sc");
            cmd.args(["config", &entry.raw_identifier, "start=", mode]);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            match cmd.output() {
                Ok(o) if o.status.success() => ActionResult {
                    success: true,
                    dry_run: false,
                    message: format!(
                        "Set service '{}' startup to {}.",
                        entry.program, mode
                    ),
                    details: vec![],
                },
                Ok(o) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: format!(
                        "Requires Administrator privileges: {}",
                        String::from_utf8_lossy(&o.stdout).trim()
                    ),
                    details: vec![],
                },
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: e.to_string(),
                    details: vec![],
                },
            }
        }
        _ => ActionResult {
            success: false,
            dry_run: false,
            message: "Unknown startup tab.".into(),
            details: vec![],
        },
    }
}

pub fn delete_startup_entry(entry: StartupEntry, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would delete startup item '{}'.", entry.program),
            details: vec![],
        };
    }

    match entry.tab.as_str() {
        "windows" => {
            if entry.id.starts_with("FOLDER|") {
                match fs::remove_file(&entry.raw_identifier) {
                    Ok(_) => ActionResult {
                        success: true,
                        dry_run: false,
                        message: format!("Deleted '{}'.", entry.program),
                        details: vec![],
                    },
                    Err(e) => ActionResult {
                        success: false,
                        dry_run: false,
                        message: e.to_string(),
                        details: vec![],
                    },
                }
            } else {
                let parts: Vec<&str> = entry.raw_identifier.splitn(3, '|').collect();
                if parts.len() == 3 {
                    let hive = if parts[0] == "HKCU" {
                        RegKey::predef(HKEY_CURRENT_USER)
                    } else {
                        RegKey::predef(HKEY_LOCAL_MACHINE)
                    };
                    if let Ok(k) = hive.open_subkey_with_flags(parts[1], KEY_WRITE) {
                        if let Ok(_) = k.delete_value(parts[2]) {
                            return ActionResult {
                                success: true,
                                dry_run: false,
                                message: format!("Deleted startup entry '{}'.", entry.program),
                                details: vec![],
                            };
                        }
                    }
                }
                ActionResult {
                    success: false,
                    dry_run: false,
                    message: "Failed to delete startup registry entry (may need Admin).".into(),
                    details: vec![],
                }
            }
        }
        "scheduled_tasks" => {
            let mut cmd = Command::new("schtasks");
            cmd.args(["/Delete", "/TN", &entry.raw_identifier, "/F"]);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            match cmd.output() {
                Ok(o) if o.status.success() => ActionResult {
                    success: true,
                    dry_run: false,
                    message: format!("Deleted scheduled task '{}'.", entry.program),
                    details: vec![],
                },
                Ok(o) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: String::from_utf8_lossy(&o.stderr).trim().to_string(),
                    details: vec![],
                },
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: e.to_string(),
                    details: vec![],
                },
            }
        }
        _ => ActionResult {
            success: false,
            dry_run: false,
            message: "Delete is only supported for Windows Startup & Scheduled Tasks. Use Disable for Services/Context Menu.".into(),
            details: vec![],
        },
    }
}

// ==================== BROWSER PLUGINS ====================

pub fn list_browser_plugins() -> Vec<BrowserPluginItem> {
    let mut plugins = Vec::new();
    let local = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    let roaming = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_default();

    let chromium_dirs = [
        ("Microsoft Edge", local.join("Microsoft\\Edge\\User Data\\Default\\Extensions")),
        ("Google Chrome", local.join("Google\\Chrome\\User Data\\Default\\Extensions")),
        ("Brave", local.join("BraveSoftware\\Brave-Browser\\User Data\\Default\\Extensions")),
        ("Vivaldi", local.join("Vivaldi\\User Data\\Default\\Extensions")),
    ];

    for (browser, ext_root) in chromium_dirs {
        if let Ok(ext_ids) = fs::read_dir(&ext_root) {
            for id_entry in ext_ids.flatten() {
                if !id_entry.path().is_dir() {
                    continue;
                }
                let ext_id = id_entry.file_name().to_string_lossy().to_string();
                if let Ok(versions) = fs::read_dir(id_entry.path()) {
                    if let Some(ver_entry) = versions.flatten().find(|v| v.path().is_dir()) {
                        let manifest_path = ver_entry.path().join("manifest.json");
                        if let Ok(txt) = fs::read_to_string(&manifest_path) {
                            if let Ok(json) = serde_json::from_str::<Value>(&txt) {
                                let mut name = json["name"].as_str().unwrap_or(&ext_id).to_string();
                                if name.starts_with("__MSG_") {
                                    // Resolve localized message if available
                                    name = resolve_i18n_msg(&ver_entry.path(), &name)
                                        .unwrap_or_else(|| ext_id.clone());
                                }
                                let version = json["version"].as_str().unwrap_or("").to_string();
                                let mut desc = json["description"].as_str().unwrap_or("").to_string();
                                if desc.starts_with("__MSG_") {
                                    desc = resolve_i18n_msg(&ver_entry.path(), &desc).unwrap_or_default();
                                }
                                plugins.push(BrowserPluginItem {
                                    id: format!("{}::{}", browser, ext_id),
                                    browser: browser.into(),
                                    name,
                                    version,
                                    description: desc,
                                    enabled: true,
                                    path: id_entry.path().to_string_lossy().to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Firefox extensions.json
    let ff_profiles = roaming.join("Mozilla\\Firefox\\Profiles");
    if let Ok(rd) = fs::read_dir(&ff_profiles) {
        for p in rd.flatten() {
            let ext_json = p.path().join("extensions.json");
            if let Ok(txt) = fs::read_to_string(&ext_json) {
                if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                    if let Some(addons) = v["addons"].as_array() {
                        for a in addons {
                            if a["type"].as_str() != Some("extension") {
                                continue;
                            }
                            let name = a["defaultLocale"]["name"]
                                .as_str()
                                .or_else(|| a["id"].as_str())
                                .unwrap_or("Firefox Extension")
                                .to_string();
                            let desc = a["defaultLocale"]["description"]
                                .as_str()
                                .unwrap_or("")
                                .to_string();
                            plugins.push(BrowserPluginItem {
                                id: format!("Firefox::{}", a["id"].as_str().unwrap_or("")),
                                browser: "Mozilla Firefox".into(),
                                name,
                                version: a["version"].as_str().unwrap_or("").to_string(),
                                description: desc,
                                enabled: a["active"].as_bool().unwrap_or(true),
                                path: a["path"].as_str().unwrap_or("").to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    plugins.sort_by(|a, b| a.browser.cmp(&b.browser).then_with(|| a.name.cmp(&b.name)));
    plugins
}

fn resolve_i18n_msg(ext_ver_dir: &Path, key: &str) -> Option<String> {
    let trimmed = key.trim_start_matches("__MSG_").trim_end_matches("__");
    for locale in ["en", "en_US", "en_GB"] {
        let p = ext_ver_dir.join("_locales").join(locale).join("messages.json");
        if let Ok(txt) = fs::read_to_string(p) {
            if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                if let Some(m) = v[trimmed]["message"].as_str() {
                    return Some(m.to_string());
                }
                // Case-insensitive fallback
                if let Some(obj) = v.as_object() {
                    for (k, val) in obj {
                        if k.eq_ignore_ascii_case(trimmed) {
                            if let Some(m) = val["message"].as_str() {
                                return Some(m.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn remove_browser_plugin(plugin: BrowserPluginItem, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would remove plugin '{}' from {}.", plugin.name, plugin.browser),
            details: vec![],
        };
    }
    let p = Path::new(&plugin.path);
    if !p.exists() {
        return ActionResult {
            success: false,
            dry_run: false,
            message: "Extension path no longer exists.".into(),
            details: vec![],
        };
    }
    let res = if p.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    };
    match res {
        Ok(_) => ActionResult {
            success: true,
            dry_run: false,
            message: format!("Removed extension '{}'. Restart {} to apply.", plugin.name, plugin.browser),
            details: vec![],
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Failed to remove extension (close browser first): {}", e),
            details: vec![],
        },
    }
}

pub fn export_text_report(filename: &str, content: &str) -> Result<String, String> {
    let dir = dirs::document_dir().unwrap_or_else(crate::settings::app_data_dir);
    let path = dir.join(filename);
    fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}
