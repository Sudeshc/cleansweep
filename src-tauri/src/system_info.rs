use crate::models::{DriveInfo, SystemInfo};
use std::process::Command;
use sysinfo::{Disks, System};
use winreg::enums::*;
use winreg::RegKey;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

#[cfg(windows)]
pub fn shell_open(target: &str, params: Option<&str>) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let file: Vec<u16> = OsStr::new(target).encode_wide().chain(Some(0)).collect();
    let params_w: Option<Vec<u16>> = params.map(|p| OsStr::new(p).encode_wide().chain(Some(0)).collect());
    let params_ptr = params_w
        .as_ref()
        .map(|v| PCWSTR(v.as_ptr()))
        .unwrap_or(PCWSTR::null());

    unsafe {
        let res = ShellExecuteW(
            HWND::default(),
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            return Err(format!("Failed to launch '{}' (code {}).", target, res.0 as isize));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn shell_open(_target: &str, _params: Option<&str>) -> Result<(), String> {
    Err("Only supported on Windows".into())
}

#[cfg(windows)]
pub fn restart_as_admin() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let verb: Vec<u16> = OsStr::new("runas").encode_wide().chain(Some(0)).collect();
    let file: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();

    unsafe {
        let res = ShellExecuteW(
            HWND::default(),
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            return Err("UAC elevation was cancelled or failed.".into());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn restart_as_admin() -> Result<(), String> {
    Err("Only supported on Windows".into())
}

#[cfg(windows)]
pub fn configure_windows_service(
    service_name: &str,
    start_type: Option<u32>,
    stop: bool,
    start: bool,
) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Services::{
        ChangeServiceConfigW, CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW,
        StartServiceW, SC_MANAGER_CONNECT, SERVICE_CHANGE_CONFIG, SERVICE_CONTROL_STOP,
        SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_START, SERVICE_START_TYPE, SERVICE_STATUS,
        SERVICE_STOP,
    };

    let svc_w: Vec<u16> = OsStr::new(service_name).encode_wide().chain(Some(0)).collect();
    let mut access = 0u32;
    if start_type.is_some() {
        access |= SERVICE_CHANGE_CONFIG;
    }
    if stop {
        access |= SERVICE_STOP;
    }
    if start {
        access |= SERVICE_START;
    }

    unsafe {
        let scm = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT)
            .map_err(|e| format!("Cannot open Service Control Manager (Run as Administrator): {}", e))?;
        let svc = OpenServiceW(scm, PCWSTR(svc_w.as_ptr()), access);
        let svc = match svc {
            Ok(h) => h,
            Err(e) => {
                let _ = CloseServiceHandle(scm);
                return Err(format!("Cannot open service '{}' (Run as Administrator): {}", service_name, e));
            }
        };

        let mut err_msg: Option<String> = None;

        if stop {
            let mut status = SERVICE_STATUS::default();
            let _ = ControlService(svc, SERVICE_CONTROL_STOP, &mut status);
        }

        if let Some(st) = start_type {
            if let Err(e) = ChangeServiceConfigW(
                svc,
                windows::Win32::System::Services::ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                SERVICE_START_TYPE(st),
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                PCWSTR::null(),
                PCWSTR::null(),
                None,
                PCWSTR::null(),
                PCWSTR::null(),
                PCWSTR::null(),
                PCWSTR::null(),
            ) {
                err_msg = Some(format!("Failed to update service '{}' startup type: {}", service_name, e));
            }
        }

        if start && err_msg.is_none() {
            let _ = StartServiceW(svc, None);
        }

        let _ = CloseServiceHandle(svc);
        let _ = CloseServiceHandle(scm);

        if let Some(m) = err_msg {
            return Err(m);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn configure_windows_service(
    _service_name: &str,
    _start_type: Option<u32>,
    _stop: bool,
    _start: bool,
) -> Result<(), String> {
    Err("Only supported on Windows".into())
}

pub fn get_system_info() -> SystemInfo {
    let mut sys = System::new_all();
    sys.refresh_memory();
    sys.refresh_cpu_all();

    let (os_name, os_version, os_build) = read_windows_version();
    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "Unknown Processor".into());
    let cpu_cores = sys.cpus().len();
    let total_ram_bytes = sys.total_memory();
    let used_ram_bytes = sys.used_memory();
    let gpu_name = read_gpu_name();
    let computer_name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows-PC".into());
    let username = std::env::var("USERNAME").unwrap_or_else(|_| "User".into());
    let is_admin = is_elevated();

    let sys_drive = std::env::var("SystemDrive")
        .unwrap_or_else(|_| "C:".into())
        .to_uppercase();

    let disks = Disks::new_with_refreshed_list();
    let mut drives = Vec::new();
    for d in disks.list() {
        let mount = d.mount_point().to_string_lossy().to_string();
        let letter = mount.trim_end_matches('\\').to_uppercase();
        if letter.is_empty() {
            continue;
        }
        let drive_type = format!("{:?}", d.kind());
        drives.push(DriveInfo {
            is_system: letter == sys_drive,
            letter,
            label: {
                let name = d.name().to_string_lossy().to_string();
                if name.is_empty() {
                    "Local Disk".into()
                } else {
                    name
                }
            },
            file_system: d.file_system().to_string_lossy().to_string(),
            total_bytes: d.total_space(),
            free_bytes: d.available_space(),
            drive_type,
        });
    }
    drives.sort_by(|a, b| a.letter.cmp(&b.letter));

    SystemInfo {
        os_name,
        os_version,
        os_build,
        cpu_name,
        cpu_cores,
        total_ram_bytes,
        used_ram_bytes,
        gpu_name,
        computer_name,
        username,
        is_admin,
        drives,
    }
}

fn read_windows_version() -> (String, String, String) {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(key) = hklm.open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion") {
        let product: String = key.get_value("ProductName").unwrap_or_else(|_| "Windows 11".into());
        let display_ver: String = key.get_value("DisplayVersion").unwrap_or_else(|_| "24H2".into());
        let build_str: String = key.get_value("CurrentBuild").unwrap_or_else(|_| "22631".into());
        let ubr: u32 = key.get_value("UBR").unwrap_or(0);
        let build_num: u32 = build_str.parse().unwrap_or(0);

        let fixed_name = if build_num >= 22000 && product.contains("Windows 10") {
            product.replace("Windows 10", "Windows 11")
        } else {
            product
        };

        return (
            fixed_name,
            display_ver,
            format!("{}.{}", build_str, ubr),
        );
    }
    ("Windows 11".into(), "".into(), "".into())
}

fn read_gpu_name() -> String {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let base = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    if let Ok(class_key) = hklm.open_subkey(base) {
        for sub_name in class_key.enum_keys().flatten() {
            if sub_name.len() == 4 && sub_name.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(sub) = class_key.open_subkey(&sub_name) {
                    if let Ok(desc) = sub.get_value::<String, _>("DriverDesc") {
                        if !desc.trim().is_empty() {
                            return desc;
                        }
                    }
                }
            }
        }
    }
    "Standard Display Adapter".into()
}

pub fn open_in_explorer(path: &str) -> Result<(), String> {
    let p = std::path::Path::new(path);
    if p.is_file() {
        shell_open("explorer.exe", Some(&format!("/select,\"{}\"", path)))
    } else {
        shell_open("explorer.exe", Some(&format!("\"{}\"", path)))
    }
}

/// Runs standard Windows PowerShell cmdlets cleanly without bypassing execution policy.
pub fn run_powershell(script: &str) -> Result<String, String> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if out.status.success() {
        Ok(stdout)
    } else if !stdout.trim().is_empty() {
        Ok(stdout)
    } else {
        Err(if stderr.trim().is_empty() {
            format!("PowerShell exited with {}", out.status)
        } else {
            stderr.trim().to_string()
        })
    }
}

pub fn detect_running_browsers() -> Vec<String> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let targets = [
        ("msedge.exe", "Microsoft Edge"),
        ("chrome.exe", "Google Chrome"),
        ("firefox.exe", "Mozilla Firefox"),
        ("brave.exe", "Brave Browser"),
        ("opera.exe", "Opera"),
        ("vivaldi.exe", "Vivaldi"),
    ];
    let mut found = Vec::new();
    for (_pid, proc_info) in sys.processes() {
        let name = proc_info.name().to_string_lossy().to_lowercase();
        for (exe, label) in targets {
            if name == exe && !found.contains(&label.to_string()) {
                found.push(label.to_string());
            }
        }
    }
    found
}

/// Closes running browsers natively via sysinfo (no external taskkill subprocess).
pub fn close_browsers(browsers: &[String], dry_run: bool) -> Result<usize, String> {
    if dry_run {
        return Ok(0);
    }
    let map = [
        ("Microsoft Edge", "msedge.exe"),
        ("Google Chrome", "chrome.exe"),
        ("Mozilla Firefox", "firefox.exe"),
        ("Brave Browser", "brave.exe"),
        ("Opera", "opera.exe"),
        ("Vivaldi", "vivaldi.exe"),
    ];

    let mut target_exes = std::collections::HashSet::new();
    for b in browsers {
        for (label, exe) in map {
            if b.eq_ignore_ascii_case(label) || b.eq_ignore_ascii_case(exe) {
                target_exes.insert(exe);
            }
        }
    }

    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut closed_groups = std::collections::HashSet::new();
    for (_pid, process) in sys.processes() {
        let pname = process.name().to_string_lossy().to_lowercase();
        if target_exes.contains(pname.as_str()) {
            if process.kill() {
                closed_groups.insert(pname);
            }
        }
    }
    Ok(closed_groups.len())
}
