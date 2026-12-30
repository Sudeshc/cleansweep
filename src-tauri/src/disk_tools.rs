use crate::models::{
    ActionResult, DiskAnalysisResult, DiskCategoryStat, DiskFileEntry, DiskFolderStat,
    DriveWipeProgress, DuplicateFileItem, DuplicateGroup, DuplicateSearchOptions,
    DuplicateSearchResult, RestorePointItem,
};
use crate::secure_delete::{delete_file_with_mode, move_to_recycle_bin};
use crate::system_info::run_powershell;
use chrono::{DateTime, Local};
use rand::RngCore;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use uuid::Uuid;
use walkdir::WalkDir;

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;

// ==================== DISK ANALYZER ====================

fn classify_extension(ext: &str) -> &'static str {
    match ext {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tiff" | "heic" | "raw" | "psd" => "Pictures",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" => "Music",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "rtf" | "md" | "csv" | "odt" | "epub" => "Documents",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" => "Video",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" | "cab" => "Compressed",
        "pst" | "ost" | "eml" | "msg" | "mbox" => "Email",
        _ => "Other",
    }
}

fn category_color(cat: &str) -> &'static str {
    match cat {
        "Pictures" => "#0ea5e9",
        "Music" => "#a855f7",
        "Documents" => "#3b82f6",
        "Video" => "#ef4444",
        "Compressed" => "#f59e0b",
        "Email" => "#10b981",
        _ => "#64748b",
    }
}

pub fn analyze_disk(target_path: &str, selected_categories: &[String]) -> DiskAnalysisResult {
    let start = Instant::now();
    let root = PathBuf::from(target_path);
    let mut cat_stats: HashMap<&'static str, (u64, u64)> = HashMap::new();
    let mut folder_stats: HashMap<String, (u64, u64)> = HashMap::new();
    let mut top_files: Vec<DiskFileEntry> = Vec::new();
    let mut total_bytes = 0u64;
    let mut total_files = 0u64;

    let filter_all = selected_categories.is_empty()
        || selected_categories.iter().any(|c| c == "Everything");

    for entry in WalkDir::new(&root)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let size = meta.len();
        let ext = entry
            .path()
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let cat = classify_extension(&ext);

        if !filter_all && !selected_categories.iter().any(|c| c == cat) {
            continue;
        }

        total_bytes += size;
        total_files += 1;

        let e = cat_stats.entry(cat).or_insert((0, 0));
        e.0 += 1;
        e.1 += size;

        // Track immediate subfolder under target_path
        if let Ok(rel) = entry.path().strip_prefix(&root) {
            if let Some(first) = rel.components().next() {
                let top_dir = root.join(first.as_os_str()).to_string_lossy().to_string();
                let fe = folder_stats.entry(top_dir).or_insert((0, 0));
                fe.0 += size;
                fe.1 += 1;
            }
        }

        // Maintain top 200 largest files efficiently
        if size > 1024 * 1024 || top_files.len() < 200 {
            let modified = meta
                .modified()
                .ok()
                .map(|t| {
                    let dt: DateTime<Local> = t.into();
                    dt.format("%Y-%m-%d %H:%M").to_string()
                })
                .unwrap_or_default();
            top_files.push(DiskFileEntry {
                name: entry.file_name().to_string_lossy().to_string(),
                path: entry.path().to_string_lossy().to_string(),
                category: cat.into(),
                size_bytes: size,
                modified,
            });
            if top_files.len() > 600 {
                top_files.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
                top_files.truncate(200);
            }
        }
    }

    top_files.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    top_files.truncate(200);

    let mut categories: Vec<DiskCategoryStat> = cat_stats
        .into_iter()
        .map(|(cat, (cnt, sz))| DiskCategoryStat {
            category: cat.into(),
            file_count: cnt,
            total_bytes: sz,
            percentage: if total_bytes > 0 {
                ((sz as f64 / total_bytes as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            },
            color: category_color(cat).into(),
        })
        .collect();
    categories.sort_by(|a, b| b.total_bytes.cmp(&a.total_bytes));

    let mut top_folders: Vec<DiskFolderStat> = folder_stats
        .into_iter()
        .map(|(path, (sz, cnt))| {
            let name = Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            DiskFolderStat {
                path,
                name,
                total_bytes: sz,
                file_count: cnt,
            }
        })
        .collect();
    top_folders.sort_by(|a, b| b.total_bytes.cmp(&a.total_bytes));
    top_folders.truncate(30);

    DiskAnalysisResult {
        target_path: target_path.into(),
        total_bytes,
        total_files,
        elapsed_ms: start.elapsed().as_millis() as u64,
        categories,
        top_files,
        top_folders,
    }
}

// ==================== DUPLICATE FINDER ====================

fn quick_partial_hash(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut buf = vec![0u8; 64 * 1024];
    let n = f.read(&mut buf).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&buf[..n]);
    Some(hex::encode(hasher.finalize()))
}

