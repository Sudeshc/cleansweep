use crate::models::{
    AppSettings, CleanRuleDefinition, CleanRuleScanResult, CleanSummary, CookieDomainInfo,
};
use crate::secure_delete::{delete_file_with_mode, is_excluded};
use crate::system_info::detect_running_browsers;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use walkdir::WalkDir;
use winreg::enums::*;
use winreg::RegKey;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn get_clean_rules() -> Vec<CleanRuleDefinition> {
    vec![
        // ================= WINDOWS TAB =================
        // Microsoft Edge / IE
        rule("win_ie_cache", "windows", "Internet Explorer / Legacy", "Temporary Internet Files", "Cached web files from IE/WinINet", true, false, None),
        rule("win_ie_history", "windows", "Internet Explorer / Legacy", "History", "Legacy Windows URL history cache", true, false, None),
        rule("win_ie_cookies", "windows", "Internet Explorer / Legacy", "Cookies", "WinINet cookies (respects Cookies to Keep)", true, false, None),
        rule("win_ie_typed_urls", "windows", "Internet Explorer / Legacy", "Recently Typed URLs", "Clears TypedURLs registry history", false, false, None),

        // Windows Explorer
        rule("win_exp_recent", "windows", "Windows Explorer", "Recent Documents", "Recent file shortcuts in %APPDATA%\\Microsoft\\Windows\\Recent", true, false, None),
        rule("win_exp_run_mru", "windows", "Windows Explorer", "Run (in Start Menu)", "Clears Win+R RunMRU command history", true, false, None),
        rule("win_exp_other_mru", "windows", "Windows Explorer", "Other Explorer MRUs", "Clears TypedPaths & WordWheelQuery search history", true, false, None),
        rule("win_exp_thumbnails", "windows", "Windows Explorer", "Thumbnail Cache", "Clears Explorer thumbcache_*.db and iconcache_*.db files", true, false, None),
        rule("win_exp_jumplists", "windows", "Windows Explorer", "Taskbar Jump Lists", "Clears Automatic & Custom Destinations jump lists", false, false, None),

        // System
        rule("win_sys_recycle", "windows", "System", "Empty Recycle Bin", "Empties Recycle Bin across all local drives", true, false, None),
        rule("win_sys_temp", "windows", "System", "Temporary Files", "Clears user %TEMP% and C:\\Windows\\Temp", true, false, None),
        rule("win_sys_clipboard", "windows", "System", "Clipboard", "Clears current Windows clipboard content", true, false, None),
        rule("win_sys_dumps", "windows", "System", "Memory Dumps", "Removes Windows BSOD minidumps and crash dumps", true, true, None),
        rule("win_sys_chkdsk", "windows", "System", "Chkdsk File Fragments", "Removes FOUND.000 / *.chk fragments on system drive", true, true, None),
        rule("win_sys_logs", "windows", "System", "Windows Log Files", "Clears Windows CBS, DISM, Setup, and Panter logs", true, true, None),
        rule("win_sys_wer", "windows", "System", "Windows Error Reporting", "Clears WER crash reports and archive queues", true, false, None),
        rule("win_sys_dns", "windows", "System", "DNS Cache", "Flushes local Windows DNS resolver cache", false, false, None),
        rule("win_sys_fontcache", "windows", "System", "Font Cache", "Clears cached Windows font data", false, true, None),

        // Advanced
        rule("win_adv_eventlogs", "windows", "Advanced", "Windows Event Logs", "Clears Application, System, and Setup Event Logs", false, true, Some("Clears diagnostic Windows Event Viewer logs.".into())),
        rule("win_adv_prefetch", "windows", "Advanced", "Old Prefetch Data", "Removes stale prefetch files older than 14 days", false, true, Some("Only removes prefetch entries unused for 14+ days.".into())),
        rule("win_adv_winupdate", "windows", "Advanced", "Windows Update Cache", "Clears downloaded Windows Update packages in SoftwareDistribution\\Download", false, true, Some("Requires Administrator privileges.".into())),
        rule("win_adv_tray", "windows", "Advanced", "Tray Notifications Cache", "Resets stale system tray icon notification history", false, false, None),
        rule("win_adv_userassist", "windows", "Advanced", "User Assist History", "Clears Explorer program launch frequency telemetry", false, false, None),
        rule("win_adv_custom", "windows", "Advanced", "Custom Files and Folders", "Cleans custom paths added under Options > Include", true, false, None),

        // ================= APPLICATIONS TAB =================
        // Microsoft Edge (Chromium)
        rule("app_edge_cache", "applications", "Microsoft Edge", "Internet Cache", "Edge disk cache, Code Cache, and GPUCache", true, false, None),
        rule("app_edge_history", "applications", "Microsoft Edge", "Internet History", "Edge browsing history database", true, false, None),
        rule("app_edge_cookies", "applications", "Microsoft Edge", "Cookies", "Edge cookies (preserves Cookies to Keep)", true, false, None),
        rule("app_edge_downloads", "applications", "Microsoft Edge", "Download History", "Edge download list history", true, false, None),
        rule("app_edge_session", "applications", "Microsoft Edge", "Session", "Edge open tabs and session restore files", false, false, None),
        rule("app_edge_compact", "applications", "Microsoft Edge", "Compact Databases", "Runs SQLite VACUUM on Edge databases to reclaim space", false, false, None),

        // Google Chrome
        rule("app_chrome_cache", "applications", "Google Chrome", "Internet Cache", "Chrome disk cache, Code Cache, and GPUCache", true, false, None),
        rule("app_chrome_history", "applications", "Google Chrome", "Internet History", "Chrome browsing history database", true, false, None),
        rule("app_chrome_cookies", "applications", "Google Chrome", "Cookies", "Chrome cookies (preserves Cookies to Keep)", true, false, None),
        rule("app_chrome_downloads", "applications", "Google Chrome", "Download History", "Chrome download list history", true, false, None),
        rule("app_chrome_session", "applications", "Google Chrome", "Session", "Chrome open tabs and session restore files", false, false, None),
        rule("app_chrome_compact", "applications", "Google Chrome", "Compact Databases", "Runs SQLite VACUUM on Chrome databases", false, false, None),

        // Mozilla Firefox
        rule("app_ff_cache", "applications", "Mozilla Firefox", "Internet Cache", "Firefox cache2, startupCache, and shader-cache", true, false, None),
        rule("app_ff_history", "applications", "Mozilla Firefox", "Internet History", "Clears Firefox visited URLs (places.sqlite)", true, false, None),
        rule("app_ff_cookies", "applications", "Mozilla Firefox", "Cookies", "Firefox cookies (preserves Cookies to Keep)", true, false, None),
        rule("app_ff_session", "applications", "Mozilla Firefox", "Session", "Firefox sessionstore backup files", false, false, None),
        rule("app_ff_compact", "applications", "Mozilla Firefox", "Compact Databases", "Runs SQLite VACUUM on Firefox profiles", false, false, None),

        // Brave / Opera / Vivaldi
        rule("app_brave_cache", "applications", "Brave Browser", "Internet Cache", "Brave cache, Code Cache, and GPUCache", true, false, None),
        rule("app_brave_cookies", "applications", "Brave Browser", "Cookies", "Brave cookies (preserves Cookies to Keep)", true, false, None),
        rule("app_opera_cache", "applications", "Opera / Vivaldi", "Internet Cache", "Opera & Vivaldi browser caches", true, false, None),

        // Windows Store & Productivity Apps
        rule("app_store_cache", "applications", "Windows Store & Apps", "Microsoft Store Cache", "Clears Store LocalCache and temp packages", true, false, None),
        rule("app_teams_cache", "applications", "Windows Store & Apps", "Microsoft Teams Cache", "Clears Teams Cache, GPUCache, Code Cache", true, false, None),
        rule("app_discord_cache", "applications", "Windows Store & Apps", "Discord Cache", "Clears Discord Cache, Code Cache, GPUCache", true, false, None),
        rule("app_vscode_cache", "applications", "Developer & Utilities", "VS Code Cache", "Clears VS Code CachedData, Cache, and logs", false, false, None),
        rule("app_dev_caches", "applications", "Developer & Utilities", "Package Manager Caches", "Clears npm, pip, and NuGet http-cache directories", false, false, None),

        // Multimedia & GPU
        rule("app_gpu_shaders", "applications", "Multimedia & Graphics", "DirectX & GPU Shader Cache", "Clears D3DSCache, NVIDIA DXCache/GLCache, AMD DxCache", true, false, None),
        rule("app_steam_cache", "applications", "Multimedia & Graphics", "Steam Browser & Download Cache", "Clears Steam htmlcache and appcache temp files", false, false, None),
        rule("app_spotify_cache", "applications", "Multimedia & Graphics", "Spotify Data Cache", "Clears Spotify temporary streaming cache", false, false, None),
    ]
}

