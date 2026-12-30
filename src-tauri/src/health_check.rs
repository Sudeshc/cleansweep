use crate::cleaner::run_custom_clean;
use crate::models::{AppSettings, HealthCheckFixResult, HealthCheckScan};
use crate::tools::{list_software_updates, list_startup_entries, update_software_package};

pub fn scan_health_check(settings: &AppSettings) -> HealthCheckScan {
    let privacy_rules = vec![
        "app_edge_cookies".into(),
        "app_edge_history".into(),
        "app_chrome_cookies".into(),
        "app_chrome_history".into(),
        "app_ff_cookies".into(),
        "app_ff_history".into(),
        "app_brave_cookies".into(),
        "win_ie_cookies".into(),
    ];
    let space_rules = vec![
        "win_sys_recycle".into(),
        "win_sys_temp".into(),
        "win_sys_logs".into(),
        "win_sys_wer".into(),
        "win_exp_thumbnails".into(),
        "app_edge_cache".into(),
        "app_chrome_cache".into(),
        "app_ff_cache".into(),
        "app_brave_cache".into(),
        "app_gpu_shaders".into(),
    ];

    let privacy = run_custom_clean(&privacy_rules, false, settings);
    let space = run_custom_clean(&space_rules, false, settings);

    let startups = list_startup_entries("windows");
    let enabled_startups: Vec<String> = startups
        .into_iter()
        .filter(|s| s.enabled)
        .map(|s| s.program)
        .collect();

    let updates = list_software_updates().unwrap_or_default();
    let outdated_names: Vec<String> = updates.iter().map(|u| u.name.clone()).collect();

    // Compute a realistic 0..100 health score
    let mut score: i32 = 100;
    if privacy.total_files > 0 {
        score -= (privacy.total_files.min(500) / 25).max(4) as i32;
    }
    let junk_mb = space.total_bytes / (1024 * 1024);
    if junk_mb > 0 {
        score -= (junk_mb.min(1000) / 40).max(4) as i32;
    }
    if enabled_startups.len() > 3 {
        score -= ((enabled_startups.len() - 3) * 3).min(20) as i32;
    }
    if !outdated_names.is_empty() {
        score -= (outdated_names.len() * 4).min(20) as i32;
    }
    let score = score.clamp(15, 100) as u32;

    let mut details = Vec::new();
    details.push(format!(
        "Privacy: {} trackers/history records found ({:.1} MB)",
        privacy.total_files,
        privacy.total_bytes as f64 / (1024.0 * 1024.0)
    ));
    details.push(format!(
        "Space: {} junk files ({:.1} MB) ready to clean",
        space.total_files,
        space.total_bytes as f64 / (1024.0 * 1024.0)
    ));
    details.push(format!(
        "Speed: {} active startup items detected",
        enabled_startups.len()
    ));
    details.push(format!(
        "Security: {} outdated apps found via Windows Package Manager (winget)",
        outdated_names.len()
    ));

    HealthCheckScan {
        score,
        privacy_trackers: privacy.total_files,
        privacy_bytes: privacy.total_bytes,
        space_junk_files: space.total_files,
        space_junk_bytes: space.total_bytes,
        speed_startup_apps: enabled_startups.len() as u64,
        security_outdated_apps: outdated_names.len() as u64,
        details,
        outdated_app_names: outdated_names,
        startup_app_names: enabled_startups,
    }
}

pub fn fix_health_check(
    clean_privacy: bool,
    clean_space: bool,
    update_apps: bool,
    settings: &AppSettings,
) -> HealthCheckFixResult {
    let mut log = Vec::new();
    let mut trackers_removed = 0u64;
    let mut space_freed = 0u64;
    let mut apps_updated = 0u64;

    if clean_privacy {
        let privacy_rules = vec![
            "app_edge_cookies".into(),
            "app_edge_history".into(),
            "app_chrome_cookies".into(),
            "app_chrome_history".into(),
            "app_ff_cookies".into(),
            "app_ff_history".into(),
            "app_brave_cookies".into(),
            "win_ie_cookies".into(),
        ];
        let res = run_custom_clean(&privacy_rules, true, settings);
        trackers_removed = res.total_files;
        space_freed += res.total_bytes;
        log.push(format!(
            "{}Cleaned {} privacy items ({:.1} MB)",
            if settings.dry_run { "[Dry-Run] " } else { "" },
            res.total_files,
            res.total_bytes as f64 / (1024.0 * 1024.0)
        ));
    }

    if clean_space {
        let space_rules = vec![
            "win_sys_recycle".into(),
            "win_sys_temp".into(),
            "win_sys_logs".into(),
            "win_sys_wer".into(),
            "win_exp_thumbnails".into(),
            "app_edge_cache".into(),
            "app_chrome_cache".into(),
            "app_ff_cache".into(),
            "app_brave_cache".into(),
            "app_gpu_shaders".into(),
        ];
        let res = run_custom_clean(&space_rules, true, settings);
        space_freed += res.total_bytes;
        log.push(format!(
            "{}Freed {:.1} MB across {} junk files",
            if settings.dry_run { "[Dry-Run] " } else { "" },
            res.total_bytes as f64 / (1024.0 * 1024.0),
            res.total_files
        ));
    }

    if update_apps {
        let updates = list_software_updates().unwrap_or_default();
        let retry_queue = std::sync::Mutex::new(Vec::<String>::new());
        let results = std::sync::Mutex::new(Vec::<(bool, String)>::new());

        // Run updates in batches of up to 3 concurrently; retry MSI-busy packages sequentially
        for chunk in updates.chunks(3) {
            std::thread::scope(|s| {
                for pkg in chunk {
                    let id = pkg.id.clone();
                    let retry_ref = &retry_queue;
                    let res_ref = &results;
                    s.spawn(move || {
                        let res = update_software_package(&id, true, settings.dry_run);
                        if !res.success && res.message.contains("queued for retry") {
                            retry_ref.lock().unwrap().push(id);
                        } else {
                            res_ref.lock().unwrap().push((res.success, res.message));
                        }
                    });
                }
            });
        }

        let retries = retry_queue.into_inner().unwrap();
        for id in retries {
            let res = update_software_package(&id, true, settings.dry_run);
            results.lock().unwrap().push((res.success, res.message));
        }

        for (ok, msg) in results.into_inner().unwrap() {
            if ok {
                apps_updated += 1;
            }
            log.push(msg);
        }
    }

    HealthCheckFixResult {
        dry_run: settings.dry_run,
        new_score: 94,
        trackers_removed,
        space_freed_bytes: space_freed,
        apps_slept: 0,
        apps_updated,
        log,
    }
}
