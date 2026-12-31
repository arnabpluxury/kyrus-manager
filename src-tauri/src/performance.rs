use crate::models::{PerformanceSnapshot, ProcessInfo};
use once_cell::sync::Lazy;
use parking_lot::RwLock;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use sysinfo::{Networks, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryTick {
    pub perf: PerformanceSnapshot,
    pub top_processes: Vec<ProcessInfo>,
}

static LATEST_PERF: Lazy<RwLock<Option<PerformanceSnapshot>>> = Lazy::new(|| RwLock::new(None));
static LATEST_PROCS: Lazy<RwLock<Vec<ProcessInfo>>> = Lazy::new(|| RwLock::new(Vec::new()));
static STARTED: AtomicBool = AtomicBool::new(false);

struct StaticHostInfo {
    hostname: String,
    os_name: String,
    os_version: String,
    cpu_brand: String,
    cpu_cores: usize,
}

fn collect_static(sys: &System) -> StaticHostInfo {
    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "CPU".into());
    StaticHostInfo {
        hostname: System::host_name().unwrap_or_else(|| "Local PC".into()),
        os_name: System::name().unwrap_or_else(|| "Windows".into()),
        os_version: System::os_version().unwrap_or_default(),
        cpu_brand,
        cpu_cores: sys.cpus().len().max(1),
    }
}

fn proc_refresh_kind() -> ProcessRefreshKind {
    // Skip slow command-line/cwd/environ reads; reuse cached exe/user for existing PIDs.
    ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_disk_usage()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_user(UpdateKind::OnlyIfNotSet)
}

fn sample_once(
    sys: &mut System,
    networks: &mut Networks,
    static_info: &StaticHostInfo,
    prev: &mut Option<(u64, u64, u64, u64, Instant)>,
    refresh_net_list: bool,
) -> (PerformanceSnapshot, Vec<ProcessInfo>) {
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_refresh_kind());
    networks.refresh(refresh_net_list);

    let mut rx = 0u64;
    let mut tx = 0u64;
    for (_name, data) in networks.iter() {
        rx = rx.saturating_add(data.total_received());
        tx = tx.saturating_add(data.total_transmitted());
    }

    let mut read = 0u64;
    let mut write = 0u64;
    let mut procs = Vec::with_capacity(sys.processes().len());
    let cores = static_info.cpu_cores as f32;

    for (pid, proc) in sys.processes() {
        let d = proc.disk_usage();
        read = read.saturating_add(d.total_read_bytes);
        write = write.saturating_add(d.total_written_bytes);
        // Normalize per-process CPU usage against logical core count (matches Windows Task Manager 0-100%)
        let cpu = (proc.cpu_usage() / cores).clamp(0.0, 100.0);
        procs.push(ProcessInfo {
            pid: pid.as_u32(),
            name: proc.name().to_string_lossy().to_string(),
            cpu_usage: cpu,
            memory_bytes: proc.memory(),
            virtual_memory_bytes: proc.virtual_memory(),
            disk_read_bytes: d.total_read_bytes,
            disk_write_bytes: d.total_written_bytes,
            status: format!("{:?}", proc.status()),
            user: proc
                .user_id()
                .map(|u| u.to_string())
                .unwrap_or_else(|| "-".into()),
            path: proc.exe().map(|p| p.to_string_lossy().to_string()),
            parent_pid: proc.parent().map(|p| p.as_u32()),
            thread_count: 0,
            start_time: Some(proc.start_time()),
            elevated: false,
        });
    }

    procs.sort_unstable_by(|a, b| {
        b.cpu_usage
            .partial_cmp(&a.cpu_usage)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
    });

    let now = Instant::now();
    let (rx_rate, tx_rate, read_rate, write_rate) = if let Some((prx, ptx, pr, pw, pat)) = *prev {
        let secs = now.duration_since(pat).as_secs_f64().max(0.2);
        (
            ((rx.saturating_sub(prx)) as f64 / secs) as u64,
            ((tx.saturating_sub(ptx)) as f64 / secs) as u64,
            ((read.saturating_sub(pr)) as f64 / secs) as u64,
            ((write.saturating_sub(pw)) as f64 / secs) as u64,
        )
    } else {
        (0, 0, 0, 0)
    };
    *prev = Some((rx, tx, read, write, now));

    let snap = PerformanceSnapshot {
        cpu_usage: sys.global_cpu_usage(),
        cpu_cores: static_info.cpu_cores,
        frequency_mhz: sys.cpus().first().map(|c| c.frequency()).filter(|&f| f > 0),
        memory_total: sys.total_memory(),
        memory_used: sys.used_memory(),
        memory_available: sys.available_memory(),
        swap_total: sys.total_swap(),
        swap_used: sys.used_swap(),
        disk_read_bytes_per_sec: read_rate,
        disk_write_bytes_per_sec: write_rate,
        network_rx_bytes_per_sec: rx_rate,
        network_tx_bytes_per_sec: tx_rate,
        process_count: procs.len(),
        uptime_seconds: System::uptime(),
        hostname: static_info.hostname.clone(),
        os_name: static_info.os_name.clone(),
        os_version: static_info.os_version.clone(),
        cpu_brand: static_info.cpu_brand.clone(),
    };

    (snap, procs)
}