fn rule(
    id: &str,
    tab: &str,
    category: &str,
    name: &str,
    description: &str,
    default_checked: bool,
    requires_admin: bool,
    warning: Option<String>,
) -> CleanRuleDefinition {
    CleanRuleDefinition {
        id: id.into(),
        tab: tab.into(),
        category: category.into(),
        name: name.into(),
        description: description.into(),
        default_checked,
        requires_admin,
        warning,
    }
}

fn local_app_data() -> PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| dirs::data_local_dir().unwrap_or_default())
}

fn roaming_app_data() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| dirs::config_dir().unwrap_or_default())
}

fn program_data() -> PathBuf {
    std::env::var("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("C:\\ProgramData"))
}

fn windows_dir() -> PathBuf {
    std::env::var("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("C:\\Windows"))
}

fn chromium_profiles(user_data_dir: &Path) -> Vec<PathBuf> {
    let mut profiles = Vec::new();
    if !user_data_dir.exists() {
        return profiles;
    }
    let default_p = user_data_dir.join("Default");
    if default_p.is_dir() {
        profiles.push(default_p);
    }
    if let Ok(entries) = fs::read_dir(user_data_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("Profile ") && entry.path().is_dir() {
                profiles.push(entry.path());
            }
        }
    }
    profiles
}

fn firefox_profiles() -> Vec<PathBuf> {
    let mut profiles = Vec::new();
    let roaming_p = roaming_app_data().join("Mozilla\\Firefox\\Profiles");
    if let Ok(entries) = fs::read_dir(&roaming_p) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                profiles.push(e.path());
            }
        }
    }
    profiles
}

fn firefox_local_profiles() -> Vec<PathBuf> {
    let mut profiles = Vec::new();
    let local_p = local_app_data().join("Mozilla\\Firefox\\Profiles");
    if let Ok(entries) = fs::read_dir(&local_p) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                profiles.push(e.path());
            }
        }
    }
    profiles
}