fn full_sha256(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

pub fn find_duplicates(opts: DuplicateSearchOptions) -> DuplicateSearchResult {
    let start = Instant::now();
    let mut total_scanned = 0u64;
    let min_bytes = opts.min_size_mb * 1024 * 1024;
    let max_bytes = if opts.max_size_mb > 0 {
        opts.max_size_mb * 1024 * 1024
    } else {
        u64::MAX
    };

    // Stage 1: Group by metadata key (size / name / date)
    let mut buckets: HashMap<String, Vec<(PathBuf, String, u64, String)>> = HashMap::new();

    for root in &opts.paths {
        for entry in WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let size = meta.len();

            if opts.ignore_zero_byte && size == 0 {
                continue;
            }
            if size < min_bytes || size > max_bytes {
                continue;
            }
            if opts.ignore_read_only && meta.permissions().readonly() {
                continue;
            }
            #[cfg(windows)]
            {
                let attrs = meta.file_attributes();
                // FILE_ATTRIBUTE_HIDDEN = 0x2, FILE_ATTRIBUTE_SYSTEM = 0x4
                if opts.ignore_hidden && (attrs & 0x2) != 0 {
                    continue;
                }
                if opts.ignore_system && (attrs & 0x4) != 0 {
                    continue;
                }
            }

            total_scanned += 1;
            let name = entry.file_name().to_string_lossy().to_string();
            let modified = meta
                .modified()
                .ok()
                .map(|t| {
                    let dt: DateTime<Local> = t.into();
                    dt.format("%Y-%m-%d %H:%M:%S").to_string()
                })
                .unwrap_or_default();

            let mut key_parts = Vec::new();
            if opts.match_size || opts.match_content {
                key_parts.push(format!("s:{}", size));
            }
            if opts.match_name {
                key_parts.push(format!("n:{}", name.to_lowercase()));
            }
            if opts.match_date {
                key_parts.push(format!("d:{}", modified));
            }
            let key = key_parts.join("|");
            buckets
                .entry(key)
                .or_default()
                .push((entry.path().to_path_buf(), name, size, modified));
        }
    }

    // Stage 2: If match_content, refine colliding buckets via partial hash -> full SHA-256
    let mut final_groups: Vec<DuplicateGroup> = Vec::new();
    let mut total_wasted = 0u64;

    for (_key, items) in buckets {
        if items.len() < 2 {
            continue;
        }
        if opts.match_content {
            let mut partial_map: HashMap<String, Vec<(PathBuf, String, u64, String)>> =
                HashMap::new();
            for item in items {
                if let Some(ph) = quick_partial_hash(&item.0) {
                    partial_map.entry(ph).or_default().push(item);
                }
            }
            for (_ph, p_items) in partial_map {
                if p_items.len() < 2 {
                    continue;
                }
                let mut full_map: HashMap<String, Vec<(PathBuf, String, u64, String)>> =
                    HashMap::new();
                for item in p_items {
                    if let Some(fh) = full_sha256(&item.0) {
                        full_map.entry(fh).or_default().push(item);
                    }
                }
                for (_fh, f_items) in full_map {
                    if f_items.len() < 2 {
                        continue;
                    }
                    let gid = Uuid::new_v4().to_string();
                    let sz = f_items[0].2;
                    let wasted = sz * (f_items.len() as u64 - 1);
                    total_wasted += wasted;
                    final_groups.push(DuplicateGroup {
                        group_id: gid.clone(),
                        size_bytes: sz,
                        wasted_bytes: wasted,
                        files: f_items
                            .into_iter()
                            .map(|(p, n, s, m)| DuplicateFileItem {
                                path: p.to_string_lossy().to_string(),
                                name: n,
                                size_bytes: s,
                                modified: m,
                                group_id: gid.clone(),
                            })
                            .collect(),
                    });
                }
            }
        } else {
            let gid = Uuid::new_v4().to_string();
            let sz = items[0].2;
            let wasted = sz * (items.len() as u64 - 1);
            total_wasted += wasted;
            final_groups.push(DuplicateGroup {
                group_id: gid.clone(),
                size_bytes: sz,
                wasted_bytes: wasted,
                files: items
                    .into_iter()
                    .map(|(p, n, s, m)| DuplicateFileItem {
                        path: p.to_string_lossy().to_string(),
                        name: n,
                        size_bytes: s,
                        modified: m,
                        group_id: gid.clone(),
                    })
                    .collect(),
            });
        }
    }

    final_groups.sort_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes));
    let total_groups = final_groups.len() as u64;

    DuplicateSearchResult {
        total_scanned,
        total_groups,
        total_wasted_bytes: total_wasted,
        elapsed_ms: start.elapsed().as_millis() as u64,
        groups: final_groups,
    }
}

