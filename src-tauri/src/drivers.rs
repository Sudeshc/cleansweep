use crate::models::{ActionResult, DriverItem, WuDriverUpdate};
use crate::settings::backups_dir;
use crate::system_info::{run_powershell, shell_open};
use chrono::{NaiveDate, Utc};
use serde_json::Value;
use std::fs;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Windows intentionally assigns historical placeholder timestamps to certain built-in/chipset
/// drivers so PnP prefers hardware-specific OEM packages (Microsoft: 2006-06-21, Intel: 1968-07-17).
fn is_placeholder_driver_date(date_str: &str) -> bool {
    matches!(date_str, "2006-06-21" | "1968-07-17" | "1970-01-01" | "")
}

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

        let inf_name = v["infName"].as_str().unwrap_or("").to_string();
        let is_inbox = !inf_name.to_lowercase().starts_with("oem");
        let driver_date = v["driverDate"].as_str().unwrap_or("").to_string();
        let is_placeholder = is_placeholder_driver_date(&driver_date);
        let age_days = if is_placeholder {
            0
        } else {
            NaiveDate::parse_from_str(&driver_date, "%Y-%m-%d")
                .map(|d| (today - d).num_days().max(0))
                .unwrap_or(0)
        };
        let problem_code = v["problemCode"].as_u64().unwrap_or(0) as u32;

        // Only flag third-party OEM drivers genuinely older than 3 years (1095 days) as "outdated"
        // (Inbox Microsoft drivers & Intel 1968-07-17 chipset placeholders are healthy system drivers.)
        let status = if problem_code != 0 {
            "problem"
        } else if !is_inbox && !is_placeholder && age_days > 1095 {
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
            inf_name,
            is_signed: v["isSigned"].as_bool().unwrap_or(true),
            is_inbox,
            status: status.into(),
            problem_code,
            age_days,
            update_title: None,
            update_id: None,
        });
    }

    // Sort: WU updates -> problems -> aging OEM -> up-to-date
    items.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "update_available" => 0,
            "problem" => 1,
            "outdated" => 2,
            _ => 3,
        };
        rank(&a.status)
            .cmp(&rank(&b.status))
            .then_with(|| a.is_inbox.cmp(&b.is_inbox))
            .then_with(|| a.device_name.cmp(&b.device_name))
    });

    Ok(items)
}

pub fn check_windows_update_drivers() -> Result<Vec<WuDriverUpdate>, String> {
    let script = r#"
$session = New-Object -ComObject Microsoft.Update.Session
$searcher = $session.CreateUpdateSearcher()
$result = $searcher.Search("IsInstalled=0 and Type='Driver'")
$items = @()
foreach ($u in $result.Updates) {
    $items += [PSCustomObject]@{
        updateId = [string]$u.Identity.UpdateID
        title = [string]$u.Title
        driverModel = [string]$u.DriverModel
        driverClass = [string]$u.DriverClass
        driverManufacturer = [string]$u.DriverManufacturer
        driverVerDate = if($u.DriverVerDate){$u.DriverVerDate.ToString('yyyy-MM-dd')}else{''}
        isDownloaded = [bool]$u.IsDownloaded
        isMandatory = [bool]$u.IsMandatory
        rebootRequired = [bool]$u.RebootRequired
    }
}
$items | ConvertTo-Json -Depth 3 -Compress
"#;
    let raw = run_powershell(script)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(vec![]);
    }
    let parsed: Value = serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
    let arr = match parsed {
        Value::Array(a) => a,
        obj @ Value::Object(_) => vec![obj],
        _ => vec![],
    };

    let mut list = Vec::new();
    for v in arr {
        let update_id = v["updateId"].as_str().unwrap_or("").to_string();
        let title = v["title"].as_str().unwrap_or("").to_string();
        if update_id.is_empty() && title.is_empty() {
            continue;
        }
        list.push(WuDriverUpdate {
            update_id,
            title,
            driver_model: v["driverModel"].as_str().unwrap_or("").to_string(),
            driver_class: v["driverClass"].as_str().unwrap_or("").to_string(),
            driver_manufacturer: v["driverManufacturer"].as_str().unwrap_or("").to_string(),
            driver_ver_date: v["driverVerDate"].as_str().unwrap_or("").to_string(),
            is_downloaded: v["isDownloaded"].as_bool().unwrap_or(false),
            is_mandatory: v["isMandatory"].as_bool().unwrap_or(false),
            reboot_required: v["rebootRequired"].as_bool().unwrap_or(false),
        });
    }
    Ok(list)
}

