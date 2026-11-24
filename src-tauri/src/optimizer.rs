use crate::models::{ActionResult, OptimizerApp};
use crate::settings::app_data_dir;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use sysinfo::System;
use winreg::enums::*;
use winreg::RegKey;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn sleeping_store_path() -> PathBuf {
    app_data_dir().join("sleeping_apps.json")
}

fn load_sleeping_apps() -> Vec<OptimizerApp> {
    if let Ok(txt) = fs::read_to_string(sleeping_store_path()) {
        if let Ok(v) = serde_json::from_str::<Vec<OptimizerApp>>(&txt) {
            return v;
        }
    }
    Vec::new()
}

fn save_sleeping_apps(apps: &[OptimizerApp]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(apps).map_err(|e| e.to_string())?;
    fs::write(sleeping_store_path(), json).map_err(|e| e.to_string())
}

pub fn scan_optimizer_apps() -> Vec<OptimizerApp> {
    let mut result = load_sleeping_apps();
    let sleeping_ids: std::collections::HashSet<String> =
        result.iter().map(|a| a.identifier.to_lowercase()).collect();

    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut proc_mem: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    for (_pid, p) in sys.processes() {
        let n = p.name().to_string_lossy().to_lowercase();
        *proc_mem.entry(n).or_insert(0.0) += p.memory() as f64 / (1024.0 * 1024.0);
    }

    // 1. Scan HKCU & HKLM Run startup items
    for (hive_label, hive) in [
        ("HKCU", RegKey::predef(HKEY_CURRENT_USER)),
        ("HKLM", RegKey::predef(HKEY_LOCAL_MACHINE)),
    ] {
        let sub = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
        if let Ok(rk) = hive.open_subkey(sub) {
            for (name, val) in rk.enum_values().flatten() {
                if name.eq_ignore_ascii_case("CleanSweep") || name.eq_ignore_ascii_case("SecurityHealth") {
                    continue;
                }
                let cmd_val = val.to_string();
                let id = format!("{}\\{}\\{}", hive_label, sub, name);
                if sleeping_ids.contains(&id.to_lowercase()) {
                    continue;
                }
                let exe_guess = cmd_val
                    .trim_matches('"')
                    .split('\\')
                    .last()
                    .unwrap_or("")
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_matches('"')
                    .to_lowercase();
                let mem = proc_mem.get(&exe_guess).copied().unwrap_or(0.0);
                let impact = if mem > 150.0 {
                    "High"
                } else if mem > 40.0 {
                    "Medium"
                } else {
                    "Low"
                };

                result.push(OptimizerApp {
                    id: id.clone(),
                    name: name.clone(),
                    publisher: if hive_label == "HKCU" {
                        "Current User Startup".into()
                    } else {
                        "System Startup".into()
                    },
                    impact: impact.into(),
                    memory_mb: (mem * 10.0).round() / 10.0,
                    status: "active".into(),
                    source_type: "startup_reg".into(),
                    identifier: id,
                    original_value: cmd_val,
                });
            }
        }
    }

    // 2. Scan notable third-party automatic background services
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(svcs) = hklm.open_subkey("SYSTEM\\CurrentControlSet\\Services") {
        let mut added = 0usize;
        for svc_name in svcs.enum_keys().flatten() {
            if added >= 25 {
                break;
            }
            if let Ok(k) = svcs.open_subkey(&svc_name) {
                let start_type: u32 = k.get_value("Start").unwrap_or(4);
                let img: String = k.get_value("ImagePath").unwrap_or_default();
                let lower_img = img.to_lowercase();
                // Only auto-start (2) non-Windows third-party services
                if start_type == 2
                    && !lower_img.is_empty()
                    && !lower_img.contains("\\windows\\")
                    && !lower_img.contains("svchost")
                    && !lower_img.ends_with(".sys")
                {
                    let id = format!("SERVICE::{}", svc_name);
                    if sleeping_ids.contains(&id.to_lowercase()) {
                        continue;
                    }
                    let display: String = k.get_value("DisplayName").unwrap_or_else(|_| svc_name.clone());
                    let exe_guess = img
                        .trim_matches('"')
                        .split('\\')
                        .last()
                        .unwrap_or("")
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim_matches('"')
                        .to_lowercase();
                    let mem = proc_mem.get(&exe_guess).copied().unwrap_or(0.0);
                    let impact = if mem > 120.0 {
                        "High"
                    } else if mem > 30.0 {
                        "Medium"
                    } else {
                        "Low"
                    };

                    added += 1;
                    result.push(OptimizerApp {
                        id: id.clone(),
                        name: display,
                        publisher: format!("Background Service ({})", svc_name),
                        impact: impact.into(),
                        memory_mb: (mem * 10.0).round() / 10.0,
                        status: "active".into(),
                        source_type: "service".into(),
                        identifier: id,
                        original_value: svc_name,
                    });
                }
            }
        }
    }

    result.sort_by(|a, b| {
        b.memory_mb
            .partial_cmp(&a.memory_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    result
}

pub fn sleep_optimizer_app(app: OptimizerApp, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would put '{}' to sleep.", app.name),
            details: vec![],
        };
    }

    let mut details = Vec::new();
    match app.source_type.as_str() {
        "startup_reg" => {
            // identifier format: "HKCU\Software\...\Run\ValueName"
            let parts: Vec<&str> = app.identifier.splitn(2, '\\').collect();
            if parts.len() == 2 {
                let hive = if parts[0] == "HKCU" {
                    RegKey::predef(HKEY_CURRENT_USER)
                } else {
                    RegKey::predef(HKEY_LOCAL_MACHINE)
                };
                if let Some(last_slash) = parts[1].rfind('\\') {
                    let sub = &parts[1][..last_slash];
                    let val_name = &parts[1][last_slash + 1..];
                    match hive.open_subkey_with_flags(sub, KEY_WRITE) {
                        Ok(k) => {
                            if let Err(e) = k.delete_value(val_name) {
                                return ActionResult {
                                    success: false,
                                    dry_run: false,
                                    message: format!("Failed to disable startup entry (may need Admin): {}", e),
                                    details,
                                };
                            }
                            details.push(format!("Removed startup entry '{}' (saved for wake-up)", val_name));
                        }
                        Err(e) => {
                            return ActionResult {
                                success: false,
                                dry_run: false,
                                message: format!("Cannot open registry key (may need Admin): {}", e),
                                details,
                            };
                        }
                    }
                }
            }
        }
        "service" => {
            let svc = &app.original_value;
            let mut stop_cmd = Command::new("sc");
            stop_cmd.args(["stop", svc]);
            #[cfg(windows)]
            stop_cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = stop_cmd.output();

            let mut cfg_cmd = Command::new("sc");
            cfg_cmd.args(["config", svc, "start=", "demand"]);
            #[cfg(windows)]
            cfg_cmd.creation_flags(CREATE_NO_WINDOW);
            match cfg_cmd.output() {
                Ok(out) if out.status.success() => {
                    details.push(format!("Service '{}' set to Manual and stopped", svc));
                }
                Ok(out) => {
                    return ActionResult {
                        success: false,
                        dry_run: false,
                        message: format!(
                            "Failed to pause service (Run as Administrator): {}",
                            String::from_utf8_lossy(&out.stdout).trim()
                        ),
                        details,
                    };
                }
                Err(e) => {
                    return ActionResult {
                        success: false,
                        dry_run: false,
                        message: format!("Failed to invoke sc.exe: {}", e),
                        details,
                    };
                }
            }
        }
        _ => {}
    }

    let mut sleeping = load_sleeping_apps();
    let mut updated = app.clone();
    updated.status = "sleeping".into();
    updated.memory_mb = 0.0;
    sleeping.retain(|x| x.identifier != updated.identifier);
    sleeping.push(updated);
    let _ = save_sleeping_apps(&sleeping);

    ActionResult {
        success: true,
        dry_run: false,
        message: format!("'{}' is now sleeping and will not run in the background.", app.name),
        details,
    }
}

pub fn wake_optimizer_app(app: OptimizerApp, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would wake '{}' up.", app.name),
            details: vec![],
        };
    }

    match app.source_type.as_str() {
        "startup_reg" => {
            let parts: Vec<&str> = app.identifier.splitn(2, '\\').collect();
            if parts.len() == 2 {
                let hive = if parts[0] == "HKCU" {
                    RegKey::predef(HKEY_CURRENT_USER)
                } else {
                    RegKey::predef(HKEY_LOCAL_MACHINE)
                };
                if let Some(last_slash) = parts[1].rfind('\\') {
                    let sub = &parts[1][..last_slash];
                    let val_name = &parts[1][last_slash + 1..];
                    if let Ok((k, _)) = hive.create_subkey(sub) {
                        if let Err(e) = k.set_value(val_name, &app.original_value) {
                            return ActionResult {
                                success: false,
                                dry_run: false,
                                message: format!("Failed to restore startup entry: {}", e),
                                details: vec![],
                            };
                        }
                    }
                }
            }
        }
        "service" => {
            let svc = &app.original_value;
            let mut cfg_cmd = Command::new("sc");
            cfg_cmd.args(["config", svc, "start=", "auto"]);
            #[cfg(windows)]
            cfg_cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = cfg_cmd.output();

            let mut start_cmd = Command::new("sc");
            start_cmd.args(["start", svc]);
            #[cfg(windows)]
            start_cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = start_cmd.output();
        }
        _ => {}
    }

    let mut sleeping = load_sleeping_apps();
    sleeping.retain(|x| x.identifier != app.identifier);
    let _ = save_sleeping_apps(&sleeping);

    ActionResult {
        success: true,
        dry_run: false,
        message: format!("'{}' has been woken up and restored to normal behavior.", app.name),
        details: vec![],
    }
}