#[cfg(windows)]
fn query_recycle_bin() -> (u64, u64) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    unsafe {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            i64Size: 0,
            i64NumItems: 0,
        };
        if SHQueryRecycleBinW(PCWSTR::null(), &mut info).is_ok() {
            (info.i64NumItems.max(0) as u64, info.i64Size.max(0) as u64)
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
fn query_recycle_bin() -> (u64, u64) {
    (0, 0)
}

#[cfg(windows)]
fn empty_recycle_bin(dry_run: bool) -> Result<(), String> {
    if dry_run {
        return Ok(());
    }
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };
    unsafe {
        let _ = SHEmptyRecycleBinW(
            HWND::default(),
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        );
    }
    Ok(())
}

#[cfg(not(windows))]
fn empty_recycle_bin(_dry_run: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn clear_clipboard(dry_run: bool) -> bool {
    if dry_run {
        return true;
    }
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
    unsafe {
        if OpenClipboard(HWND::default()).is_ok() {
            let _ = EmptyClipboard();
            let _ = CloseClipboard();
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
fn clear_clipboard(_dry_run: bool) -> bool {
    false
}

fn collect_files_in_dir(
    dir: &Path,
    recursive: bool,
    ext_filter: Option<&[&str]>,
    min_age_days: Option<u64>,
    settings: &AppSettings,
) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    if !dir.exists() {
        return out;
    }
    let now = std::time::SystemTime::now();
    let walker = if recursive {
        WalkDir::new(dir)
    } else {
        WalkDir::new(dir).max_depth(1)
    };
    for entry in walker.into_iter().flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if is_excluded(path, &settings.exclude_paths) {
            continue;
        }
        if let Some(exts) = ext_filter {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !exts.iter().any(|allowed| *allowed == ext) {
                continue;
            }
        }
        if let Ok(meta) = entry.metadata() {
            if let Some(days) = min_age_days {
                if let Ok(modified) = meta.modified() {
                    if let Ok(age) = now.duration_since(modified) {
                        if age.as_secs() < days * 86400 {
                            continue;
                        }
                    }
                }
            }
            out.push((path.to_path_buf(), meta.len()));
        }
    }
    out
}

fn target_files_for_rule(rule_id: &str, settings: &AppSettings) -> Vec<(PathBuf, u64)> {
    let local = local_app_data();
    let roaming = roaming_app_data();
    let prog = program_data();
    let win = windows_dir();
    let mut files = Vec::new();

    match rule_id {
        "win_ie_cache" => {
            files.extend(collect_files_in_dir(
                &local.join("Microsoft\\Windows\\INetCache"),
                true,
                None,
                None,
                settings,
            ));
        }
        "win_ie_history" => {
            files.extend(collect_files_in_dir(
                &local.join("Microsoft\\Windows\\History"),
                true,
                None,
                None,
                settings,
            ));
        }
        "win_ie_cookies" => {
            files.extend(collect_files_in_dir(
                &local.join("Microsoft\\Windows\\INetCookies"),
                true,
                None,
                None,
                settings,
            ));
        }
        "win_exp_recent" => {
            files.extend(collect_files_in_dir(
                &roaming.join("Microsoft\\Windows\\Recent"),
                false,
                Some(&["lnk"]),
                None,
                settings,
            ));
        }
        "win_exp_thumbnails" => {
            let exp_dir = local.join("Microsoft\\Windows\\Explorer");
            for (p, sz) in collect_files_in_dir(&exp_dir, false, Some(&["db"]), None, settings) {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if name.starts_with("thumbcache_") || name.starts_with("iconcache_") {
                    files.push((p, sz));
                }
            }
        }
        "win_exp_jumplists" => {
            files.extend(collect_files_in_dir(
                &roaming.join("Microsoft\\Windows\\Recent\\AutomaticDestinations"),
                false,
                None,
                None,
                settings,
            ));
            files.extend(collect_files_in_dir(
                &roaming.join("Microsoft\\Windows\\Recent\\CustomDestinations"),
                false,
                None,
                None,
                settings,
            ));
        }
        "win_sys_temp" => {
            if let Ok(temp) = std::env::var("TEMP") {
                files.extend(collect_files_in_dir(
                    Path::new(&temp),
                    true,
                    None,
                    None,
                    settings,
                ));
            }
            files.extend(collect_files_in_dir(
                &win.join("Temp"),
                true,
                None,
                None,
                settings,
            ));
        }
        "win_sys_dumps" => {
            files.extend(collect_files_in_dir(
                &win.join("Minidump"),
                true,
                Some(&["dmp"]),
                None,
                settings,
            ));
            files.extend(collect_files_in_dir(
                &local.join("CrashDumps"),
                true,
                Some(&["dmp"]),
                None,
                settings,
            ));
            let mem_dmp = win.join("MEMORY.DMP");
            if let Ok(m) = fs::metadata(&mem_dmp) {
                files.push((mem_dmp, m.len()));
            }
        }
        "win_sys_chkdsk" => {
            let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
            let root = PathBuf::from(format!("{}\\", sys_drive));
            if let Ok(entries) = fs::read_dir(&root) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_uppercase();
                    if name.starts_with("FOUND.") && e.path().is_dir() {
                        files.extend(collect_files_in_dir(
                            &e.path(),
                            true,
                            Some(&["chk"]),
                            None,
                            settings,
                        ));
                    }
                }
            }
        }
        "win_sys_logs" => {
            for sub in ["Logs\\CBS", "Logs\\DISM", "Logs\\WindowsUpdate", "Panther"] {
                files.extend(collect_files_in_dir(
                    &win.join(sub),
                    true,
                    Some(&["log", "etl", "cab"]),
                    None,
                    settings,
                ));
            }
        }
        "win_sys_wer" => {
            files.extend(collect_files_in_dir(
                &prog.join("Microsoft\\Windows\\WER\\ReportQueue"),
                true,
                None,
                None,
                settings,
            ));
            files.extend(collect_files_in_dir(
                &prog.join("Microsoft\\Windows\\WER\\ReportArchive"),
                true,
                None,
                None,
                settings,
            ));
            files.extend(collect_files_in_dir(
                &local.join("Microsoft\\Windows\\WER"),
                true,
                None,
                None,
                settings,
            ));
        }
        "win_sys_fontcache" => {
            files.extend(collect_files_in_dir(
                &win.join("ServiceProfiles\\LocalService\\AppData\\Local\\FontCache"),
                true,
                Some(&["dat"]),
                None,
                settings,
            ));
        }
        "win_adv_prefetch" => {
            files.extend(collect_files_in_dir(
                &win.join("Prefetch"),
                false,
                Some(&["pf"]),
                Some(14),
                settings,
            ));
        }
        "win_adv_winupdate" => {
            files.extend(collect_files_in_dir(
                &win.join("SoftwareDistribution\\Download"),
                true,
                None,
                None,
                settings,
            ));
        }
        "win_adv_custom" => {
            for inc in &settings.include_paths {
                if inc.kind == "registry" {
                    continue;
                }
                let p = PathBuf::from(&inc.path);
                if p.is_file() {
                    if let Ok(m) = fs::metadata(&p) {
                        if !is_excluded(&p, &settings.exclude_paths) {
                            files.push((p, m.len()));
                        }
                    }
                } else if p.is_dir() {
                    files.extend(collect_files_in_dir(&p, inc.recursive, None, None, settings));
                }
            }
        }
        "app_edge_cache" => {
            let base = local.join("Microsoft\\Edge\\User Data");
            for p in chromium_profiles(&base) {
                for sub in ["Cache\\Cache_Data", "Code Cache", "GPUCache", "Service Worker\\CacheStorage"] {
                    files.extend(collect_files_in_dir(&p.join(sub), true, None, None, settings));
                }
            }
        }
        "app_edge_session" => {
            let base = local.join("Microsoft\\Edge\\User Data");
            for p in chromium_profiles(&base) {
                files.extend(collect_files_in_dir(&p.join("Sessions"), true, None, None, settings));
            }
        }
        "app_chrome_cache" => {
            let base = local.join("Google\\Chrome\\User Data");
            for p in chromium_profiles(&base) {
                for sub in ["Cache\\Cache_Data", "Code Cache", "GPUCache", "Service Worker\\CacheStorage"] {
                    files.extend(collect_files_in_dir(&p.join(sub), true, None, None, settings));
                }
            }
        }
        "app_chrome_session" => {
            let base = local.join("Google\\Chrome\\User Data");
            for p in chromium_profiles(&base) {
                files.extend(collect_files_in_dir(&p.join("Sessions"), true, None, None, settings));
            }
        }
        "app_ff_cache" => {
            for p in firefox_local_profiles() {
                for sub in ["cache2", "startupCache", "jumpListCache", "thumbnails"] {
                    files.extend(collect_files_in_dir(&p.join(sub), true, None, None, settings));
                }
            }
        }
        "app_ff_session" => {
            for p in firefox_profiles() {
                files.extend(collect_files_in_dir(
                    &p.join("sessionstore-backups"),
                    true,
                    None,
                    None,
                    settings,
                ));
                let ss = p.join("sessionstore.jsonlz4");
                if let Ok(m) = fs::metadata(&ss) {
                    files.push((ss, m.len()));
                }
            }
        }
        "app_brave_cache" => {
            let base = local.join("BraveSoftware\\Brave-Browser\\User Data");
            for p in chromium_profiles(&base) {
                for sub in ["Cache\\Cache_Data", "Code Cache", "GPUCache"] {
                    files.extend(collect_files_in_dir(&p.join(sub), true, None, None, settings));
                }
            }
        }
        "app_opera_cache" => {
            for base in [
                local.join("Opera Software\\Opera Stable"),
                local.join("Opera Software\\Opera GX Stable"),
                local.join("Vivaldi\\User Data\\Default"),
            ] {
                for sub in ["Cache\\Cache_Data", "Code Cache", "GPUCache"] {
                    files.extend(collect_files_in_dir(&base.join(sub), true, None, None, settings));
                }
            }
        }
        "app_store_cache" => {
            let pkg = local.join("Packages\\Microsoft.WindowsStore_8wekyb3d8bbwe\\LocalCache");
            files.extend(collect_files_in_dir(&pkg, true, None, None, settings));
        }
        "app_teams_cache" => {
            for base in [
                roaming.join("Microsoft\\Teams"),
                local.join("Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams"),
            ] {
                for sub in ["Cache", "Code Cache", "GPUCache", "Service Worker\\CacheStorage"] {
                    files.extend(collect_files_in_dir(&base.join(sub), true, None, None, settings));
                }
            }
        }
        "app_discord_cache" => {
            let base = roaming.join("discord");
            for sub in ["Cache\\Cache_Data", "Code Cache", "GPUCache"] {
                files.extend(collect_files_in_dir(&base.join(sub), true, None, None, settings));
            }
        }
        "app_vscode_cache" => {
            let base = roaming.join("Code");
            for sub in ["Cache\\Cache_Data", "CachedData", "Code Cache", "GPUCache", "logs"] {
                files.extend(collect_files_in_dir(&base.join(sub), true, None, None, settings));
            }
        }
        "app_dev_caches" => {
            files.extend(collect_files_in_dir(&local.join("npm-cache"), true, None, None, settings));
            files.extend(collect_files_in_dir(&local.join("pip\\Cache"), true, None, None, settings));
            files.extend(collect_files_in_dir(&local.join("NuGet\\v3-cache"), true, None, None, settings));
        }
        "app_gpu_shaders" => {
            files.extend(collect_files_in_dir(&local.join("D3DSCache"), true, None, None, settings));
            files.extend(collect_files_in_dir(&local.join("NVIDIA\\DXCache"), true, None, None, settings));
            files.extend(collect_files_in_dir(&local.join("NVIDIA\\GLCache"), true, None, None, settings));
            files.extend(collect_files_in_dir(&local.join("AMD\\DxCache"), true, None, None, settings));
        }
        "app_steam_cache" => {
            files.extend(collect_files_in_dir(&local.join("Steam\\htmlcache"), true, None, None, settings));
        }
        "app_spotify_cache" => {
            files.extend(collect_files_in_dir(&local.join("Spotify\\Data"), true, None, None, settings));
            files.extend(collect_files_in_dir(&local.join("Spotify\\Storage"), true, None, None, settings));
        }
        _ => {}
    }

    files
}

