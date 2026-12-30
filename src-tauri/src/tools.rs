use crate::models::{
    ActionResult, BrowserPluginItem, InstalledApp, SoftwareUpdateItem, SoftwareUpdateProgress,
    StartupEntry,
};
use crate::system_info::{configure_windows_service, run_powershell, shell_open};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use winreg::enums::*;
use winreg::RegKey;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn split_command_line(cmd_line: &str) -> (String, Option<String>) {
    let trimmed = cmd_line.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = rest.find('"') {
            let exe = rest[..end_quote].to_string();
            let args = rest[end_quote + 1..].trim();
            return (
                exe,
                if args.is_empty() {
                    None
                } else {
                    Some(args.to_string())
                },
            );
        }
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let exe = parts.next().unwrap_or("").to_string();
    let args = parts.next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    (exe, args)
}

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
        let (exe, args) = split_command_line(&cmd_str);
        match shell_open(&exe, args.as_deref()) {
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
    let (exe, args) = split_command_line(&app.modify_path);
    match shell_open(&exe, args.as_deref()) {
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

fn resolve_winget_exe() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let alias = PathBuf::from(&local).join("Microsoft\\WindowsApps\\winget.exe");
        if alias.exists() {
            return alias;
        }
    }
    // Fallback for elevated Admin contexts where AppExecutionAlias isn't on PATH
    if let Ok(pf) = std::env::var("ProgramFiles") {
        let winapps = PathBuf::from(pf).join("WindowsApps");
        if let Ok(entries) = fs::read_dir(winapps) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("Microsoft.DesktopAppInstaller_") && name.contains("_x64__") {
                    let candidate = e.path().join("winget.exe");
                    if candidate.exists() {
                        return candidate;
                    }
                }
            }
        }
    }
    PathBuf::from("winget.exe")
}

