use crate::models::{ActionResult, AppSettings, ScheduleConfig};
use crate::system_info::run_powershell;
use std::fs;
use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegKey;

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
    let script = r#"
$t = Get-ScheduledTask -TaskName 'CleanSweepAutoClean' -ErrorAction SilentlyContinue
if ($t) {
    $trig = $t.Triggers | Select-Object -First 1
    $info = Get-ScheduledTaskInfo -TaskName 'CleanSweepAutoClean' -ErrorAction SilentlyContinue
    [PSCustomObject]@{
        exists = $true
        nextRun = if($info -and $info.NextRunTime){$info.NextRunTime.ToString('yyyy-MM-dd HH:mm')}else{''}
    } | ConvertTo-Json -Compress
}
"#;
    if let Ok(raw) = run_powershell(script) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(raw.trim()) {
            if v["exists"].as_bool().unwrap_or(false) {
                let next_run = v["nextRun"].as_str().unwrap_or("");
                return ScheduleConfig {
                    enabled: true,
                    frequency: "WEEKLY".into(),
                    time: "03:00".into(),
                    day_of_week: "SUN".into(),
                    status_text: if next_run.is_empty() {
                        "Scheduled task 'CleanSweepAutoClean' is active".into()
                    } else {
                        format!("Active — Next run: {}", next_run)
                    },
                };
            }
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
        let _ = run_powershell(
            "Unregister-ScheduledTask -TaskName 'CleanSweepAutoClean' -Confirm:$false -ErrorAction SilentlyContinue",
        );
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
    let safe_exe = exe.replace('\'', "''");
    let safe_time = config.time.replace('\'', "");
    let day = match config.day_of_week.as_str() {
        "MON" => "Monday",
        "TUE" => "Tuesday",
        "WED" => "Wednesday",
        "THU" => "Thursday",
        "FRI" => "Friday",
        "SAT" => "Saturday",
        _ => "Sunday",
    };

    let trigger_cmd = match config.frequency.as_str() {
        "DAILY" => format!("New-ScheduledTaskTrigger -Daily -At '{}'", safe_time),
        "MONTHLY" => format!("New-ScheduledTaskTrigger -Daily -DaysInterval 30 -At '{}'", safe_time),
        _ => format!("New-ScheduledTaskTrigger -Weekly -DaysOfWeek {} -At '{}'", day, safe_time),
    };

    let script = format!(
        r#"
$action = New-ScheduledTaskAction -Execute '{}' -Argument '--auto-clean'
$trigger = {}
Register-ScheduledTask -TaskName 'CleanSweepAutoClean' -Action $action -Trigger $trigger -Description 'CleanSweep Automated System Cleaning' -Force | Out-Null
"#,
        safe_exe, trigger_cmd
    );

    match run_powershell(&script) {
        Ok(_) => ActionResult {
            success: true,
            dry_run: false,
            message: format!("Scheduled {} cleaning at {}.", config.frequency, config.time),
            details: vec![],
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Failed to schedule task: {}", e),
            details: vec![],
        },
    }
}