pub fn install_wu_drivers(update_ids: Vec<String>, dry_run: bool) -> ActionResult {
    if update_ids.is_empty() {
        return ActionResult {
            success: false,
            dry_run,
            message: "No driver updates selected.".into(),
            details: vec![],
        };
    }

    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!(
                "[Dry-Run] Would download and install {} Windows Update driver(s).",
                update_ids.len()
            ),
            details: update_ids,
        };
    }

    if !crate::system_info::is_elevated() {
        return ActionResult {
            success: false,
            dry_run: false,
            message: "Administrator privileges required to install Windows Update drivers — click 'Run as Admin' in the top bar and retry.".into(),
            details: vec![],
        };
    }

    let id_literals: Vec<String> = update_ids
        .iter()
        .map(|id| format!("'{}'", id.replace('\'', "''")))
        .collect();
    let ids_ps = format!("@({})", id_literals.join(","));

    let script = format!(
        r#"
$targetIds = {}
$session = New-Object -ComObject Microsoft.Update.Session
$searcher = $session.CreateUpdateSearcher()
$searchResult = $searcher.Search("IsInstalled=0 and Type='Driver'")
$toInstall = New-Object -ComObject Microsoft.Update.UpdateColl
$titles = @()
foreach ($u in $searchResult.Updates) {{
    if ($targetIds -contains [string]$u.Identity.UpdateID) {{
        if (-not $u.EulaAccepted) {{ $u.AcceptEula() }}
        [void]$toInstall.Add($u)
        $titles += [string]$u.Title
    }}
}}
if ($toInstall.Count -eq 0) {{
    [PSCustomObject]@{{
        ok = $false
        reboot = $false
        message = 'Selected driver update(s) are no longer offered by Windows Update.'
        details = @()
    }} | ConvertTo-Json -Depth 3 -Compress
    exit 0
}}
$downloader = $session.CreateUpdateDownloader()
$downloader.Updates = $toInstall
$dlRes = $downloader.Download()
$installer = $session.CreateUpdateInstaller()
$installer.Updates = $toInstall
$instRes = $installer.Install()
$codeMap = @{{ 0='NotStarted'; 1='InProgress'; 2='Succeeded'; 3='SucceededWithErrors'; 4='Failed'; 5='Aborted' }}
$details = @()
for ($i = 0; $i -lt $toInstall.Count; $i++) {{
    $r = $instRes.GetUpdateResult($i)
    $label = if ($codeMap.ContainsKey([int]$r.ResultCode)) {{ $codeMap[[int]$r.ResultCode] }} else {{ "Code $($r.ResultCode)" }}
    $details += "$($titles[$i]) — $label"
}}
$ok = ($instRes.ResultCode -eq 2 -or $instRes.ResultCode -eq 3)
$overall = if ($codeMap.ContainsKey([int]$instRes.ResultCode)) {{ $codeMap[[int]$instRes.ResultCode] }} else {{ "Code $($instRes.ResultCode)" }}
[PSCustomObject]@{{
    ok = $ok
    reboot = [bool]$instRes.RebootRequired
    message = "Installed $($toInstall.Count) driver update(s): $overall$(if($instRes.RebootRequired){{' (restart required)'}}else{{''}})"
    details = $details
}} | ConvertTo-Json -Depth 3 -Compress
"#,
        ids_ps
    );

    match run_powershell(&script) {
        Ok(raw) => match serde_json::from_str::<Value>(raw.trim()) {
            Ok(v) => ActionResult {
                success: v["ok"].as_bool().unwrap_or(false),
                dry_run: false,
                message: v["message"]
                    .as_str()
                    .unwrap_or("Driver installation finished.")
                    .to_string(),
                details: v["details"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
            },
            Err(_) => ActionResult {
                success: false,
                dry_run: false,
                message: "Unexpected response from Windows Update installer.".into(),
                details: vec![raw.trim().to_string()],
            },
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Windows Update driver install failed: {}", e),
            details: vec![],
        },
    }
}

pub fn rescan_hardware_devices(dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: "[Dry-Run] Would trigger PnP hardware rescan (pnputil /scan-devices).".into(),
            details: vec![],
        };
    }
    let mut cmd = Command::new("pnputil");
    cmd.arg("/scan-devices");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) if out.status.success() => ActionResult {
            success: true,
            dry_run: false,
            message: "Hardware rescan complete.".into(),
            details: vec![String::from_utf8_lossy(&out.stdout).trim().to_string()],
        },
        Ok(out) => ActionResult {
            success: false,
            dry_run: false,
            message: format!(
                "Hardware rescan requires Administrator privileges: {}",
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
    shell_open("ms-settings:windowsupdate-optionalupdates", None)
}

pub fn open_device_manager() -> Result<(), String> {
    shell_open("devmgmt.msc", None)
}

pub fn open_driver_search(device_name: &str, manufacturer: &str) -> Result<(), String> {
    let raw_query = format!("{} {} Windows 11 driver download", manufacturer.trim(), device_name.trim());
    let encoded: String = raw_query
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect();
    let url = format!("https://www.bing.com/search?q={}", encoded);
    shell_open(&url, None)
}