fn clean_winget_line(raw: &str) -> String {
    // Take final carriage-return segment so spinner frames (\r - \r \ \r |) are discarded
    let after_cr = raw.rsplit('\r').next().unwrap_or(raw);
    // Strip ANSI escape sequences if any
    let mut out = String::with_capacity(after_cr.len());
    let mut chars = after_cr.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(&nc) = chars.peek() {
                    chars.next();
                    if nc.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn char_index_of(haystack: &str, needle: &str) -> Option<usize> {
    haystack
        .find(needle)
        .map(|byte_idx| haystack[..byte_idx].chars().count())
}

#[allow(dead_code)]
fn clean_winget_log(stdout: &str, stderr: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in stdout.lines().chain(stderr.lines()) {
        let cleaned = clean_winget_line(raw).trim().to_string();
        if cleaned.is_empty() {
            continue;
        }
        // Skip pure progress bar / spinner noise lines
        if cleaned.chars().all(|c| {
            matches!(
                c,
                '-' | '\\' | '|' | '/' | ' ' | '█' | '▒' | '▓' | '░' | '─' | '■'
            )
        }) {
            continue;
        }
        if cleaned.contains("MB /") && cleaned.contains('%') {
            continue;
        }
        lines.push(cleaned);
    }
    lines
}

pub fn list_software_updates() -> Result<Vec<SoftwareUpdateItem>, String> {
    let winget = resolve_winget_exe();
    let mut cmd = Command::new(&winget);
    cmd.args([
        "upgrade",
        "--accept-source-agreements",
        "--disable-interactivity",
        "--include-unknown",
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("Windows Package Manager (winget) not available: {}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let lines: Vec<String> = stdout.lines().map(clean_winget_line).collect();

    let mut items = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    // Parse ALL tables in winget output (main upgrades table AND explicit-targeting table)
    let mut i = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.len() >= 10 && trimmed.chars().all(|c| c == '-') && i > 0 {
            let header = &lines[i - 1];
            if let (Some(id_col), Some(ver_col), Some(avail_col)) = (
                char_index_of(header, "Id"),
                char_index_of(header, "Version"),
                char_index_of(header, "Available"),
            ) {
                let src_col = char_index_of(header, "Source");
                i += 1;
                while i < lines.len() {
                    let row = &lines[i];
                    let rt = row.trim();
                    if rt.is_empty()
                        || rt.contains("upgrades available")
                        || rt.contains("upgrade available")
                        || rt.starts_with("The following packages")
                        || rt.starts_with("No installed package")
                        || rt.starts_with("No applicable upgrade")
                    {
                        break;
                    }
                    let chars: Vec<char> = row.chars().collect();
                    if chars.len() < id_col + 2 {
                        i += 1;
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
                    let (available, source) = if let Some(sc) = src_col {
                        (
                            slice(avail_col, sc),
                            if sc < chars.len() {
                                slice(sc, chars.len())
                            } else {
                                "winget".into()
                            },
                        )
                    } else {
                        (slice(avail_col, chars.len()), "winget".into())
                    };

                    // Strip trailing truncation ellipsis if present in name only; never accept truncated IDs
                    if !id.is_empty()
                        && !available.is_empty()
                        && !name.is_empty()
                        && !id.contains(' ')
                        && seen_ids.insert(id.to_lowercase())
                    {
                        items.push(SoftwareUpdateItem {
                            name,
                            id,
                            installed_version: installed,
                            available_version: available,
                            source: if source.is_empty() { "winget".into() } else { source },
                        });
                    }
                    i += 1;
                }
                continue;
            }
        }
        i += 1;
    }

    Ok(items)
}

#[derive(Default, Clone)]
pub struct SoftwareUpdateManager {
    pub active_pids: Arc<Mutex<HashMap<String, u32>>>,
    pub cancelled: Arc<Mutex<HashSet<String>>>,
}

impl SoftwareUpdateManager {
    pub fn cancel(&self, package_id: &str) {
        let pids_to_kill: Vec<u32> = {
            let active = self.active_pids.lock().unwrap();
            let mut cancelled = self.cancelled.lock().unwrap();
            if package_id == "--all" {
                for id in active.keys() {
                    cancelled.insert(id.clone());
                }
                active.values().copied().collect()
            } else {
                cancelled.insert(package_id.to_string());
                active.get(package_id).copied().into_iter().collect()
            }
        };

        if !pids_to_kill.is_empty() {
            let mut sys = sysinfo::System::new();
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            for pid_val in pids_to_kill {
                let pid = sysinfo::Pid::from_u32(pid_val);
                if let Some(p) = sys.process(pid) {
                    let _ = p.kill();
                }
            }
        }
    }

    fn clear_cancelled(&self, package_id: &str) {
        let mut c = self.cancelled.lock().unwrap();
        c.remove(package_id);
    }

    fn is_cancelled(&self, package_id: &str) -> bool {
        let c = self.cancelled.lock().unwrap();
        c.contains(package_id)
    }

    fn register_pid(&self, package_id: &str, pid: u32) {
        let mut a = self.active_pids.lock().unwrap();
        a.insert(package_id.to_string(), pid);
    }

    fn unregister_pid(&self, package_id: &str) {
        let mut a = self.active_pids.lock().unwrap();
        a.remove(package_id);
    }
}

fn parse_percent_from_winget(line: &str) -> Option<u32> {
    // Format 1: explicit "45%"
    if let Some(pct_pos) = line.find('%') {
        let before = line[..pct_pos].trim_end();
        let digits: String = before
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if let Ok(n) = digits.parse::<u32>() {
            if n <= 100 {
                return Some(n);
            }
        }
    }
    // Format 2: winget download bar e.g. "512 MB / 1.48 GB" or "42.1 MB / 120 MB"
    if let Some(slash) = line.find('/') {
        let parse_size_mb = |s: &str| -> Option<f64> {
            let tokens: Vec<&str> = s.trim().split_whitespace().collect();
            if tokens.len() >= 2 {
                let unit = tokens[tokens.len() - 1].to_uppercase();
                let num = tokens[tokens.len() - 2].replace(',', "").parse::<f64>().ok()?;
                return match unit.as_str() {
                    "KB" => Some(num / 1024.0),
                    "MB" => Some(num),
                    "GB" => Some(num * 1024.0),
                    "B" => Some(num / (1024.0 * 1024.0)),
                    _ => None,
                };
            }
            None
        };
        if let (Some(done_mb), Some(total_mb)) = (
            parse_size_mb(&line[..slash]),
            parse_size_mb(&line[slash + 1..]),
        ) {
            if total_mb > 0.0 {
                return Some(((done_mb / total_mb) * 100.0).round().clamp(0.0, 100.0) as u32);
            }
        }
    }
    None
}

fn classify_winget_stage(line: &str) -> (&'static str, Option<u32>) {
    let lower = line.to_lowercase();
    let pct = parse_percent_from_winget(line);
    if lower.contains("verifying") || lower.contains("installer hash") {
        ("verifying", None)
    } else if lower.contains("starting package install") || lower.contains("installing") {
        ("installing", None)
    } else if lower.contains("downloading") || (line.contains('/') && pct.is_some()) {
        ("downloading", pct)
    } else if lower.contains("successfully installed") {
        ("done", Some(100))
    } else {
        ("starting", pct)
    }
}

fn spawn_stream_reader<R: Read + Send + 'static, F: Fn(String) + Send + Sync + 'static>(
    mut reader: R,
    log_buf: Arc<Mutex<Vec<String>>>,
    on_line: Arc<F>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buf = [0u8; 1024];
        let mut pending = Vec::<u8>::new();
        let mut last_emit = Instant::now() - Duration::from_secs(1);

        let flush_line = |raw_bytes: &[u8], last_emit: &mut Instant| {
            let text = String::from_utf8_lossy(raw_bytes);
            let cleaned = clean_winget_line(&text).trim().to_string();
            if cleaned.is_empty() {
                return;
            }
            if cleaned.chars().all(|c| {
                matches!(
                    c,
                    '-' | '\\' | '|' | '/' | ' ' | '█' | '▒' | '▓' | '░' | '─' | '■'
                )
            }) {
                return;
            }
            let is_progress_bar = cleaned.contains('/') && parse_percent_from_winget(&cleaned).is_some();
            if !is_progress_bar {
                let mut log = log_buf.lock().unwrap();
                if log.len() < 120 {
                    log.push(cleaned.clone());
                }
                on_line(cleaned);
                *last_emit = Instant::now();
            } else if last_emit.elapsed() >= Duration::from_millis(180) {
                on_line(cleaned);
                *last_emit = Instant::now();
            }
        };

        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            for &b in &buf[..n] {
                if b == b'\r' || b == b'\n' {
                    if !pending.is_empty() {
                        flush_line(&pending, &mut last_emit);
                        pending.clear();
                    }
                } else {
                    pending.push(b);
                }
            }
        }
        if !pending.is_empty() {
            flush_line(&pending, &mut last_emit);
        }
    })
}

pub fn update_software_package(package_id: &str, silent: bool, dry_run: bool) -> ActionResult {
    let mgr = SoftwareUpdateManager::default();
    update_software_package_with_progress(
        package_id,
        silent,
        dry_run,
        600,
        &mgr,
        |_| {},
    )
}

fn find_msys2_pacman() -> Option<PathBuf> {
    for candidate in [
        "C:\\msys64\\usr\\bin\\pacman.exe",
        "D:\\msys64\\usr\\bin\\pacman.exe",
        "C:\\tools\\msys64\\usr\\bin\\pacman.exe",
    ] {
        let p = PathBuf::from(candidate);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn upgrade_msys2_via_pacman<F>(
    package_id: &str,
    pacman: &Path,
    timeout_secs: u64,
    manager: &SoftwareUpdateManager,
    emit_cb: Arc<F>,
) -> ActionResult
where
    F: Fn(SoftwareUpdateProgress) + Send + Sync + 'static,
{
    let pkg_id = package_id.to_string();
    let log_buf = Arc::new(Mutex::new(Vec::<String>::new()));
    let mut overall_ok = true;
    let mut was_cancelled = false;
    let mut timed_out = false;

    // Standard MSYS2 rolling upgrade runs up to 2 passes (pass 1 may update msys2-runtime)
    for pass in 1..=2 {
        if manager.is_cancelled(package_id) {
            was_cancelled = true;
            break;
        }
        emit_cb(SoftwareUpdateProgress {
            package_id: pkg_id.clone(),
            stage: "installing".into(),
            line: format!("Updating MSYS2 via pacman (pass {}/2)...", pass),
            percent: Some(if pass == 1 { 25 } else { 70 }),
        });

        let mut cmd = Command::new(pacman);
        cmd.args(["-Syu", "--noconfirm"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                overall_ok = false;
                log_buf.lock().unwrap().push(format!("Failed to launch pacman: {}", e));
                break;
            }
        };

        manager.register_pid(package_id, child.id());
        let emit_line_cb = {
            let emit_cb = Arc::clone(&emit_cb);
            let pid = pkg_id.clone();
            Arc::new(move |line: String| {
                emit_cb(SoftwareUpdateProgress {
                    package_id: pid.clone(),
                    stage: "installing".into(),
                    line,
                    percent: Some(if pass == 1 { 40 } else { 85 }),
                });
            })
        };

        let t_out = child
            .stdout
            .take()
            .map(|s| spawn_stream_reader(s, Arc::clone(&log_buf), Arc::clone(&emit_line_cb)));
        let t_err = child
            .stderr
            .take()
            .map(|s| spawn_stream_reader(s, Arc::clone(&log_buf), Arc::clone(&emit_line_cb)));

        let start = Instant::now();
        let timeout = Duration::from_secs(timeout_secs);
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) => {
                    if manager.is_cancelled(package_id) {
                        was_cancelled = true;
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                    if start.elapsed() >= timeout {
                        timed_out = true;
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(_) => break None,
            }
        };

        manager.unregister_pid(package_id);
        if let Some(h) = t_out {
            let _ = h.join();
        }
        if let Some(h) = t_err {
            let _ = h.join();
        }

        if was_cancelled || timed_out {
            overall_ok = false;
            break;
        }
        let ok = status.map(|s| s.success()).unwrap_or(false);
        if !ok {
            // Pass 1 can exit early after updating msys2-runtime; continue to pass 2
            if pass == 2 {
                overall_ok = false;
            }
        }
        let joined = log_buf.lock().unwrap().join(" ").to_lowercase();
        if pass == 1 && joined.contains("there is nothing to do") {
            break;
        }
    }

    manager.clear_cancelled(package_id);
    let log = log_buf.lock().unwrap().clone();

    if was_cancelled {
        emit_cb(SoftwareUpdateProgress {
            package_id: pkg_id,
            stage: "cancelled".into(),
            line: "Cancelled".into(),
            percent: None,
        });
        return ActionResult {
            success: false,
            dry_run: false,
            message: format!("{}: Cancelled by user.", package_id),
            details: log,
        };
    }

    if timed_out {
        emit_cb(SoftwareUpdateProgress {
            package_id: pkg_id,
            stage: "error".into(),
            line: "Timed out".into(),
            percent: None,
        });
        return ActionResult {
            success: false,
            dry_run: false,
            message: format!("{}: MSYS2 pacman upgrade timed out.", package_id),
            details: log,
        };
    }

    if overall_ok {
        emit_cb(SoftwareUpdateProgress {
            package_id: pkg_id,
            stage: "done".into(),
            line: "Updated via pacman".into(),
            percent: Some(100),
        });
        ActionResult {
            success: true,
            dry_run: false,
            message: "Updated MSYS2 via pacman -Syu (note: winget may still show the original base-installer version date).".into(),
            details: log,
        }
    } else {
        emit_cb(SoftwareUpdateProgress {
            package_id: pkg_id,
            stage: "error".into(),
            line: "pacman upgrade failed".into(),
            percent: None,
        });
        ActionResult {
            success: false,
            dry_run: false,
            message: format!("{}: MSYS2 pacman upgrade returned an error (close any open MSYS2 terminals and retry).", package_id),
            details: log,
        }
    }
}

pub fn update_software_package_with_progress<F>(
    package_id: &str,
    silent: bool,
    dry_run: bool,
    timeout_secs: u64,
    manager: &SoftwareUpdateManager,
    on_progress: F,
) -> ActionResult
where
    F: Fn(SoftwareUpdateProgress) + Send + Sync + 'static,
{
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would upgrade '{}' via winget.", package_id),
            details: vec![],
        };
    }

    manager.clear_cancelled(package_id);
    let pkg_id_owned = package_id.to_string();
    let emit_cb = Arc::new(on_progress);

    // MSYS2 intentionally blocks `winget upgrade` (0x8A150114) — use official `pacman -Syu`
    if package_id.eq_ignore_ascii_case("MSYS2.MSYS2") {
        if let Some(pacman) = find_msys2_pacman() {
            return upgrade_msys2_via_pacman(package_id, &pacman, timeout_secs, manager, emit_cb);
        }
    }

    emit_cb(SoftwareUpdateProgress {
        package_id: pkg_id_owned.clone(),
        stage: "starting".into(),
        line: "Starting winget upgrade...".into(),
        percent: None,
    });

    let winget = resolve_winget_exe();
    let mut cmd = Command::new(&winget);
    let mut args: Vec<String> = if package_id == "--all" {
        vec![
            "upgrade".into(),
            "--all".into(),
            "--include-unknown".into(),
            "--accept-package-agreements".into(),
            "--accept-source-agreements".into(),
        ]
    } else {
        vec![
            "upgrade".into(),
            "--id".into(),
            package_id.into(),
            "--exact".into(),
            "--include-unknown".into(),
            "--accept-package-agreements".into(),
            "--accept-source-agreements".into(),
        ]
    };

    if silent {
        args.push("--silent".into());
        args.push("--disable-interactivity".into());
    } else {
        args.push("--interactive".into());
    }

    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    if silent {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            emit_cb(SoftwareUpdateProgress {
                package_id: pkg_id_owned,
                stage: "error".into(),
                line: format!("Failed to launch winget: {}", e),
                percent: None,
            });
            return ActionResult {
                success: false,
                dry_run: false,
                message: format!("Failed to launch winget: {}", e),
                details: vec![],
            };
        }
    };

    manager.register_pid(package_id, child.id());

    let log_buf = Arc::new(Mutex::new(Vec::<String>::new()));
    let emit_line_cb = {
        let emit_cb = Arc::clone(&emit_cb);
        let pid = pkg_id_owned.clone();
        Arc::new(move |line: String| {
            let (stage, percent) = classify_winget_stage(&line);
            emit_cb(SoftwareUpdateProgress {
                package_id: pid.clone(),
                stage: stage.into(),
                line,
                percent,
            });
        })
    };

    let t_out = child
        .stdout
        .take()
        .map(|s| spawn_stream_reader(s, Arc::clone(&log_buf), Arc::clone(&emit_line_cb)));
    let t_err = child
        .stderr
        .take()
        .map(|s| spawn_stream_reader(s, Arc::clone(&log_buf), Arc::clone(&emit_line_cb)));

    let start = Instant::now();
    let timeout = Duration::from_secs(timeout_secs);
    let mut timed_out = false;
    let mut was_cancelled = false;

    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if manager.is_cancelled(package_id) {
                    was_cancelled = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                if start.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(_) => break None,
        }
    };

    manager.unregister_pid(package_id);
    manager.clear_cancelled(package_id);

    if let Some(h) = t_out {
        let _ = h.join();
    }
    if let Some(h) = t_err {
        let _ = h.join();
    }

    let log = log_buf.lock().unwrap().clone();
    let joined_lower = log.join(" ").to_lowercase();

    if was_cancelled {
        let msg = format!("{}: Cancelled by user.", package_id);
        emit_cb(SoftwareUpdateProgress {
            package_id: pkg_id_owned,
            stage: "cancelled".into(),
            line: "Cancelled".into(),
            percent: None,
        });
        return ActionResult {
            success: false,
            dry_run: false,
            message: msg,
            details: log,
        };
    }

    if timed_out {
        let msg = format!(
            "{}: Timed out after {} min (try unchecking Silent Install or updating manually).",
            package_id,
            timeout_secs / 60
        );
        emit_cb(SoftwareUpdateProgress {
            package_id: pkg_id_owned,
            stage: "error".into(),
            line: "Timed out".into(),
            percent: None,
        });
        return ActionResult {
            success: false,
            dry_run: false,
            message: msg,
            details: log,
        };
    }

    let code = exit_status.and_then(|s| s.code()).unwrap_or(-1);
    let ok_exit = exit_status.map(|s| s.success()).unwrap_or(false);

    // 0 = OK, 3010 / -1978334967 (0x8A150109) = Installed, restart required
    if ok_exit || code == 3010 || code == -1978334967 {
        let reboot_note = if code == 3010 || code == -1978334967 {
            " (restart required to finish)"
        } else {
            ""
        };
        emit_cb(SoftwareUpdateProgress {
            package_id: pkg_id_owned,
            stage: "done".into(),
            line: format!("Updated{}", reboot_note),
            percent: Some(100),
        });
        return ActionResult {
            success: true,
            dry_run: false,
            message: format!("Updated '{}' successfully{}.", package_id, reboot_note),
            details: log,
        };
    }

    // Check user-scope-from-Admin FIRST (before generic "administrator" check!)
    let is_user_scope_from_admin = joined_lower.contains("not permitted from an administrator context")
        || joined_lower.contains("packages installed within the user scope");

    let is_installer_busy = matches!(code, 1618 | -2147023278 | -1978334974)
        || joined_lower.contains("another installation is already in progress")
        || joined_lower.contains("another program is being installed")
        || joined_lower.contains("installer is already running");

    let reason = if is_user_scope_from_admin {
        "Installed in User scope — winget blocks upgrading it from an Admin window. Relaunch CleanSweep normally (non-Admin) to update.".into()
    } else if is_installer_busy {
        "Another Windows Installer is currently running (queued for retry).".into()
    } else {
        match code {
            -1978334956 => "Publisher blocks winget upgrade (0x8A150114) — use the app's own built-in updater.".into(),
            -1978335189 => "No applicable update found (already up to date or managed separately).".into(),
            -1978335146 => "Administrator privileges required — click 'Run as Admin' in the top bar and retry.".into(),
            -1978335166 | -1978335164 => "Application is currently running — close it first and retry.".into(),
            -1978335215 => "No matching silent installer — uncheck 'Silent Install' and retry interactively.".into(),
            -1978335212 => "Package ID not found in winget source.".into(),
            _ => {
                if joined_lower.contains("administrator") || joined_lower.contains("elevation") {
                    "Administrator privileges required — click 'Run as Admin' in the top bar.".into()
                } else if joined_lower.contains("running") || joined_lower.contains("in use") {
                    "Application is currently open — close it and retry.".into()
                } else if let Some(last) = log.last() {
                    format!("Update failed (code 0x{:X}): {}", code as u32, last)
                } else {
                    format!("winget exited with code 0x{:X}", code as u32)
                }
            }
        }
    };

    emit_cb(SoftwareUpdateProgress {
        package_id: pkg_id_owned,
        stage: "error".into(),
        line: reason.clone(),
        percent: None,
    });

    ActionResult {
        success: false,
        dry_run: false,
        message: format!("{}: {}", package_id, reason),
        details: log,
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
            let verb = if enable { "Enable-ScheduledTask" } else { "Disable-ScheduledTask" };
            let safe_name = entry.program.replace('\'', "''");
            let safe_path = entry.location.replace('\'', "''");
            let script = format!(
                "{} -TaskName '{}' -TaskPath '{}' | Out-Null",
                verb, safe_name, safe_path
            );
            match run_powershell(&script) {
                Ok(_) => ActionResult {
                    success: true,
                    dry_run: false,
                    message: format!(
                        "{} scheduled task '{}'.",
                        if enable { "Enabled" } else { "Disabled" },
                        entry.program
                    ),
                    details: vec![],
                },
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: format!("Failed (Run as Administrator): {}", e),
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
            // 3 = SERVICE_DEMAND_START (Manual), 4 = SERVICE_DISABLED
            let start_type = if enable { 3 } else { 4 };
            let mode = if enable { "Manual" } else { "Disabled" };
            match configure_windows_service(&entry.raw_identifier, Some(start_type), false, false) {
                Ok(_) => ActionResult {
                    success: true,
                    dry_run: false,
                    message: format!("Set service '{}' startup to {}.", entry.program, mode),
                    details: vec![],
                },
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: e,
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
            let safe_name = entry.program.replace('\'', "''");
            let safe_path = entry.location.replace('\'', "''");
            let script = format!(
                "Unregister-ScheduledTask -TaskName '{}' -TaskPath '{}' -Confirm:$false",
                safe_name, safe_path
            );
            match run_powershell(&script) {
                Ok(_) => ActionResult {
                    success: true,
                    dry_run: false,
                    message: format!("Deleted scheduled task '{}'.", entry.program),
                    details: vec![],
                },
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: e,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_winget_list_updates_parses_cleanly() {
        let items = list_software_updates().expect("winget should run");
        for item in &items {
            assert!(!item.id.is_empty(), "ID must not be empty");
            assert!(!item.id.contains(' '), "ID '{}' must not contain spaces", item.id);
            assert!(!item.available_version.is_empty(), "Available version must not be empty");
        }
        println!("Parsed {} winget updates cleanly (sample: {:?})", items.len(), items.first());
    }
}