/// Starts the single dedicated background telemetry engine (1000ms cadence).
/// Feeds both `get_performance()` and `list_processes()` in < 0.1ms and emits `telemetry-tick`.
pub fn start_telemetry_engine(app: AppHandle) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("kyrus-telemetry".into())
        .spawn(move || {
            let mut sys = System::new();
            sys.refresh_cpu_all();
            sys.refresh_memory();
            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_refresh_kind());
            let mut networks = Networks::new_with_refreshed_list();
            let static_info = collect_static(&sys);
            let mut prev = None;
            let mut tick_idx: u64 = 0;

            // Brief 200ms warmup so the very first CPU delta is real (not 0%).
            std::thread::sleep(Duration::from_millis(200));

            loop {
                let refresh_net_list = tick_idx % 10 == 0;
                tick_idx = tick_idx.wrapping_add(1);

                let (snap, procs) =
                    sample_once(&mut sys, &mut networks, &static_info, &mut prev, refresh_net_list);

                let top_processes: Vec<ProcessInfo> = procs.iter().take(6).cloned().collect();
                *LATEST_PERF.write() = Some(snap.clone());
                *LATEST_PROCS.write() = procs;

                let _ = app.emit(
                    "telemetry-tick",
                    TelemetryTick {
                        perf: snap,
                        top_processes,
                    },
                );

                std::thread::sleep(Duration::from_millis(1000));
            }
        });
}

/// Instant (< 0.05 ms) snapshot from the live background telemetry engine.
pub fn snapshot() -> PerformanceSnapshot {
    if let Some(snap) = LATEST_PERF.read().clone() {
        return snap;
    }
    // Cold fallback if called before the first 200ms warmup completes
    let mut sys = System::new();
    sys.refresh_cpu_all();
    sys.refresh_memory();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_refresh_kind());
    let mut networks = Networks::new_with_refreshed_list();
    let static_info = collect_static(&sys);
    let mut prev = None;
    let (snap, procs) = sample_once(&mut sys, &mut networks, &static_info, &mut prev, false);
    *LATEST_PERF.write() = Some(snap.clone());
    *LATEST_PROCS.write() = procs;
    snap
}

/// Instant (< 0.1 ms) live process list from the telemetry engine.
pub fn latest_processes() -> Vec<ProcessInfo> {
    {
        let r = LATEST_PROCS.read();
        if !r.is_empty() {
            return r.clone();
        }
    }
    let _ = snapshot();
    LATEST_PROCS.read().clone()
}

/// Immediately prune terminated PIDs from the live cache so the UI updates instantly.
pub fn prune_pids(pids: &[u32]) {
    if pids.is_empty() {
        return;
    }
    let mut w = LATEST_PROCS.write();
    w.retain(|p| !pids.contains(&p.pid));
    if let Some(perf) = LATEST_PERF.write().as_mut() {
        perf.process_count = w.len();
    }
}
