use crate::models::{AppSettings, RegistryBackupInfo, RegistryFixResult, RegistryIssue};
use crate::settings::backups_dir;
use crate::system_info::shell_open;
use chrono::Local;
use std::fs;
use std::path::Path;
use uuid::Uuid;
use winreg::enums::*;
use winreg::{RegKey, RegValue};

fn expand_env_vars(input: &str) -> String {
    let mut s = input.to_string();
    for var in [
        "SystemRoot",
        "WINDIR",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "CommonProgramFiles",
        "LOCALAPPDATA",
        "APPDATA",
        "USERPROFILE",
        "ProgramData",
        "SystemDrive",
    ] {
        if let Ok(val) = std::env::var(var) {
            let pat = format!("%{}%", var);
            // Case-insensitive replace
            let lower_s = s.to_lowercase();
            let lower_pat = pat.to_lowercase();
            if let Some(idx) = lower_s.find(&lower_pat) {
                s.replace_range(idx..idx + pat.len(), &val);
            }
        }
    }
    s
}

fn extract_exe_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let expanded = expand_env_vars(trimmed);
    let candidate = if expanded.starts_with('"') {
        expanded
            .split('"')
            .nth(1)
            .unwrap_or("")
            .trim()
            .to_string()
    } else {
        // Handle unquoted paths with spaces up to .exe / .dll / .ocx / .cpl / .wav / .chm
        let lower = expanded.to_lowercase();
        let mut found = None;
        for ext in [".exe", ".dll", ".ocx", ".cpl", ".scr", ".wav", ".chm", ".hlp", ".ttf", ".otf", ".ttc", ".fon"] {
            if let Some(pos) = lower.find(ext) {
                found = Some(expanded[..pos + ext.len()].to_string());
                break;
            }
        }
        found.unwrap_or_else(|| {
            expanded
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string()
        })
    };

    let cleaned = candidate
        .trim_start_matches("\\??\\")
        .trim_start_matches("@")
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();

    if cleaned.len() < 4 || !cleaned.contains('\\') {
        return None;
    }
    // Only check absolute local drive paths (e.g., C:\...)
    let bytes = cleaned.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        Some(cleaned)
    } else {
        None
    }
}

fn is_registry_excluded(reg_key: &str, settings: &AppSettings) -> bool {
    let lower = reg_key.to_lowercase();
    for ex in &settings.exclude_paths {
        if ex.kind == "registry" && !ex.path.trim().is_empty() {
            if lower.starts_with(&ex.path.trim().to_lowercase()) {
                return true;
            }
        }
    }
    false
}

