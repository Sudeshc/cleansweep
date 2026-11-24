use crate::models::CustomRulePath;
use rand::RngCore;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

pub fn is_excluded(path: &Path, excludes: &[CustomRulePath]) -> bool {
    let norm = path.to_string_lossy().to_lowercase();
    for ex in excludes {
        if ex.kind == "registry" {
            continue;
        }
        let ex_norm = ex.path.trim_end_matches('\\').to_lowercase();
        if ex_norm.is_empty() {
            continue;
        }
        if norm == ex_norm || norm.starts_with(&format!("{}\\", ex_norm)) {
            return true;
        }
    }
    false
}

pub fn pass_count_for_mode(mode: &str) -> u32 {
    match mode {
        "simple_1" => 1,
        "dod_3" => 3,
        "nsa_7" => 7,
        "gutmann_35" => 35,
        _ => 0, // normal delete
    }
}

pub fn delete_file_with_mode(
    path: &Path,
    mode: &str,
    dry_run: bool,
    excludes: &[CustomRulePath],
) -> Result<u64, String> {
    if is_excluded(path, excludes) {
        return Ok(0);
    }
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Ok(0);
    }
    let size = meta.len();
    if dry_run {
        return Ok(size);
    }

    let passes = pass_count_for_mode(mode);
    if passes > 0 && size > 0 && size <= 128 * 1024 * 1024 {
        // Secure overwrite before unlinking
        if let Ok(mut file) = OpenOptions::new().write(true).open(path) {
            let chunk_size = 64 * 1024usize;
            let mut buf = vec![0u8; chunk_size];
            let mut rng = rand::thread_rng();
            for pass in 0..passes {
                if file.seek(SeekFrom::Start(0)).is_err() {
                    break;
                }
                let mut remaining = size;
                while remaining > 0 {
                    let to_write = remaining.min(chunk_size as u64) as usize;
                    match pass % 3 {
                        0 => buf[..to_write].fill(0x00),
                        1 => buf[..to_write].fill(0xFF),
                        _ => rng.fill_bytes(&mut buf[..to_write]),
                    }
                    if file.write_all(&buf[..to_write]).is_err() {
                        break;
                    }
                    remaining -= to_write as u64;
                }
                let _ = file.flush();
            }
        }
    }

    fs::remove_file(path).map_err(|e| e.to_string())?;
    Ok(size)
}

pub fn move_to_recycle_bin(path: &Path, dry_run: bool) -> Result<(), String> {
    if dry_run {
        return Ok(());
    }
    trash::delete(path).map_err(|e| e.to_string())
}