fn chromium_user_data_for_rule(rule_id: &str) -> Option<PathBuf> {
    let local = local_app_data();
    if rule_id.starts_with("app_edge_") {
        Some(local.join("Microsoft\\Edge\\User Data"))
    } else if rule_id.starts_with("app_chrome_") {
        Some(local.join("Google\\Chrome\\User Data"))
    } else if rule_id.starts_with("app_brave_") {
        Some(local.join("BraveSoftware\\Brave-Browser\\User Data"))
    } else {
        None
    }
}

fn is_domain_kept(host: &str, keep_list: &[String]) -> bool {
    let clean = host.trim_start_matches('.').to_lowercase();
    for keep in keep_list {
        let k = keep.trim().trim_start_matches('.').to_lowercase();
        if k.is_empty() {
            continue;
        }
        if clean == k || clean.ends_with(&format!(".{}", k)) {
            return true;
        }
    }
    false
}

fn handle_sqlite_browser_rule(
    rule_id: &str,
    execute: bool,
    settings: &AppSettings,
) -> (u64, u64, u64, Vec<String>, Option<String>) {
    let mut count = 0u64;
    let mut bytes = 0u64;
    let mut skipped = 0u64;
    let mut samples = Vec::new();
    let mut note = None;

    // Chromium History / Downloads / Cookies / Compact
    if let Some(base) = chromium_user_data_for_rule(rule_id) {
        for profile in chromium_profiles(&base) {
            if rule_id.ends_with("_history") || rule_id.ends_with("_downloads") {
                let db_path = profile.join("History");
                if db_path.exists() {
                    if let Ok(conn) = Connection::open(&db_path) {
                        let table = if rule_id.ends_with("_history") { "urls" } else { "downloads" };
                        let row_cnt: i64 = conn
                            .query_row(&format!("SELECT COUNT(*) FROM {}", table), [], |r| r.get(0))
                            .unwrap_or(0);
                        if row_cnt > 0 {
                            count += row_cnt as u64;
                            bytes += (row_cnt as u64) * 256;
                            samples.push(format!("{} ({} entries)", db_path.display(), row_cnt));
                            if execute && !settings.dry_run {
                                let res = if rule_id.ends_with("_history") {
                                    conn.execute_batch("DELETE FROM visits; DELETE FROM urls;")
                                } else {
                                    conn.execute_batch("DELETE FROM downloads; DELETE FROM downloads_url_chains;")
                                };
                                if res.is_err() {
                                    skipped += 1;
                                    note = Some("Close browser to clean locked SQLite database".into());
                                }
                            }
                        }
                    } else {
                        skipped += 1;
                        note = Some("Database locked (browser running)".into());
                    }
                }
            } else if rule_id.ends_with("_cookies") {
                for rel in ["Network\\Cookies", "Cookies"] {
                    let db_path = profile.join(rel);
                    if !db_path.exists() {
                        continue;
                    }
                    if let Ok(conn) = Connection::open(&db_path) {
                        let mut domains_to_delete = Vec::new();
                        if let Ok(mut stmt) = conn.prepare("SELECT host_key, COUNT(*) FROM cookies GROUP BY host_key") {
                            if let Ok(rows) = stmt.query_map([], |r| {
                                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                            }) {
                                for r in rows.flatten() {
                                    if !is_domain_kept(&r.0, &settings.cookies_to_keep) {
                                        count += r.1 as u64;
                                        bytes += (r.1 as u64) * 512;
                                        domains_to_delete.push(r.0);
                                    }
                                }
                            }
                        }
                        if !domains_to_delete.is_empty() {
                            samples.push(format!("{} ({} deletable cookie domains)", db_path.display(), domains_to_delete.len()));
                            if execute && !settings.dry_run {
                                for host in &domains_to_delete {
                                    if conn.execute("DELETE FROM cookies WHERE host_key = ?1", [host]).is_err() {
                                        skipped += 1;
                                        note = Some("Close browser to clear active cookies".into());
                                        break;
                                    }
                                }
                            }
                        }
                    } else {
                        skipped += 1;
                        note = Some("Cookies database locked (browser running)".into());
                    }
                }
            } else if rule_id.ends_with("_compact") {
                for rel in ["History", "Web Data", "Favicons", "Top Sites"] {
                    let db_path = profile.join(rel);
                    if let Ok(meta) = fs::metadata(&db_path) {
                        let before = meta.len();
                        if before > 64 * 1024 {
                            count += 1;
                            if execute && !settings.dry_run {
                                if let Ok(conn) = Connection::open(&db_path) {
                                    let _ = conn.execute_batch("VACUUM;");
                                    if let Ok(after_meta) = fs::metadata(&db_path) {
                                        bytes += before.saturating_sub(after_meta.len());
                                    }
                                } else {
                                    skipped += 1;
                                }
                            } else {
                                bytes += before / 10; // estimated reclaimable
                            }
                            samples.push(db_path.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
    }

    // Firefox SQLite rules
    if rule_id.starts_with("app_ff_") {
        for profile in firefox_profiles() {
            if rule_id == "app_ff_history" {
                let db_path = profile.join("places.sqlite");
                if let Ok(conn) = Connection::open(&db_path) {
                    let row_cnt: i64 = conn
                        .query_row("SELECT COUNT(*) FROM moz_historyvisits", [], |r| r.get(0))
                        .unwrap_or(0);
                    if row_cnt > 0 {
                        count += row_cnt as u64;
                        bytes += (row_cnt as u64) * 256;
                        samples.push(format!("{} ({} visits)", db_path.display(), row_cnt));
                        if execute && !settings.dry_run {
                            if conn.execute_batch("DELETE FROM moz_historyvisits;").is_err() {
                                skipped += 1;
                                note = Some("Close Firefox to clear history".into());
                            }
                        }
                    }
                }
            } else if rule_id == "app_ff_cookies" {
                let db_path = profile.join("cookies.sqlite");
                if let Ok(conn) = Connection::open(&db_path) {
                    let mut hosts = Vec::new();
                    if let Ok(mut stmt) = conn.prepare("SELECT host, COUNT(*) FROM moz_cookies GROUP BY host") {
                        if let Ok(rows) = stmt.query_map([], |r| {
                            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                        }) {
                            for r in rows.flatten() {
                                if !is_domain_kept(&r.0, &settings.cookies_to_keep) {
                                    count += r.1 as u64;
                                    bytes += (r.1 as u64) * 512;
                                    hosts.push(r.0);
                                }
                            }
                        }
                    }
                    if !hosts.is_empty() {
                        samples.push(format!("{} ({} domains)", db_path.display(), hosts.len()));
                        if execute && !settings.dry_run {
                            for h in &hosts {
                                if conn.execute("DELETE FROM moz_cookies WHERE host = ?1", [h]).is_err() {
                                    skipped += 1;
                                    break;
                                }
                            }
                        }
                    }
                }
            } else if rule_id == "app_ff_compact" {
                for rel in ["places.sqlite", "cookies.sqlite", "favicons.sqlite"] {
                    let db_path = profile.join(rel);
                    if let Ok(meta) = fs::metadata(&db_path) {
                        let before = meta.len();
                        count += 1;
                        if execute && !settings.dry_run {
                            if let Ok(conn) = Connection::open(&db_path) {
                                let _ = conn.execute_batch("VACUUM;");
                                if let Ok(after) = fs::metadata(&db_path) {
                                    bytes += before.saturating_sub(after.len());
                                }
                            }
                        } else {
                            bytes += before / 10;
                        }
                        samples.push(db_path.to_string_lossy().to_string());
                    }
                }
            }
        }
    }

    (count, bytes, skipped, samples, note)
}

fn handle_special_rule(
    rule_id: &str,
    execute: bool,
    settings: &AppSettings,
) -> Option<(u64, u64, u64, Vec<String>, Option<String>)> {
    match rule_id {
        "win_sys_recycle" => {
            let (items, size) = query_recycle_bin();
            if execute && items > 0 {
                let _ = empty_recycle_bin(settings.dry_run);
            }
            Some((
                items,
                size,
                0,
                if items > 0 {
                    vec![format!("Recycle Bin ({} items)", items)]
                } else {
                    vec![]
                },
                None,
            ))
        }
        "win_sys_clipboard" => {
            if execute {
                clear_clipboard(settings.dry_run);
            }
            Some((1, 0, 0, vec!["Windows System Clipboard".into()], None))
        }
        "win_sys_dns" => {
            if execute && !settings.dry_run {
                let mut cmd = Command::new("ipconfig");
                cmd.arg("/flushdns");
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                let _ = cmd.output();
            }
            Some((1, 0, 0, vec!["Windows DNS Resolver Cache".into()], None))
        }
        "win_exp_run_mru" => {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let sub = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\RunMRU";
            let mut cnt = 0u64;
            if let Ok(k) = hkcu.open_subkey_with_flags(sub, KEY_READ | KEY_WRITE) {
                let names: Vec<String> = k.enum_values().flatten().map(|(n, _)| n).collect();
                cnt = names.len() as u64;
                if execute && !settings.dry_run {
                    for n in names {
                        let _ = k.delete_value(&n);
                    }
                }
            }
            Some((cnt, cnt * 128, 0, if cnt > 0 { vec![format!("HKCU\\{}", sub)] } else { vec![] }, None))
        }
        "win_exp_other_mru" => {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let keys = [
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\TypedPaths",
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\WordWheelQuery",
            ];
            let mut cnt = 0u64;
            let mut samples = Vec::new();
            for sub in keys {
                if let Ok(k) = hkcu.open_subkey_with_flags(sub, KEY_READ | KEY_WRITE) {
                    let names: Vec<String> = k.enum_values().flatten().map(|(n, _)| n).collect();
                    if !names.is_empty() {
                        cnt += names.len() as u64;
                        samples.push(format!("HKCU\\{} ({} entries)", sub, names.len()));
                        if execute && !settings.dry_run {
                            for n in names {
                                let _ = k.delete_value(&n);
                            }
                        }
                    }
                }
            }
            Some((cnt, cnt * 128, 0, samples, None))
        }
        "win_ie_typed_urls" => {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let sub = "Software\\Microsoft\\Internet Explorer\\TypedURLs";
            let mut cnt = 0u64;
            if let Ok(k) = hkcu.open_subkey_with_flags(sub, KEY_READ | KEY_WRITE) {
                let names: Vec<String> = k.enum_values().flatten().map(|(n, _)| n).collect();
                cnt = names.len() as u64;
                if execute && !settings.dry_run {
                    for n in names {
                        let _ = k.delete_value(&n);
                    }
                }
            }
            Some((cnt, cnt * 128, 0, if cnt > 0 { vec![format!("HKCU\\{}", sub)] } else { vec![] }, None))
        }
        "win_adv_tray" => {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let sub = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\TrayNotify";
            let mut cnt = 0u64;
            if let Ok(k) = hkcu.open_subkey_with_flags(sub, KEY_READ | KEY_WRITE) {
                for val in ["IconStreams", "PastIconsStream"] {
                    if k.get_raw_value(val).is_ok() {
                        cnt += 1;
                        if execute && !settings.dry_run {
                            let _ = k.delete_value(val);
                        }
                    }
                }
            }
            Some((cnt, cnt * 4096, 0, if cnt > 0 { vec![format!("HKCU\\{}", sub)] } else { vec![] }, None))
        }
        "win_adv_userassist" => {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let base = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist";
            let mut cnt = 0u64;
            if let Ok(k) = hkcu.open_subkey(base) {
                for guid in k.enum_keys().flatten() {
                    let count_path = format!("{}\\{}\\Count", base, guid);
                    if let Ok(ck) = hkcu.open_subkey_with_flags(&count_path, KEY_READ | KEY_WRITE) {
                        let names: Vec<String> = ck.enum_values().flatten().map(|(n, _)| n).collect();
                        cnt += names.len() as u64;
                        if execute && !settings.dry_run {
                            for n in names {
                                let _ = ck.delete_value(&n);
                            }
                        }
                    }
                }
            }
            Some((cnt, cnt * 128, 0, if cnt > 0 { vec!["Explorer UserAssist Telemetry".into()] } else { vec![] }, None))
        }
        "win_adv_eventlogs" => {
            let logs = ["Application", "System", "Setup"];
            let mut skipped = 0u64;
            if execute && !settings.dry_run {
                #[cfg(windows)]
                {
                    use std::ffi::OsStr;
                    use std::os::windows::ffi::OsStrExt;
                    use windows::core::PCWSTR;
                    use windows::Win32::System::EventLog::{
                        ClearEventLogW, CloseEventLog, OpenEventLogW,
                    };
                    for log in logs {
                        let log_w: Vec<u16> = OsStr::new(log).encode_wide().chain(Some(0)).collect();
                        unsafe {
                            if let Ok(handle) = OpenEventLogW(PCWSTR::null(), PCWSTR(log_w.as_ptr())) {
                                if ClearEventLogW(handle, PCWSTR::null()).is_err() {
                                    skipped += 1;
                                }
                                let _ = CloseEventLog(handle);
                            } else {
                                skipped += 1;
                            }
                        }
                    }
                }
            }
            Some((
                logs.len() as u64,
                0,
                skipped,
                logs.iter().map(|l| format!("Windows Event Log: {}", l)).collect(),
                if skipped > 0 {
                    Some("Run as Administrator to clear Windows Event Logs".into())
                } else {
                    None
                },
            ))
        }
        id if id.ends_with("_history")
            || id.ends_with("_downloads")
            || id.ends_with("_cookies")
            || id.ends_with("_compact") =>
        {
            if id.starts_with("app_") {
                Some(handle_sqlite_browser_rule(id, execute, settings))
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn run_custom_clean(
    rule_ids: &[String],
    execute: bool,
    settings: &AppSettings,
) -> CleanSummary {
    let start = Instant::now();
    let all_rules = get_clean_rules();
    let rule_map: HashMap<String, CleanRuleDefinition> =
        all_rules.into_iter().map(|r| (r.id.clone(), r)).collect();

    let running_browsers = detect_running_browsers();
    let mut results = Vec::new();
    let mut total_files = 0u64;
    let mut total_bytes = 0u64;
    let mut total_skipped = 0u64;

    for rule_id in rule_ids {
        let Some(def) = rule_map.get(rule_id) else {
            continue;
        };

        if let Some((cnt, sz, skip, samples, note)) = handle_special_rule(rule_id, execute, settings)
        {
            total_files += cnt;
            total_bytes += sz;
            total_skipped += skip;
            if cnt > 0 || sz > 0 || skip > 0 {
                results.push(CleanRuleScanResult {
                    rule_id: def.id.clone(),
                    category: def.category.clone(),
                    name: def.name.clone(),
                    file_count: cnt,
                    total_bytes: sz,
                    sample_files: samples.into_iter().take(15).collect(),
                    skipped_locked: skip,
                    notes: note,
                });
            }
            continue;
        }

        let files = target_files_for_rule(rule_id, settings);
        let mut r_files = 0u64;
        let mut r_bytes = 0u64;
        let mut r_skipped = 0u64;
        let mut samples = Vec::new();

        for (path, size) in files {
            if execute {
                match delete_file_with_mode(
                    &path,
                    &settings.secure_delete_mode,
                    settings.dry_run,
                    &settings.exclude_paths,
                ) {
                    Ok(freed) => {
                        r_files += 1;
                        r_bytes += freed;
                        if samples.len() < 15 {
                            samples.push(path.to_string_lossy().to_string());
                        }
                    }
                    Err(_) => {
                        r_skipped += 1;
                    }
                }
            } else {
                r_files += 1;
                r_bytes += size;
                if samples.len() < 15 {
                    samples.push(path.to_string_lossy().to_string());
                }
            }
        }

        total_files += r_files;
        total_bytes += r_bytes;
        total_skipped += r_skipped;

        if r_files > 0 || r_bytes > 0 || r_skipped > 0 {
            results.push(CleanRuleScanResult {
                rule_id: def.id.clone(),
                category: def.category.clone(),
                name: def.name.clone(),
                file_count: r_files,
                total_bytes: r_bytes,
                sample_files: samples,
                skipped_locked: r_skipped,
                notes: None,
            });
        }
    }

    CleanSummary {
        dry_run: !execute || settings.dry_run,
        total_files,
        total_bytes,
        skipped_locked: total_skipped,
        elapsed_ms: start.elapsed().as_millis() as u64,
        running_browsers,
        results,
    }
}

pub fn scan_browser_cookies() -> Vec<CookieDomainInfo> {
    let local = local_app_data();
    let mut map: HashMap<(String, String), u64> = HashMap::new();

    let chromium_sources = [
        ("Microsoft Edge", local.join("Microsoft\\Edge\\User Data")),
        ("Google Chrome", local.join("Google\\Chrome\\User Data")),
        ("Brave", local.join("BraveSoftware\\Brave-Browser\\User Data")),
    ];

    for (browser_name, base) in chromium_sources {
        for profile in chromium_profiles(&base) {
            for rel in ["Network\\Cookies", "Cookies"] {
                let db_path = profile.join(rel);
                if !db_path.exists() {
                    continue;
                }
                // Copy to temp file if locked so we can still read domains!
                let read_path = match fs::copy(&db_path, std::env::temp_dir().join("cs_cookies_tmp.db")) {
                    Ok(_) => std::env::temp_dir().join("cs_cookies_tmp.db"),
                    Err(_) => db_path.clone(),
                };
                if let Ok(conn) = Connection::open(&read_path) {
                    if let Ok(mut stmt) = conn.prepare("SELECT host_key, COUNT(*) FROM cookies GROUP BY host_key") {
                        if let Ok(rows) = stmt.query_map([], |r| {
                            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                        }) {
                            for (host, cnt) in rows.flatten() {
                                let clean = host.trim_start_matches('.').to_lowercase();
                                if !clean.is_empty() {
                                    *map.entry((clean, browser_name.to_string())).or_insert(0) += cnt as u64;
                                }
                            }
                        }
                    }
                }
                let _ = fs::remove_file(std::env::temp_dir().join("cs_cookies_tmp.db"));
            }
        }
    }

    for profile in firefox_profiles() {
        let db_path = profile.join("cookies.sqlite");
        if !db_path.exists() {
            continue;
        }
        let read_path = match fs::copy(&db_path, std::env::temp_dir().join("cs_ff_cookies_tmp.db")) {
            Ok(_) => std::env::temp_dir().join("cs_ff_cookies_tmp.db"),
            Err(_) => db_path.clone(),
        };
        if let Ok(conn) = Connection::open(&read_path) {
            if let Ok(mut stmt) = conn.prepare("SELECT host, COUNT(*) FROM moz_cookies GROUP BY host") {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                }) {
                    for (host, cnt) in rows.flatten() {
                        let clean = host.trim_start_matches('.').to_lowercase();
                        if !clean.is_empty() {
                            *map.entry((clean, "Mozilla Firefox".into())).or_insert(0) += cnt as u64;
                        }
                    }
                }
            }
        }
        let _ = fs::remove_file(std::env::temp_dir().join("cs_ff_cookies_tmp.db"));
    }

    let mut list: Vec<CookieDomainInfo> = map
        .into_iter()
        .map(|((domain, browser), count)| CookieDomainInfo {
            domain,
            browser,
            count,
        })
        .collect();
    list.sort_by(|a, b| a.domain.cmp(&b.domain));
    list
}

pub fn intelligent_cookie_domains() -> Vec<String> {
    let common: HashSet<&str> = [
        "google.com",
        "accounts.google.com",
        "mail.google.com",
        "microsoft.com",
        "live.com",
        "login.microsoftonline.com",
        "github.com",
        "outlook.com",
        "office.com",
        "amazon.com",
        "apple.com",
        "icloud.com",
        "paypal.com",
        "netflix.com",
        "youtube.com",
        "linkedin.com",
        "reddit.com",
        "discord.com",
        "spotify.com",
        "steampowered.com",
        "slack.com",
        "notion.so",
    ]
    .into_iter()
    .collect();

    let present = scan_browser_cookies();
    let mut matched = Vec::new();
    for c in present {
        if common.iter().any(|k| c.domain == *k || c.domain.ends_with(&format!(".{}", k))) {
            if !matched.contains(&c.domain) {
                matched.push(c.domain);
            }
        }
    }
    if matched.is_empty() {
        return vec![
            "google.com".into(),
            "microsoft.com".into(),
            "github.com".into(),
            "live.com".into(),
        ];
    }
    matched
}
