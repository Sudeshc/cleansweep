use crate::models::{ActionResult, DriverItem};
use crate::settings::backups_dir;
use crate::system_info::run_powershell;
use chrono::{NaiveDate, Utc};
use serde_json::Value;
use std::fs;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn scan_drivers() -> Result<Vec<DriverItem>, String> {
    let script = r#"
$drivers = Get-CimInstance Win32_PnPSignedDriver | Where-Object { $_.DeviceName -and $_.DriverVersion } | Select-Object DeviceName, DeviceClass, Manufacturer, DriverVersion, @{Name='DriverDateStr';Expression={if($_.DriverDate){$_.DriverDate.ToString('yyyy-MM-dd')}else{''}}}, InfName, IsSigned, DeviceID
$pnp = Get-CimInstance Win32_PnPEntity | Select-Object DeviceID, ConfigManagerErrorCode
$errMap = @{}
foreach ($p in $pnp) { if ($p.DeviceID) { $errMap[$p.DeviceID] = [int]$p.ConfigManagerErrorCode } }
$out = foreach ($d in $drivers) {
    $code = 0
    if ($d.DeviceID -and $errMap.ContainsKey($d.DeviceID)) { $code = $errMap[$d.DeviceID] }
    [PSCustomObject]@{
        deviceName = [string]$d.DeviceName
        deviceClass = [string]$d.DeviceClass
        manufacturer = [string]$d.Manufacturer
        driverVersion = [string]$d.DriverVersion
        driverDate = [string]$d.DriverDateStr
        infName = [string]$d.InfName
        isSigned = [bool]$d.IsSigned
        problemCode = $code
    }
}
$out | ConvertTo-Json -Depth 3 -Compress
"#;

    let raw = run_powershell(script)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(vec![]);
    }

    let parsed: Value = serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
    let arr = match parsed {
        Value::Array(a) => a,
        obj @ Value::Object(_) => vec![obj],
        _ => vec![],
    };

    let today = Utc::now().date_naive();
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for (idx, v) in arr.into_iter().enumerate() {
        let device_name = v["deviceName"].as_str().unwrap_or("").trim().to_string();
        if device_name.is_empty() || seen.contains(&device_name) {
            continue;
        }
        seen.insert(device_name.clone());

        let driver_date = v["driverDate"].as_str().unwrap_or("").to_string();
        let age_days = NaiveDate::parse_from_str(&driver_date, "%Y-%m-%d")
            .map(|d| (today - d).num_days())
            .unwrap_or(0);
        let problem_code = v["problemCode"].as_u64().unwrap_or(0) as u32;

        let status = if problem_code != 0 {
            "problem"
        } else if age_days > 730 {
            "outdated"
        } else {
            "up_to_date"
        };

        items.push(DriverItem {
            id: format!("drv_{}", idx),
            device_name,
            device_class: v["deviceClass"].as_str().unwrap_or("System").to_string(),
            manufacturer: v["manufacturer"].as_str().unwrap_or("Microsoft").to_string(),
            driver_version: v["driverVersion"].as_str().unwrap_or("").to_string(),
            driver_date,
            inf_name: v["infName"].as_str().unwrap_or("").to_string(),
            is_signed: v["isSigned"].as_bool().unwrap_or(true),
            status: status.into(),
            problem_code,
            age_days,
            update_title: None,
        });
    }

    // Sort: problems first, then outdated, then alphabetical
    items.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "problem" => 0,
            "update_available" => 1,
            "outdated" => 2,
            _ => 3,
        };
        rank(&a.status)
            .cmp(&rank(&b.status))
            .then_with(|| a.device_name.cmp(&b.device_name))
    });

    Ok(items)
}

pub fn check_windows_update_drivers() -> Result<Vec<String>, String> {
    let script = r#"
try {
    $session = New-Object -ComObject Microsoft.Update.Session
    $searcher = $session.CreateUpdateSearcher()
    $result = $searcher.Search("IsInstalled=0 and Type='Driver'")
    $titles = @()
    foreach ($u in $result.Updates) { $titles += $u.Title }
    $titles | ConvertTo-Json -Compress
} catch {
    '[]'
}
"#;
    let raw = run_powershell(script)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(vec![]);
    }
    match serde_json::from_str::<Value>(trimmed) {
        Ok(Value::Array(arr)) => Ok(arr
            .into_iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect()),
        Ok(Value::String(s)) => Ok(vec![s]),
        _ => Ok(vec![]),
    }
}

pub fn backup_driver(inf_name: &str, dry_run: bool) -> ActionResult {
    let dest = backups_dir().join("Drivers");
    let _ = fs::create_dir_all(&dest);

    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!(
                "[Dry-Run] Would export driver '{}' to {}",
                if inf_name.is_empty() { "all third-party drivers" } else { inf_name },
                dest.display()
            ),
            details: vec![],
        };
    }

    let target = if inf_name.is_empty() { "*" } else { inf_name };
    let mut cmd = Command::new("pnputil");
    cmd.args(["/export-driver", target, &dest.to_string_lossy()]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(out) if out.status.success() => ActionResult {
            success: true,
            dry_run: false,
            message: format!("Exported driver backup to {}", dest.display()),
            details: vec![String::from_utf8_lossy(&out.stdout).trim().to_string()],
        },
        Ok(out) => ActionResult {
            success: false,
            dry_run: false,
            message: format!(
                "Driver export returned error (note: inbox Microsoft drivers cannot be exported; third-party OEM drivers require Admin): {}",
                String::from_utf8_lossy(&out.stdout).trim()
            ),
            details: vec![],
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Failed to invoke pnputil: {}", e),
            details: vec![],
        },
    }
}

pub fn open_windows_update_drivers() -> Result<(), String> {
    let mut cmd = Command::new("cmd");
    cmd.args(["/C", "start", "ms-settings:windowsupdate-optionalupdates"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}
