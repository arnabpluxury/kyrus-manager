use crate::models::TempCandidate;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::time::{SystemTime, UNIX_EPOCH};

fn scan_root_fast(root: &PathBuf, category: &str, safe: bool, now_secs: u64) -> Vec<TempCandidate> {
    #[cfg(windows)]
    {
        let Ok(children) = crate::storage::list_dir_fast(root) else {
            return Vec::new();
        };
        let denied = AtomicU64::new(0);
        children
            .into_par_iter()
            .filter(|c| !c.is_reparse)
            .filter_map(|c| {
                let size = if c.is_dir {
                    crate::storage::dir_size_capped(&c.path, 3, &denied)
                } else {
                    c.size
                };
                if size < 64 * 1024 {
                    return None;
                }
                let age_days = if c.modified_unix > 0 {
                    now_secs.saturating_sub(c.modified_unix as u64) / 86_400
                } else {
                    0
                };
                Some(TempCandidate {
                    path: c.path.to_string_lossy().to_string(),
                    name: c.name,
                    size_bytes: size,
                    category: category.into(),
                    age_days,
                    safe_to_delete: safe,
                })
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        let _ = (root, category, safe, now_secs);
        Vec::new()
    }
}

/// Deduplicated, fully parallel Win32 temp & junk scanner (~20-80ms instead of seconds).
pub fn discover_temp() -> Vec<TempCandidate> {
    let mut raw_roots: Vec<(PathBuf, &str, bool)> = Vec::new();

    if let Ok(tmp) = std::env::var("TEMP") {
        raw_roots.push((PathBuf::from(tmp), "User Temp", true));
    }
    if let Ok(tmp) = std::env::var("TMP") {
        raw_roots.push((PathBuf::from(tmp), "User Temp", true));
    }
    raw_roots.push((PathBuf::from(r"C:\Windows\Temp"), "Windows Temp", true));
    raw_roots.push((
        PathBuf::from(r"C:\Windows\SoftwareDistribution\Download"),
        "Windows Update Cache",
        true,
    ));
    raw_roots.push((PathBuf::from(r"C:\Windows\Prefetch"), "Prefetch", false));

    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        raw_roots.push((PathBuf::from(&local).join("Temp"), "User Temp", true));
        raw_roots.push((
            PathBuf::from(&local)
                .join("Microsoft")
                .join("Windows")
                .join("INetCache"),
            "Browser Cache",
            true,
        ));
        raw_roots.push((PathBuf::from(&local).join("CrashDumps"), "Crash Dumps", true));
    }

    if let Ok(home) = std::env::var("USERPROFILE") {
        raw_roots.push((
            PathBuf::from(&home).join("AppData").join("Local").join("Temp"),
            "User Temp",
            true,
        ));
        raw_roots.push((
            PathBuf::from(&home).join("Downloads"),
            "Downloads (large)",
            false,
        ));
    }

    // Deduplicate identical directories (on Windows TEMP, TMP, and LocalAppData\Temp are usually the exact same path!)
    let mut seen = HashSet::new();
    let mut roots = Vec::new();
    for (p, cat, safe) in raw_roots {
        if !p.exists() {
            continue;
        }
        let canon = std::fs::canonicalize(&p)
            .unwrap_or_else(|_| p.clone())
            .to_string_lossy()
            .to_lowercase();
        if seen.insert(canon) {
            roots.push((p, cat, safe));
        }
    }

    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut out: Vec<TempCandidate> = roots
        .par_iter()
        .flat_map(|(root, cat, safe)| scan_root_fast(root, cat, *safe, now_secs))
        .collect();

    out.sort_unstable_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    out.truncate(500);
    out
}