pub fn delete_selected_files(
    paths: &[String],
    use_recycle_bin: bool,
    secure_mode: &str,
    dry_run: bool,
) -> ActionResult {
    let mut deleted = 0u64;
    let mut failed = 0u64;
    let mut errors = Vec::new();

    for p_str in paths {
        let p = Path::new(p_str);
        let res = if use_recycle_bin {
            move_to_recycle_bin(p, dry_run).map(|_| 0u64)
        } else {
            delete_file_with_mode(p, secure_mode, dry_run, &[])
        };
        match res {
            Ok(_) => deleted += 1,
            Err(e) => {
                failed += 1;
                if errors.len() < 15 {
                    errors.push(format!("{}: {}", p_str, e));
                }
            }
        }
    }

    ActionResult {
        success: failed == 0,
        dry_run,
        message: format!(
            "{}Deleted {} file(s){}.",
            if dry_run { "[Dry-Run] " } else { "" },
            deleted,
            if failed > 0 {
                format!(" ({} failed)", failed)
            } else {
                String::new()
            }
        ),
        details: errors,
    }
}

// ==================== SYSTEM RESTORE ====================

pub fn list_restore_points() -> Result<Vec<RestorePointItem>, String> {
    let script = r#"
Get-ComputerRestorePoint | Select-Object SequenceNumber, Description, @{Name='Time';Expression={$_.ConvertToDateTime($_.CreationTime).ToString('yyyy-MM-dd HH:mm:ss')}}, RestorePointType | ConvertTo-Json -Compress
"#;
    let raw = run_powershell(script)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(vec![]);
    }
    let parsed: Value = serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
    let arr = match parsed {
        Value::Array(a) => a,
        o @ Value::Object(_) => vec![o],
        _ => vec![],
    };

    let mut list: Vec<RestorePointItem> = arr
        .into_iter()
        .map(|v| {
            let rtype = match v["RestorePointType"].as_u64().unwrap_or(0) {
                0 => "Application Install",
                1 => "Application Uninstall",
                10 => "Device Driver Install",
                12 => "Modify Settings",
                13 => "Cancelled Operation",
                _ => "System Checkpoint",
            };
            RestorePointItem {
                sequence_number: v["SequenceNumber"].as_u64().unwrap_or(0) as u32,
                description: v["Description"].as_str().unwrap_or("System Restore Point").to_string(),
                creation_time: v["Time"].as_str().unwrap_or("").to_string(),
                restore_point_type: rtype.into(),
                is_latest: false,
            }
        })
        .collect();

    list.sort_by(|a, b| b.sequence_number.cmp(&a.sequence_number));
    if let Some(first) = list.first_mut() {
        first.is_latest = true; // CCleaner protects the most recent restore point!
    }
    Ok(list)
}

pub fn create_restore_point(description: &str, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would create System Restore point '{}'.", description),
            details: vec![],
        };
    }
    let safe_desc = description.replace('\'', "''");
    match run_powershell(&format!(
        "Checkpoint-Computer -Description '{}' -RestorePointType 'MODIFY_SETTINGS'",
        safe_desc
    )) {
        Ok(_) => ActionResult {
            success: true,
            dry_run: false,
            message: format!("Created System Restore point '{}'.", description),
            details: vec![],
        },
        Err(e) => ActionResult {
            success: false,
            dry_run: false,
            message: format!("Failed to create restore point (requires Administrator & System Protection enabled): {}", e),
            details: vec![],
        },
    }
}

