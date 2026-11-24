use crate::models::{AppSettings, ActionResult, ScheduleConfig};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn app_data_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("CleanSweep");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn backups_dir() -> PathBuf {
    let dir = app_data_dir().join("Backups");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<AppSettings>(&content) {
            return parsed;
        }
    }
    AppSettings::default()
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let path = settings_path();
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;

    // Sync "Run at Windows Startup" registry entry if not dry-run
    if !settings.dry_run {
        let _ = sync_run_at_startup(settings.run_at_startup);
    }
    Ok(())
}

fn sync_run_at_startup(enable: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run_key, _) = hkcu
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|e| e.to_string())?;
    if enable {
        if let Ok(exe) = std::env::current_exe() {
            let cmd = format!("\"{}\" --minimized", exe.to_string_lossy());
            run_key.set_value("CleanSweep", &cmd).map_err(|e| e.to_string())?;
        }
    } else {
        let _ = run_key.delete_value("CleanSweep");
    }
    Ok(())
}

pub fn get_schedule_config() -> ScheduleConfig {
    let mut cmd = Command::new("schtasks");
    cmd.args(["/Query", "/TN", "CleanSweepAutoClean", "/FO", "LIST"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    if let Ok(out) = cmd.output() {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let mut time = "03:00".to_string();
            let mut frequency = "WEEKLY".to_string();
            for line in stdout.lines() {
                let lower = line.to_lowercase();
                if lower.contains("next run time") {
                    if let Some(pos) = line.find(':') {
                        let val = line[pos + 1..].trim();
                        if val.len() >= 5 {
                            time = val.chars().take(16).collect();
                        }
                    }
                }
                if lower.contains("daily") {
                    frequency = "DAILY".into();
                } else if lower.contains("monthly") {
                    frequency = "MONTHLY".into();
                }
            }
            return ScheduleConfig {
                enabled: true,
                frequency,
                time: if time.len() == 5 { time } else { "03:00".into() },
                day_of_week: "SUN".into(),
                status_text: "Scheduled task 'CleanSweepAutoClean' is active".into(),
            };
        }
    }

    ScheduleConfig {
        enabled: false,
        frequency: "WEEKLY".into(),
        time: "03:00".into(),
        day_of_week: "SUN".into(),
        status_text: "No scheduled automatic cleaning configured".into(),
    }
}

pub fn save_schedule_config(config: ScheduleConfig, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!(
                "[Dry-Run] Would {} scheduled task CleanSweepAutoClean ({} at {})",
                if config.enabled { "create/update" } else { "delete" },
                config.frequency,
                config.time
            ),
            details: vec![],
        };
    }

    if !config.enabled {
        let mut cmd = Command::new("schtasks");
        cmd.args(["/Delete", "/TN", "CleanSweepAutoClean", "/F"]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.output();
        return ActionResult {
            success: true,
            dry_run: false,
            message: "Scheduled cleaning task removed.".into(),
            details: vec![],
        };
    }

    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "cleansweep.exe".into());
    let tr = format!("\"{}\" --auto-clean", exe);
    let freq = match config.frequency.as_str() {
        "DAILY" => "DAILY",
        "MONTHLY" => "MONTHLY",
        _ => "WEEKLY",
    };

    let mut args = vec![
        "/Create".to_string(),
        "/F".to_string(),
        "/TN".to_string(),
        "CleanSweepAutoClean".to_string(),
        "/TR".to_string(),
        tr,
        "/SC".to_string(),
        freq.to_string(),
        "/ST".to_string(),
        config.time.clone(),
    ];
    if freq == "WEEKLY" {
        args.push("/D".into());
        args.push(if config.day_of_week.is_empty() {
            "SUN".into()
        } else {
            config.day_of_week.clone()
        });
    }

    let mut cmd = Command::new("schtasks");
    cmd.args(&args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(out) if out.status.success() => ActionResult {
            success: true,
            dry_run: false,
            message: format!("Scheduled {} cleaning at {}.", freq, config.time),
            details: vec![String::from_utf8_lossy(&out.stdout).trim().to_string()],
        },
        Ok(out) => ActionResult {
            success: false,
            dry_run: false,
            message: format!(
                "Failed to schedule task: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
            details: vec![],
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Error invoking schtasks: {}", e),
            details: vec![],
        },
    }
}
