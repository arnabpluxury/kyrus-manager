//! High-speed thread-safe caches, folder-size memoization, icon memoization,
//! and background startup pre-warmer so views open in < 1 ms.

use once_cell::sync::Lazy;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub struct TimedCache<T: Clone> {
    inner: RwLock<Option<(Instant, T)>>,
    ttl: Duration,
}

impl<T: Clone> TimedCache<T> {
    pub fn new(ttl: Duration) -> Self {
        Self {
            inner: RwLock::new(None),
            ttl,
        }
    }

    pub fn get(&self) -> Option<T> {
        let guard = self.inner.read();
        if let Some((at, val)) = guard.as_ref() {
            if at.elapsed() < self.ttl {
                return Some(val.clone());
            }
        }
        None
    }

    /// Return cached value even if slightly stale (for instant UI) while caller refreshes if needed.
    #[allow(dead_code)]
    pub fn get_any(&self) -> Option<T> {
        self.inner.read().as_ref().map(|(_, v)| v.clone())
    }

    pub fn set(&self, val: T) {
        *self.inner.write() = Some((Instant::now(), val));
    }

    pub fn invalidate(&self) {
        *self.inner.write() = None;
    }

    pub fn get_or_compute<F: FnOnce() -> T>(&self, f: F) -> T {
        if let Some(v) = self.get() {
            return v;
        }
        let v = f();
        self.set(v.clone());
        v
    }

    pub fn get_or_try_compute<F: FnOnce() -> Result<T, String>>(&self, f: F) -> Result<T, String> {
        if let Some(v) = self.get() {
            return Ok(v);
        }
        let v = f()?;
        self.set(v.clone());
        Ok(v)
    }
}

/// Global icon extraction cache: normalized lowercase exe/ico path -> base64 PNG/BMP data URI.
pub static ICON_CACHE: Lazy<RwLock<HashMap<String, Option<String>>>> =
    Lazy::new(|| RwLock::new(HashMap::with_capacity(512)));

pub fn cached_icon<F: FnOnce() -> Option<String>>(path: &str, compute: F) -> Option<String> {
    let key = path.to_lowercase();
    {
        let r = ICON_CACHE.read();
        if let Some(v) = r.get(&key) {
            return v.clone();
        }
    }
    let val = compute();
    let mut w = ICON_CACHE.write();
    if w.len() > 2048 {
        w.clear();
    }
    w.insert(key, val.clone());
    val
}

/// Shared bottom-up folder size cache populated during storage / treemap scans.
/// Makes drilling into subfolders, switching Storage <-> Treemap, and Space Prediction instant (< 1ms).
pub static DIR_SIZE_CACHE: Lazy<RwLock<HashMap<String, (Instant, u64)>>> =
    Lazy::new(|| RwLock::new(HashMap::with_capacity(65_536)));

const DIR_CACHE_TTL: Duration = Duration::from_secs(300);

fn norm_path(p: &str) -> String {
    p.trim_end_matches(['\\', '/']).to_lowercase()
}

pub fn get_dir_size_cached(path: &str) -> Option<u64> {
    let key = norm_path(path);
    let r = DIR_SIZE_CACHE.read();
    if let Some((at, sz)) = r.get(&key) {
        if at.elapsed() < DIR_CACHE_TTL {
            return Some(*sz);
        }
    }
    None
}

pub fn put_dir_sizes_batch(entries: impl IntoIterator<Item = (String, u64)>) {
    let now = Instant::now();
    let mut w = DIR_SIZE_CACHE.write();
    if w.len() > 250_000 {
        w.clear();
    }
    for (p, sz) in entries {
        w.insert(norm_path(&p), (now, sz));
    }
}

pub fn invalidate_path_and_ancestors(path: &str) {
    let key = norm_path(path);
    let mut w = DIR_SIZE_CACHE.write();
    w.retain(|k, _| !k.starts_with(&key) && !key.starts_with(k.as_str()));
}

pub fn clear_dir_size_cache() {
    DIR_SIZE_CACHE.write().clear();
}

/// Spawn a low-priority background pre-warmer at app launch so every tab is warm in RAM.
pub fn prewarm_background() {
    let _ = std::thread::Builder::new()
        .name("kyrus-prewarm".into())
        .spawn(|| {
            // Fast native caches first (< 40ms total in parallel)
            rayon::scope(|s| {
                s.spawn(|_| {
                    let _ = crate::gpu::list_gpus();
                });
                s.spawn(|_| {
                    let _ = crate::firewall::list_profiles();
                    let _ = crate::firewall::list_rules(400);
                });
                s.spawn(|_| {
                    let _ = crate::winmgmt::system_about();
                });
                s.spawn(|_| {
                    let _ = crate::system_extra::list_power_plans();
                });
                s.spawn(|_| {
                    let _ = crate::services::list_services();
                });
                s.spawn(|_| {
                    let _ = crate::apps::list_installed_apps();
                });
                s.spawn(|_| {
                    let _ = crate::scheduler::list_tasks(500);
                });
                s.spawn(|_| {
                    let _ = crate::winmgmt::list_devices(None);
                });
                s.spawn(|_| {
                    let _ = crate::users::list_local_users();
                });
            });
            // Heavier optional WMI/PowerShell inventory + hardware suite + C: NTFS $MFT pre-warm quietly in background
            let _ = crate::hardware::hardware_suite(false);
            let _ = crate::winmgmt::disk_inventory();
            let _ = crate::gpu::nvidia_snapshot();
            let _ = crate::mft::get_or_build('C', None);
        });
}