pub fn remove_restore_point(sequence_number: u32, dry_run: bool) -> ActionResult {
    if dry_run {
        return ActionResult {
            success: true,
            dry_run: true,
            message: format!("[Dry-Run] Would delete restore point #{}.", sequence_number),
            details: vec![],
        };
    }

    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::{PCSTR, PCWSTR};
        use windows::Win32::Foundation::FreeLibrary;
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

        let dll_w: Vec<u16> = OsStr::new("srclient.dll")
            .encode_wide()
            .chain(Some(0))
            .collect();
        unsafe {
            match LoadLibraryW(PCWSTR(dll_w.as_ptr())) {
                Ok(hmod) => {
                    let proc = GetProcAddress(hmod, PCSTR(b"SRRemoveRestorePoint\0".as_ptr()));
                    let rc = if let Some(func) = proc {
                        let f: unsafe extern "system" fn(u32) -> u32 = std::mem::transmute(func);
                        f(sequence_number)
                    } else {
                        u32::MAX
                    };
                    let _ = FreeLibrary(hmod);
                    if rc == 0 {
                        ActionResult {
                            success: true,
                            dry_run: false,
                            message: format!("Removed System Restore point #{}.", sequence_number),
                            details: vec![],
                        }
                    } else {
                        ActionResult {
                            success: false,
                            dry_run: false,
                            message: format!(
                                "SRRemoveRestorePoint failed with Windows error code {} (Run as Administrator).",
                                rc
                            ),
                            details: vec![],
                        }
                    }
                }
                Err(e) => ActionResult {
                    success: false,
                    dry_run: false,
                    message: format!("Unable to load srclient.dll: {}", e),
                    details: vec![],
                },
            }
        }
    }

    #[cfg(not(windows))]
    {
        ActionResult {
            success: false,
            dry_run: false,
            message: "System Restore is only supported on Windows.".into(),
            details: vec![],
        }
    }
}

// ==================== DRIVE WIPER ====================

pub struct DriveWipeState {
    pub progress: Arc<Mutex<DriveWipeProgress>>,
    pub cancel_flag: Arc<AtomicBool>,
}