pub fn scan_registry(categories: &[String], settings: &AppSettings) -> Vec<RegistryIssue> {
    let mut issues = Vec::new();
    let has = |cat: &str| categories.is_empty() || categories.iter().any(|c| c == cat);

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);

    // 1. Missing Shared DLLs
    if has("Missing Shared DLLs") {
        let sub = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\SharedDLLs";
        if let Ok(key) = hklm.open_subkey(sub) {
            for (name, _) in key.enum_values().flatten() {
                if let Some(path) = extract_exe_path(&name) {
                    if !Path::new(&path).exists() {
                        issues.push(RegistryIssue {
                            id: Uuid::new_v4().to_string(),
                            category: "Missing Shared DLLs".into(),
                            problem: "Missing Shared DLL".into(),
                            data: path,
                            registry_key: format!("HKLM\\{}", sub),
                            value_name: Some(name),
                            hive: "HKLM".into(),
                            subkey: sub.into(),
                            delete_key_instead_of_value: false,
                        });
                    }
                }
            }
        }
    }

    // 2. Unused File Extensions
    if has("Unused File Extensions") {
        let mut count = 0usize;
        for ext_name in hkcr.enum_keys().flatten() {
            if count >= 120 {
                break;
            }
            if !ext_name.starts_with('.') || ext_name.len() < 2 {
                continue;
            }
            if let Ok(ext_key) = hkcr.open_subkey(&ext_name) {
                let default_prog: String = ext_key.get_value("").unwrap_or_default();
                let has_subkeys = ext_key.enum_keys().next().is_some();
                if !default_prog.is_empty() && !has_subkeys {
                    if hkcr.open_subkey(&default_prog).is_err() {
                        count += 1;
                        issues.push(RegistryIssue {
                            id: Uuid::new_v4().to_string(),
                            category: "Unused File Extensions".into(),
                            problem: format!("Orphaned file extension ({})", ext_name),
                            data: format!("Points to missing ProgID '{}'", default_prog),
                            registry_key: format!("HKCR\\{}", ext_name),
                            value_name: None,
                            hive: "HKCR".into(),
                            subkey: ext_name,
                            delete_key_instead_of_value: true,
                        });
                    }
                }
            }
        }
    }

    // 3. ActiveX and Class Issues (CLSID InprocServer32 / LocalServer32 missing files)
    if has("ActiveX and Class Issues") {
        if let Ok(clsid_root) = hkcr.open_subkey("CLSID") {
            let mut checked = 0usize;
            for clsid in clsid_root.enum_keys().flatten() {
                if checked >= 600 || issues.len() > 250 {
                    break;
                }
                checked += 1;
                for server in ["InprocServer32", "LocalServer32"] {
                    let sub = format!("CLSID\\{}\\{}", clsid, server);
                    if let Ok(sk) = hkcr.open_subkey(&sub) {
                        if let Ok(val) = sk.get_value::<String, _>("") {
                            if let Some(p) = extract_exe_path(&val) {
                                // Skip System32/SysWOW64 files (WOW64 redirection safety)
                                let lower = p.to_lowercase();
                                if lower.contains("\\windows\\system32\\") || lower.contains("\\windows\\syswow64\\") {
                                    continue;
                                }
                                if !Path::new(&p).exists() {
                                    issues.push(RegistryIssue {
                                        id: Uuid::new_v4().to_string(),
                                        category: "ActiveX and Class Issues".into(),
                                        problem: format!("Invalid {} reference", server),
                                        data: p,
                                        registry_key: format!("HKCR\\{}", sub),
                                        value_name: None,
                                        hive: "HKCR".into(),
                                        subkey: format!("CLSID\\{}", clsid),
                                        delete_key_instead_of_value: true,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 4. Type Libraries
    if has("Type Libraries") {
        if let Ok(tl_root) = hkcr.open_subkey("TypeLib") {
            let mut checked = 0usize;
            for guid in tl_root.enum_keys().flatten() {
                if checked >= 300 {
                    break;
                }
                checked += 1;
                if let Ok(gkey) = hkcr.open_subkey(format!("TypeLib\\{}", guid)) {
                    for ver in gkey.enum_keys().flatten() {
                        for arch in ["0\\win32", "0\\win64"] {
                            let sub = format!("TypeLib\\{}\\{}\\{}", guid, ver, arch);
                            if let Ok(ak) = hkcr.open_subkey(&sub) {
                                if let Ok(val) = ak.get_value::<String, _>("") {
                                    if let Some(p) = extract_exe_path(&val) {
                                        if !p.to_lowercase().contains("\\windows\\") && !Path::new(&p).exists() {
                                            issues.push(RegistryIssue {
                                                id: Uuid::new_v4().to_string(),
                                                category: "Type Libraries".into(),
                                                problem: "Missing TypeLib reference".into(),
                                                data: p,
                                                registry_key: format!("HKCR\\{}", sub),
                                                value_name: None,
                                                hive: "HKCR".into(),
                                                subkey: format!("TypeLib\\{}\\{}", guid, ver),
                                                delete_key_instead_of_value: true,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 5. Application Paths
    if has("Application Paths") {
        for (hive_name, hive) in [("HKLM", &hklm), ("HKCU", &hkcu)] {
            let base = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths";
            if let Ok(ap_key) = hive.open_subkey(base) {
                for app in ap_key.enum_keys().flatten() {
                    let sub = format!("{}\\{}", base, app);
                    if let Ok(ak) = hive.open_subkey(&sub) {
                        if let Ok(val) = ak.get_value::<String, _>("") {
                            if let Some(p) = extract_exe_path(&val) {
                                if !Path::new(&p).exists() {
                                    issues.push(RegistryIssue {
                                        id: Uuid::new_v4().to_string(),
                                        category: "Application Paths".into(),
                                        problem: format!("Invalid App Path ({})", app),
                                        data: p,
                                        registry_key: format!("{}\\{}", hive_name, sub),
                                        value_name: None,
                                        hive: hive_name.into(),
                                        subkey: sub,
                                        delete_key_instead_of_value: true,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 6. Fonts
    if has("Fonts") {
        let sub = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts";
        let fonts_dir = format!(
            "{}\\Fonts",
            std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())
        );
        if let Ok(fk) = hklm.open_subkey(sub) {
            for (name, val) in fk.enum_values().flatten() {
                let s = val.to_string();
                let full_path = if s.contains('\\') {
                    expand_env_vars(&s)
                } else {
                    format!("{}\\{}", fonts_dir, s)
                };
                if !s.is_empty() && !Path::new(&full_path).exists() {
                    issues.push(RegistryIssue {
                        id: Uuid::new_v4().to_string(),
                        category: "Fonts".into(),
                        problem: format!("Missing font file ({})", name),
                        data: full_path,
                        registry_key: format!("HKLM\\{}", sub),
                        value_name: Some(name),
                        hive: "HKLM".into(),
                        subkey: sub.into(),
                        delete_key_instead_of_value: false,
                    });
                }
            }
        }
    }

    // 7. Help Files
    if has("Help Files") {
        for sub in [
            "SOFTWARE\\Microsoft\\Windows\\Help",
            "SOFTWARE\\Microsoft\\Windows\\HTML Help",
        ] {
            if let Ok(hk) = hklm.open_subkey(sub) {
                for (name, val) in hk.enum_values().flatten() {
                    let dir = expand_env_vars(&val.to_string());
                    let full = format!("{}\\{}", dir.trim_end_matches('\\'), name);
                    if !dir.is_empty() && !Path::new(&full).exists() && !Path::new(&dir).exists() {
                        issues.push(RegistryIssue {
                            id: Uuid::new_v4().to_string(),
                            category: "Help Files".into(),
                            problem: "Missing Help File".into(),
                            data: full,
                            registry_key: format!("HKLM\\{}", sub),
                            value_name: Some(name),
                            hive: "HKLM".into(),
                            subkey: sub.into(),
                            delete_key_instead_of_value: false,
                        });
                    }
                }
            }
        }
    }

    // 8. Installer
    if has("Installer") {
        let sub = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Installer\\Folders";
        if let Ok(ik) = hklm.open_subkey(sub) {
            for (name, _) in ik.enum_values().flatten() {
                let p = name.trim();
                if p.len() > 3 && p.contains(":\\") && !Path::new(p).exists() {
                    issues.push(RegistryIssue {
                        id: Uuid::new_v4().to_string(),
                        category: "Installer".into(),
                        problem: "Invalid Installer Reference Folder".into(),
                        data: p.to_string(),
                        registry_key: format!("HKLM\\{}", sub),
                        value_name: Some(name),
                        hive: "HKLM".into(),
                        subkey: sub.into(),
                        delete_key_instead_of_value: false,
                    });
                }
            }
        }
    }

    // 9. Run At Startup (broken startup references)
    if has("Run At Startup") {
        for (hive_name, hive) in [("HKCU", &hkcu), ("HKLM", &hklm)] {
            for sub in [
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
            ] {
                if let Ok(rk) = hive.open_subkey(sub) {
                    for (name, val) in rk.enum_values().flatten() {
                        if let Some(p) = extract_exe_path(&val.to_string()) {
                            if !Path::new(&p).exists() {
                                issues.push(RegistryIssue {
                                    id: Uuid::new_v4().to_string(),
                                    category: "Run At Startup".into(),
                                    problem: format!("Missing Startup executable ({})", name),
                                    data: p,
                                    registry_key: format!("{}\\{}", hive_name, sub),
                                    value_name: Some(name),
                                    hive: hive_name.into(),
                                    subkey: sub.into(),
                                    delete_key_instead_of_value: false,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // 10. MUI Cache
    if has("MUI Cache") {
        let sub = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache";
        if let Ok(mk) = hkcu.open_subkey(sub) {
            for (name, _) in mk.enum_values().flatten() {
                if name.starts_with('@') || name.eq_ignore_ascii_case("LangID") {
                    continue;
                }
                if let Some(p) = extract_exe_path(&name) {
                    if !Path::new(&p).exists() {
                        issues.push(RegistryIssue {
                            id: Uuid::new_v4().to_string(),
                            category: "MUI Cache".into(),
                            problem: "Missing MUI Reference".into(),
                            data: p,
                            registry_key: format!("HKCU\\{}", sub),
                            value_name: Some(name),
                            hive: "HKCU".into(),
                            subkey: sub.into(),
                            delete_key_instead_of_value: false,
                        });
                    }
                }
            }
        }
    }

    // 11. Sound Events
    if has("Sound Events") {
        let base = "AppEvents\\Schemes\\Apps";
        if let Ok(apps_key) = hkcu.open_subkey(base) {
            for app in apps_key.enum_keys().flatten() {
                if let Ok(ak) = apps_key.open_subkey(&app) {
                    for evt in ak.enum_keys().flatten() {
                        let sub = format!("{}\\{}\\{}\\.Current", base, app, evt);
                        if let Ok(ck) = hkcu.open_subkey(&sub) {
                            if let Ok(val) = ck.get_value::<String, _>("") {
                                if let Some(p) = extract_exe_path(&val) {
                                    if !Path::new(&p).exists() {
                                        issues.push(RegistryIssue {
                                            id: Uuid::new_v4().to_string(),
                                            category: "Sound Events".into(),
                                            problem: format!("Missing Sound Event file ({}/{})", app, evt),
                                            data: p,
                                            registry_key: format!("HKCU\\{}", sub),
                                            value_name: Some("".into()),
                                            hive: "HKCU".into(),
                                            subkey: sub,
                                            delete_key_instead_of_value: false,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 12. Obsolete Software (empty keys in HKCU\Software)
    if has("Obsolete Software") {
        if let Ok(sw) = hkcu.open_subkey("Software") {
            let protected = ["microsoft", "policies", "classes", "registeredapplications", "clients", "windows"];
            for vendor in sw.enum_keys().flatten() {
                if protected.iter().any(|p| vendor.eq_ignore_ascii_case(p)) {
                    continue;
                }
                if let Ok(vk) = sw.open_subkey(&vendor) {
                    let has_subs = vk.enum_keys().next().is_some();
                    let has_vals = vk.enum_values().next().is_some();
                    if !has_subs && !has_vals {
                        issues.push(RegistryIssue {
                            id: Uuid::new_v4().to_string(),
                            category: "Obsolete Software".into(),
                            problem: "Empty obsolete software key".into(),
                            data: format!("HKCU\\Software\\{}", vendor),
                            registry_key: format!("HKCU\\Software\\{}", vendor),
                            value_name: None,
                            hive: "HKCU".into(),
                            subkey: format!("Software\\{}", vendor),
                            delete_key_instead_of_value: true,
                        });
                    }
                }
            }
        }
    }

    // 13. Applications (Uninstall entries pointing to missing uninstaller)
    if has("Applications") {
        for (hive_name, hive) in [("HKCU", &hkcu), ("HKLM", &hklm)] {
            let base = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
            if let Ok(uk) = hive.open_subkey(base) {
                for app in uk.enum_keys().flatten() {
                    let sub = format!("{}\\{}", base, app);
                    if let Ok(ak) = hive.open_subkey(&sub) {
                        if let Ok(uninst) = ak.get_value::<String, _>("UninstallString") {
                            if let Some(p) = extract_exe_path(&uninst) {
                                let lower = p.to_lowercase();
                                if lower.contains("msiexec") || lower.contains("\\windows\\") {
                                    continue;
                                }
                                if !Path::new(&p).exists() {
                                    let disp: String = ak.get_value("DisplayName").unwrap_or_else(|_| app.clone());
                                    issues.push(RegistryIssue {
                                        id: Uuid::new_v4().to_string(),
                                        category: "Applications".into(),
                                        problem: format!("Orphaned application uninstall entry ({})", disp),
                                        data: p,
                                        registry_key: format!("{}\\{}", hive_name, sub),
                                        value_name: None,
                                        hive: hive_name.into(),
                                        subkey: sub,
                                        delete_key_instead_of_value: true,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 14. Start Menu Ordering
    if has("Start Menu Ordering") {
        let sub = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\MenuOrder\\Start Menu2\\Programs";
        if let Ok(mk) = hkcu.open_subkey(sub) {
            if mk.get_raw_value("Order").is_ok() {
                issues.push(RegistryIssue {
                    id: Uuid::new_v4().to_string(),
                    category: "Start Menu Ordering".into(),
                    problem: "Cached Start Menu Ordering data".into(),
                    data: "MenuOrder\\Order binary cache".into(),
                    registry_key: format!("HKCU\\{}", sub),
                    value_name: Some("Order".into()),
                    hive: "HKCU".into(),
                    subkey: sub.into(),
                    delete_key_instead_of_value: false,
                });
            }
        }
    }

    // 15. Windows Services (non-system third-party services with missing binary)
    if has("Windows Services") {
        let base = "SYSTEM\\CurrentControlSet\\Services";
        if let Ok(sk) = hklm.open_subkey(base) {
            for svc in sk.enum_keys().flatten() {
                let sub = format!("{}\\{}", base, svc);
                if let Ok(k) = hklm.open_subkey(&sub) {
                    if let Ok(img) = k.get_value::<String, _>("ImagePath") {
                        if let Some(p) = extract_exe_path(&img) {
                            let lower = p.to_lowercase();
                            if lower.contains("\\windows\\") || lower.contains("svchost") || lower.ends_with(".sys") {
                                continue;
                            }
                            if !Path::new(&p).exists() {
                                issues.push(RegistryIssue {
                                    id: Uuid::new_v4().to_string(),
                                    category: "Windows Services".into(),
                                    problem: format!("Orphaned Windows Service binary ({})", svc),
                                    data: p,
                                    registry_key: format!("HKLM\\{}", sub),
                                    value_name: None,
                                    hive: "HKLM".into(),
                                    subkey: sub,
                                    delete_key_instead_of_value: true,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Filter out excluded registry keys
    issues
        .into_iter()
        .filter(|i| !is_registry_excluded(&i.registry_key, settings))
        .collect()
}

fn reg_hive_full(short: &str) -> &'static str {
    match short {
        "HKCU" => "HKEY_CURRENT_USER",
        "HKCR" => "HKEY_CLASSES_ROOT",
        _ => "HKEY_LOCAL_MACHINE",
    }
}

fn escape_reg_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn format_reg_value(name: &str, val: &RegValue) -> String {
    let lhs = if name.is_empty() {
        "@".to_string()
    } else {
        format!("\"{}\"", escape_reg_str(name))
    };

    match val.vtype {
        RegType::REG_SZ => {
            let s = val.to_string();
            format!("{}=\"{}\"", lhs, escape_reg_str(&s))
        }
        RegType::REG_DWORD => {
            let n = if val.bytes.len() >= 4 {
                u32::from_le_bytes([val.bytes[0], val.bytes[1], val.bytes[2], val.bytes[3]])
            } else {
                0
            };
            format!("{}=dword:{:08x}", lhs, n)
        }
        RegType::REG_EXPAND_SZ => {
            let hex: Vec<String> = val.bytes.iter().map(|b| format!("{:02x}", b)).collect();
            format!("{}=hex(2):{}", lhs, hex.join(","))
        }
        RegType::REG_MULTI_SZ => {
            let hex: Vec<String> = val.bytes.iter().map(|b| format!("{:02x}", b)).collect();
            format!("{}=hex(7):{}", lhs, hex.join(","))
        }
        RegType::REG_QWORD => {
            let hex: Vec<String> = val.bytes.iter().map(|b| format!("{:02x}", b)).collect();
            format!("{}=hex(b):{}", lhs, hex.join(","))
        }
        _ => {
            let hex: Vec<String> = val.bytes.iter().map(|b| format!("{:02x}", b)).collect();
            format!("{}=hex:{}", lhs, hex.join(","))
        }
    }
}

fn export_reg_key_recursive(hive: &RegKey, hive_full: &str, subkey: &str, depth: usize, out: &mut String) {
    if depth > 6 {
        return;
    }
    let Ok(k) = hive.open_subkey(subkey) else {
        return;
    };
    out.push_str(&format!("[{}\\{}]\r\n", hive_full, subkey));
    for (name, val) in k.enum_values().flatten() {
        out.push_str(&format_reg_value(&name, &val));
        out.push_str("\r\n");
    }
    out.push_str("\r\n");
    for child in k.enum_keys().flatten() {
        let child_sub = format!("{}\\{}", subkey, child);
        export_reg_key_recursive(hive, hive_full, &child_sub, depth + 1, out);
    }
}

fn create_reg_backup(issues: &[RegistryIssue]) -> Result<String, String> {
    let ts = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let backup_path = backups_dir().join(format!("registry-backup-{}.reg", ts));
    let mut content = String::from(
        "Windows Registry Editor Version 5.00\r\n; CleanSweep Automatic Registry Backup\r\n\r\n",
    );

    let mut exported_keys = std::collections::HashSet::new();
    for issue in issues {
        let hive_full = reg_hive_full(&issue.hive);
        let full_key = format!("{}\\{}", hive_full, issue.subkey);
        if exported_keys.contains(&full_key) {
            continue;
        }
        exported_keys.insert(full_key);

        let hive = match issue.hive.as_str() {
            "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
            "HKCR" => RegKey::predef(HKEY_CLASSES_ROOT),
            _ => RegKey::predef(HKEY_LOCAL_MACHINE),
        };
        export_reg_key_recursive(&hive, hive_full, &issue.subkey, 0, &mut content);
    }

    fs::write(&backup_path, content).map_err(|e| e.to_string())?;
    Ok(backup_path.to_string_lossy().to_string())
}

pub fn fix_registry_issues(issues: &[RegistryIssue], settings: &AppSettings) -> RegistryFixResult {
    if issues.is_empty() {
        return RegistryFixResult {
            dry_run: settings.dry_run,
            fixed_count: 0,
            failed_count: 0,
            backup_path: None,
            errors: vec![],
        };
    }

    if settings.dry_run {
        return RegistryFixResult {
            dry_run: true,
            fixed_count: issues.len() as u64,
            failed_count: 0,
            backup_path: Some("[Dry-Run] Backup skipped in simulation mode".into()),
            errors: vec![],
        };
    }

    let backup_path = if settings.auto_registry_backup {
        create_reg_backup(issues).ok()
    } else {
        None
    };

    let mut fixed = 0u64;
    let mut failed = 0u64;
    let mut errors = Vec::new();

    for issue in issues {
        let hive = match issue.hive.as_str() {
            "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
            "HKCR" => RegKey::predef(HKEY_CLASSES_ROOT),
            _ => RegKey::predef(HKEY_LOCAL_MACHINE),
        };

        let res = if issue.delete_key_instead_of_value {
            hive.delete_subkey_all(&issue.subkey)
        } else if let Some(ref val_name) = issue.value_name {
            match hive.open_subkey_with_flags(&issue.subkey, KEY_WRITE) {
                Ok(k) => k.delete_value(val_name),
                Err(e) => Err(e),
            }
        } else {
            Ok(())
        };

        match res {
            Ok(_) => fixed += 1,
            Err(e) => {
                failed += 1;
                if errors.len() < 20 {
                    errors.push(format!("{}: {}", issue.registry_key, e));
                }
            }
        }
    }

    RegistryFixResult {
        dry_run: false,
        fixed_count: fixed,
        failed_count: failed,
        backup_path,
        errors,
    }
}

pub fn list_registry_backups() -> Vec<RegistryBackupInfo> {
    let dir = backups_dir();
    let mut list = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "reg").unwrap_or(false) {
                if let Ok(meta) = e.metadata() {
                    let created = meta
                        .modified()
                        .ok()
                        .map(|t| {
                            let dt: chrono::DateTime<Local> = t.into();
                            dt.format("%Y-%m-%d %H:%M:%S").to_string()
                        })
                        .unwrap_or_default();
                    list.push(RegistryBackupInfo {
                        filename: e.file_name().to_string_lossy().to_string(),
                        path: p.to_string_lossy().to_string(),
                        created_at: created,
                        size_bytes: meta.len(),
                    });
                }
            }
        }
    }
    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    list
}

pub fn restore_registry_backup(path: &str, dry_run: bool) -> Result<String, String> {
    if dry_run {
        return Ok(format!("[Dry-Run] Would open registry backup {}", path));
    }
    shell_open(path, None)?;
    Ok(format!("Opened Registry Editor to restore backup: {}", path))
}