impl Default for DriveWipeState {
    fn default() -> Self {
        Self {
            progress: Arc::new(Mutex::new(DriveWipeProgress {
                running: false,
                drive: String::new(),
                mode: "free_space".into(),
                pass_current: 0,
                pass_total: 1,
                bytes_written: 0,
                total_bytes: 0,
                percent: 0.0,
                message: "Ready".into(),
                completed: false,
                cancelled: false,
                error: None,
            })),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }
}

pub fn start_drive_wipe(
    state: &DriveWipeState,
    drive: String,
    mode: String, // "free_space" | "entire_drive"
    passes: u32,
    dry_run: bool,
) -> Result<(), String> {
    let sys_drive = std::env::var("SystemDrive")
        .unwrap_or_else(|_| "C:".into())
        .to_uppercase();
    let norm_drive = drive.trim_end_matches('\\').to_uppercase();

    if mode == "entire_drive" && norm_drive == sys_drive {
        return Err("Cannot wipe Entire Drive on the active Windows system drive (C:). Use Free Space Only.".into());
    }

    {
        let p = state.progress.lock().unwrap();
        if p.running {
            return Err("A Drive Wiper operation is already running.".into());
        }
    }

    state.cancel_flag.store(false, Ordering::SeqCst);
    let progress_arc = Arc::clone(&state.progress);
    let cancel_arc = Arc::clone(&state.cancel_flag);
    let total_passes = passes.clamp(1, 35);

    // Determine free space on drive
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let free_bytes = disks
        .list()
        .iter()
        .find(|d| {
            d.mount_point()
                .to_string_lossy()
                .trim_end_matches('\\')
                .to_uppercase()
                == norm_drive
        })
        .map(|d| d.available_space())
        .unwrap_or(0);

    // Cap single dry-run simulation or leave 64MB safety cushion on real wipe so Windows never crashes from 0 bytes free
    let target_bytes = if dry_run {
        free_bytes.max(100 * 1024 * 1024)
    } else {
        free_bytes.saturating_sub(64 * 1024 * 1024)
    };

    {
        let mut p = progress_arc.lock().unwrap();
        *p = DriveWipeProgress {
            running: true,
            drive: norm_drive.clone(),
            mode: mode.clone(),
            pass_current: 1,
            pass_total: total_passes,
            bytes_written: 0,
            total_bytes: target_bytes,
            percent: 0.0,
            message: if dry_run {
                format!("[Dry-Run] Simulating {}-pass wipe on {}...", total_passes, norm_drive)
            } else {
                format!("Initializing {}-pass {} wipe on {}...", total_passes, mode, norm_drive)
            },
            completed: false,
            cancelled: false,
            error: None,
        };
    }

    std::thread::spawn(move || {
        if dry_run {
            for pass in 1..=total_passes {
                for step in 1..=20 {
                    if cancel_arc.load(Ordering::SeqCst) {
                        let mut p = progress_arc.lock().unwrap();
                        p.running = false;
                        p.cancelled = true;
                        p.message = "[Dry-Run] Drive wipe cancelled.".into();
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(80));
                    let overall = (((pass - 1) * 20 + step) as f64 / (total_passes * 20) as f64) * 100.0;
                    let mut p = progress_arc.lock().unwrap();
                    p.pass_current = pass;
                    p.percent = (overall * 10.0).round() / 10.0;
                    p.bytes_written = ((target_bytes as f64) * (step as f64 / 20.0)) as u64;
                    p.message = format!("[Dry-Run] Pass {}/{} on {}...", pass, total_passes, norm_drive);
                }
            }
            let mut p = progress_arc.lock().unwrap();
            p.running = false;
            p.completed = true;
            p.percent = 100.0;
            p.message = format!("[Dry-Run] Simulated {}-pass wipe on {} complete.", total_passes, norm_drive);
            return;
        }

        // Real Wipe
        let wipe_dir = PathBuf::from(format!("{}\\CleanSweep_WipeTemp", norm_drive));
        if mode == "entire_drive" {
            // Safely delete user-accessible files on non-OS drive first
            let root = PathBuf::from(format!("{}\\", norm_drive));
            if let Ok(entries) = fs::read_dir(&root) {
                for e in entries.flatten() {
                    if cancel_arc.load(Ordering::SeqCst) {
                        break;
                    }
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    if name == "system volume information" || name == "$recycle.bin" {
                        continue;
                    }
                    let path = e.path();
                    if path.is_dir() {
                        let _ = fs::remove_dir_all(&path);
                    } else {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }

        if let Err(e) = fs::create_dir_all(&wipe_dir) {
            let mut p = progress_arc.lock().unwrap();
            p.running = false;
            p.error = Some(format!("Cannot write to {} (Run as Administrator): {}", norm_drive, e));
            p.message = "Wipe failed".into();
            return;
        }

        let chunk_size = 4 * 1024 * 1024usize; // 4 MB chunks
        let mut buf = vec![0u8; chunk_size];
        let mut rng = rand::thread_rng();

        for pass in 1..=total_passes {
            if cancel_arc.load(Ordering::SeqCst) {
                break;
            }
            match pass % 3 {
                1 => buf.fill(0x00),
                2 => buf.fill(0xFF),
                _ => rng.fill_bytes(&mut buf),
            }

            let mut written_this_pass = 0u64;
            let mut file_idx = 0u32;
            let max_file_size = 1024 * 1024 * 1024u64; // 1 GB per wipe chunk file

            while written_this_pass < target_bytes {
                if cancel_arc.load(Ordering::SeqCst) {
                    break;
                }
                let fpath = wipe_dir.join(format!("wipe_{}_{}.tmp", pass, file_idx));
                file_idx += 1;
                let Ok(mut f) = File::create(&fpath) else {
                    break;
                };
                let mut cur_file_bytes = 0u64;
                while cur_file_bytes < max_file_size && written_this_pass < target_bytes {
                    if cancel_arc.load(Ordering::SeqCst) {
                        break;
                    }
                    let remaining = (target_bytes - written_this_pass).min(chunk_size as u64) as usize;
                    if f.write_all(&buf[..remaining]).is_err() {
                        // Disk reached full cushion
                        written_this_pass = target_bytes;
                        break;
                    }
                    cur_file_bytes += remaining as u64;
                    written_this_pass += remaining as u64;

                    let pass_frac = if target_bytes > 0 {
                        written_this_pass as f64 / target_bytes as f64
                    } else {
                        1.0
                    };
                    let overall = (((pass - 1) as f64 + pass_frac) / total_passes as f64) * 100.0;
                    let mut p = progress_arc.lock().unwrap();
                    p.pass_current = pass;
                    p.bytes_written = written_this_pass;
                    p.percent = (overall.min(100.0) * 10.0).round() / 10.0;
                    p.message = format!(
                        "Pass {}/{} — Overwriting free space on {} ({:.1}%)",
                        pass, total_passes, norm_drive, p.percent
                    );
                }
                let _ = f.flush();
            }

            // Clean up temp wipe files after each pass so next pass can reuse space
            let _ = fs::remove_dir_all(&wipe_dir);
            let _ = fs::create_dir_all(&wipe_dir);
        }

        let _ = fs::remove_dir_all(&wipe_dir);

        let cancelled = cancel_arc.load(Ordering::SeqCst);
        let mut p = progress_arc.lock().unwrap();
        p.running = false;
        p.cancelled = cancelled;
        p.completed = !cancelled;
        if !cancelled {
            p.percent = 100.0;
            p.message = format!(
                "Completed {}-pass {} wipe on {}. All temporary wipe files removed.",
                total_passes, mode, norm_drive
            );
        } else {
            p.message = "Drive wipe cancelled and temporary wipe files cleaned up.".into();
        }
    });

    Ok(())
}
