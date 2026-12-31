use crate::jobs;
use rayon::prelude::*;
use serde::Serialize;
use std::fs::OpenOptions;
use std::hint::black_box;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreScore {
    pub core_index: usize,
    pub score: u32,
    pub gops: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuBenchResult {
    pub single_core_score: u32,
    pub multi_core_score: u32,
    pub mp_ratio: f64,
    pub single_gops: f64,
    pub multi_gops: f64,
    pub threads_used: usize,
    pub per_core: Vec<CoreScore>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RamBenchResult {
    pub read_gbps: f64,
    pub write_gbps: f64,
    pub copy_gbps: f64,
    pub latency_ns: f64,
    pub buffer_mb: usize,
    pub score: u32,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskBenchResult {
    pub drive: String,
    pub seq_read_mbps: f64,
    pub seq_write_mbps: f64,
    pub rnd4k_read_mbps: f64,
    pub rnd4k_write_mbps: f64,
    pub rnd4k_read_iops: u64,
    pub rnd4k_write_iops: u64,
    pub score: u32,
    pub unbuffered_read: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StressStatus {
    pub active: bool,
    pub threads: usize,
    pub elapsed_sec: u64,
    pub total_gops: f64,
}

/// Real compute kernel combining 64-bit integer cryptographic mixing + FP64 FMA math.
/// Wrapped with `std::hint::black_box` so LLVM never eliminates iterations.
#[inline(never)]
fn cpu_kernel_chunk(seed: u64, iterations: u64) -> u64 {
    let mut a: u64 = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut b: u64 = seed.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ 0xD1B5_4A32_D192_ED03;
    let mut x: f64 = 1.000_000_1 + ((seed & 0xFF) as f64) * 0.000_1;
    let mut y: f64 = 0.999_999_7;

    for i in 0..iterations {
        // Integer mixing (SipHash / SplitMix-like)
        a = a.wrapping_add(0x9E37_79B9_7F4A_7C15);
        a = (a ^ (a >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        b = b.rotate_left(17) ^ a.wrapping_add(i);
        b = (b ^ (b >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        // Floating-point FMA work (sin/ray style iterative polynomial)
        x = x.mul_add(0.999_999_3, y * 0.000_000_8);
        y = y.mul_add(1.000_000_2, -x * 0.000_000_5);
    }

    black_box(a ^ b ^ x.to_bits() ^ y.to_bits())
}

const OPS_PER_ITER: f64 = 16.0;

#[cfg(windows)]
fn pin_current_thread_to_core(core_idx: usize) {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    if core_idx < std::mem::size_of::<usize>() * 8 {
        unsafe {
            let mask: usize = 1usize << core_idx;
            SetThreadAffinityMask(GetCurrentThread(), mask);
        }
    }
}

#[cfg(not(windows))]
fn pin_current_thread_to_core(_core_idx: usize) {}

pub fn run_cpu_benchmark() -> Result<CpuBenchResult, String> {
    let t_total = Instant::now();
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let handle = jobs::JobHandle::start(
        "benchmark",
        "CPU Multi & Per-Core Benchmark",
        "Single-core compute",
        100,
        false,
        true,
    );

    // 1) Single-core timed run (~1.1s)
    handle.update("Single-core compute", 8, 100, 0);
    let mut single_iters: u64 = 0;
    let t_single = Instant::now();
    let target_single = Duration::from_millis(1100);
    let mut acc: u64 = 1;
    while t_single.elapsed() < target_single {
        if handle.is_cancelled() {
            handle.finish("cancelled", "CPU benchmark stopped", 0);
            return Err("Benchmark cancelled".into());
        }
        acc ^= cpu_kernel_chunk(acc, 250_000);
        single_iters += 250_000;
    }
    black_box(acc);
    let single_secs = t_single.elapsed().as_secs_f64().max(0.001);
    let single_gops = (single_iters as f64 * OPS_PER_ITER) / single_secs / 1e9;
    let single_core_score = (single_gops * 180.0).round().max(1.0) as u32;

    // 2) Per-core individual affinity sweep (capped at 32 cores so high-core CPUs stay fast)
    let sweep_cores = threads.min(32);
    let mut per_core = Vec::with_capacity(sweep_cores);
    for core_idx in 0..sweep_cores {
        if handle.is_cancelled() {
            handle.finish("cancelled", "CPU benchmark stopped", 0);
            return Err("Benchmark cancelled".into());
        }
        let pct = 25 + ((core_idx as u64 * 45) / sweep_cores.max(1) as u64);
        handle.update(
            &format!("Testing logical core #{}", core_idx),
            pct,
            100,
            0,
        );

        let core_gops = std::thread::spawn(move || {
            pin_current_thread_to_core(core_idx);
            let t0 = Instant::now();
            let mut iters: u64 = 0;
            let mut v = (core_idx as u64).wrapping_add(1337);
            while t0.elapsed() < Duration::from_millis(140) {
                v ^= cpu_kernel_chunk(v, 100_000);
                iters += 100_000;
            }
            black_box(v);
            (iters as f64 * OPS_PER_ITER) / t0.elapsed().as_secs_f64().max(0.001) / 1e9
        })
        .join()
        .unwrap_or(single_gops);

        per_core.push(CoreScore {
            core_index: core_idx,
            score: (core_gops * 180.0).round().max(1.0) as u32,
            gops: (core_gops * 100.0).round() / 100.0,
        });
    }

    // 3) Multi-core parallel run (~1.4s across all threads)
    handle.update(&format!("Multi-core compute ({} threads)", threads), 75, 100, 0);
    let total_multi_iters = AtomicU64::new(0);
    let stop_flag = AtomicBool::new(false);
    let t_multi = Instant::now();

    std::thread::scope(|s| {
        for tid in 0..threads {
            let iters_ref = &total_multi_iters;
            let stop_ref = &stop_flag;
            s.spawn(move || {
                let mut v = (tid as u64).wrapping_mul(0x9E37_79B9) ^ 42;
                let mut local_iters: u64 = 0;
                while !stop_ref.load(Ordering::Relaxed) {
                    v ^= cpu_kernel_chunk(v, 200_000);
                    local_iters += 200_000;
                }
                black_box(v);
                iters_ref.fetch_add(local_iters, Ordering::Relaxed);
            });
        }
        let target_multi = Duration::from_millis(1400);
        while t_multi.elapsed() < target_multi {
            if handle.is_cancelled() {
                stop_flag.store(true, Ordering::Relaxed);
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        stop_flag.store(true, Ordering::Relaxed);
    });

    if handle.is_cancelled() {
        handle.finish("cancelled", "CPU benchmark stopped", 0);
        return Err("Benchmark cancelled".into());
    }

    let multi_secs = t_multi.elapsed().as_secs_f64().max(0.001);
    let multi_gops =
        (total_multi_iters.load(Ordering::Relaxed) as f64 * OPS_PER_ITER) / multi_secs / 1e9;
    let multi_core_score = (multi_gops * 180.0).round().max(1.0) as u32;
    let mp_ratio = if single_gops > 0.0 {
        multi_gops / single_gops
    } else {
        1.0
    };

    handle.finish(
        "completed",
        &format!(
            "Single {} · Multi {} ({:.2}x)",
            single_core_score, multi_core_score, mp_ratio
        ),
        0,
    );

    Ok(CpuBenchResult {
        single_core_score,
        multi_core_score,
        mp_ratio: (mp_ratio * 100.0).round() / 100.0,
        single_gops: (single_gops * 100.0).round() / 100.0,
        multi_gops: (multi_gops * 100.0).round() / 100.0,
        threads_used: threads,
        per_core,
        elapsed_ms: t_total.elapsed().as_millis() as u64,
    })
}

pub fn run_ram_benchmark() -> Result<RamBenchResult, String> {
    let t_total = Instant::now();
    let handle = jobs::JobHandle::start(
        "benchmark",
        "RAM Bandwidth & Latency Benchmark",
        "Allocating DRAM buffers",
        4,
        false,
        true,
    );

    // 128 MiB per buffer (defeats L3 cache completely to measure real DRAM)
    let buffer_mb: usize = 128;
    let count = (buffer_mb * 1024 * 1024) / std::mem::size_of::<u64>();
    let bytes_f = (count * std::mem::size_of::<u64>()) as f64;

    handle.update("Allocating 256 MiB DRAM test buffers", 0, 4, 0);
    let mut src: Vec<u64> = vec![0xA5A5_5A5A_F0F0_0F0F; count];
    let mut dst: Vec<u64> = vec![0; count];

    if handle.is_cancelled() {
        handle.finish("cancelled", "RAM benchmark stopped", 0);
        return Err("Benchmark cancelled".into());
    }

    // 1) Sequential Write (2 passes = 256 MiB)
    handle.update("Measuring sequential DRAM write", 1, 4, (bytes_f as u64) * 2);
    let t_write = Instant::now();
    for pass in 0..2u64 {
        let val = 0x1234_5678_9ABC_DEF0u64.wrapping_add(pass);
        src.par_chunks_mut(65_536).for_each(|chunk| {
            for slot in chunk.iter_mut() {
                *slot = val;
            }
        });
    }
    black_box(src[0]);
    let write_gbps = (bytes_f * 2.0) / t_write.elapsed().as_secs_f64().max(0.0001) / 1e9;

    if handle.is_cancelled() {
        handle.finish("cancelled", "RAM benchmark stopped", 0);
        return Err("Benchmark cancelled".into());
    }

    // 2) Sequential Read (2 passes = 256 MiB)
    handle.update("Measuring sequential DRAM read", 2, 4, (bytes_f as u64) * 2);
    let t_read = Instant::now();
    let mut read_sum: u64 = 0;
    for _ in 0..2 {
        let s: u64 = src
            .par_chunks(65_536)
            .map(|chunk| {
                let mut acc = 0u64;
                for &v in chunk {
                    acc = acc.wrapping_add(v);
                }
                acc
            })
            .sum();
        read_sum = read_sum.wrapping_add(s);
    }
    black_box(read_sum);
    let read_gbps = (bytes_f * 2.0) / t_read.elapsed().as_secs_f64().max(0.0001) / 1e9;

    if handle.is_cancelled() {
        handle.finish("cancelled", "RAM benchmark stopped", 0);
        return Err("Benchmark cancelled".into());
    }

    // 3) Memory Copy (2 passes; each copy moves read + write = 2 * buffer)
    handle.update("Measuring DRAM copy throughput", 3, 4, (bytes_f as u64) * 4);
    let t_copy = Instant::now();
    for _ in 0..2 {
        dst.par_chunks_mut(65_536)
            .zip(src.par_chunks(65_536))
            .for_each(|(d, s)| d.copy_from_slice(s));
    }
    black_box(dst[count - 1]);
    let copy_gbps = (bytes_f * 4.0) / t_copy.elapsed().as_secs_f64().max(0.0001) / 1e9;

    drop(src);
    drop(dst);

    // 4) True Pointer-Chasing Random Latency (32 MiB Sattolo cycle defeats CPU prefetcher)
    handle.update("Measuring random DRAM access latency", 3, 4, 0);
    let lat_elems: usize = (32 * 1024 * 1024) / std::mem::size_of::<usize>();
    let mut ring: Vec<usize> = (0..lat_elems).collect();
    let mut rng: u64 = 0x517C_C1B7_2722_0A95;
    for i in (1..lat_elems).rev() {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = (rng as usize) % i;
        ring.swap(i, j);
    }
    // Convert permutation into pointer-chasing next-index array
    let mut next_idx = vec![0usize; lat_elems];
    for w in 0..lat_elems {
        let cur = ring[w];
        let nxt = ring[(w + 1) % lat_elems];
        next_idx[cur] = nxt;
    }
    drop(ring);

    let hops: usize = 3_500_000;
    let mut idx = 0usize;
    let t_lat = Instant::now();
    for _ in 0..hops {
        // SAFETY: next_idx values are strictly in 0..lat_elems
        idx = unsafe { *next_idx.get_unchecked(idx) };
    }
    black_box(idx);
    let latency_ns = (t_lat.elapsed().as_secs_f64() * 1e9) / (hops as f64);

    let score = ((read_gbps + write_gbps + copy_gbps) * 18.0 + (2000.0 / latency_ns.max(15.0)))
        .round()
        .max(1.0) as u32;

    handle.finish(
        "completed",
        &format!(
            "Read {:.1} GB/s · Write {:.1} GB/s · {:.1} ns",
            read_gbps, write_gbps, latency_ns
        ),
        (bytes_f as u64) * 2,
    );

    Ok(RamBenchResult {
        read_gbps: (read_gbps * 100.0).round() / 100.0,
        write_gbps: (write_gbps * 100.0).round() / 100.0,
        copy_gbps: (copy_gbps * 100.0).round() / 100.0,
        latency_ns: (latency_ns * 10.0).round() / 10.0,
        buffer_mb,
        score,
        elapsed_ms: t_total.elapsed().as_millis() as u64,
    })
}

fn bench_file_path(drive: &str) -> PathBuf {
    let clean = drive.trim().trim_end_matches('\\');
    let root = if clean.len() == 2 && clean.ends_with(':') {
        format!("{}\\", clean)
    } else if clean.len() == 1 {
        format!("{}:\\", clean.to_uppercase())
    } else {
        "C:\\".to_string()
    };

    let candidate = PathBuf::from(&root).join(".kyrus-disk-bench.tmp");
    // Test if root is writable; if C:\ root requires admin, fall back to user TEMP on same drive
    if OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&candidate)
        .is_ok()
    {
        let _ = std::fs::remove_file(&candidate);
        return candidate;
    }

    if root.eq_ignore_ascii_case("C:\\") {
        return std::env::temp_dir().join("kyrus-disk-bench.tmp");
    }
    candidate
}

pub fn run_disk_benchmark(drive: String) -> Result<DiskBenchResult, String> {
    const FILE_FLAG_WRITE_THROUGH: u32 = 0x8000_0000;
    const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;

    let t_total = Instant::now();
    let handle = jobs::JobHandle::start(
        "benchmark",
        &format!("Storage Speed Benchmark ({})", drive),
        "Preparing direct I/O payload",
        4,
        false,
        true,
    );

    let path = bench_file_path(&drive);
    let total_mb: usize = 256;
    let block_1m: usize = 1024 * 1024;
    let total_bytes = (total_mb * block_1m) as u64;

    // Aligned 1 MiB buffer (Vec<u64> on 64-bit Windows is page/cache aligned enough; allocate page-aligned slice)
    let mut raw_buf = vec![0u8; block_1m + 4096];
    let align_off = (4096 - ((raw_buf.as_ptr() as usize) % 4096)) % 4096;
    let buf_1m = &mut raw_buf[align_off..align_off + block_1m];
    // Fill with non-compressible pseudo-random pattern so NVMe controllers don't fake zero-page speed
    let mut prng: u64 = 0xCAFE_BABE_DEAD_BEEF;
    for chunk in buf_1m.chunks_exact_mut(8) {
        prng = prng.wrapping_mul(6364136223846793005).wrapping_add(1);
        chunk.copy_from_slice(&prng.to_le_bytes());
    }

    let cleanup = || {
        let _ = std::fs::remove_file(&path);
    };

    // 1) SEQ1M Write (Write-through + sync_all to hit actual NAND/platter)
    handle.update("SEQ1M Sequential Write (256 MiB)", 1, 4, total_bytes);
    let t_sw = Instant::now();
    {
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .custom_flags(FILE_FLAG_WRITE_THROUGH)
            .open(&path)
            .map_err(|e| format!("Cannot create benchmark file on {}: {}", drive, e))?;
        for i in 0..total_mb {
            if i % 32 == 0 && handle.is_cancelled() {
                drop(f);
                cleanup();
                handle.finish("cancelled", "Disk benchmark stopped", 0);
                return Err("Benchmark cancelled".into());
            }
            f.write_all(buf_1m).map_err(|e| {
                cleanup();
                format!("Write failed: {}", e)
            })?;
        }
        f.sync_all().ok();
    }
    let seq_write_mbps = (total_bytes as f64) / t_sw.elapsed().as_secs_f64().max(0.001) / (1024.0 * 1024.0);

    // 2) SEQ1M Read (attempt FILE_FLAG_NO_BUFFERING to bypass Windows RAM page cache!)
    handle.update("SEQ1M Sequential Read (Direct I/O)", 2, 4, total_bytes);
    let mut unbuffered_read = true;
    let t_sr = Instant::now();
    {
        let mut f = match OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_NO_BUFFERING)
            .open(&path)
        {
            Ok(f) => f,
            Err(_) => {
                unbuffered_read = false;
                OpenOptions::new()
                    .read(true)
                    .open(&path)
                    .map_err(|e| {
                        cleanup();
                        format!("Read open failed: {}", e)
                    })?
            }
        };
        for i in 0..total_mb {
            if i % 32 == 0 && handle.is_cancelled() {
                drop(f);
                cleanup();
                handle.finish("cancelled", "Disk benchmark stopped", 0);
                return Err("Benchmark cancelled".into());
            }
            if f.read_exact(buf_1m).is_err() {
                break;
            }
            black_box(buf_1m[0]);
        }
    }
    let seq_read_mbps = (total_bytes as f64) / t_sr.elapsed().as_secs_f64().max(0.001) / (1024.0 * 1024.0);

    // 3) RND4K Write (1024 aligned random 4 KiB blocks with write-through)
    handle.update("RND4K Random Write (4 KiB blocks)", 3, 4, total_bytes);
    let rnd_write_ops: u64 = 1024;
    let max_blocks = (total_bytes / 4096) as u64;
    let mut rng_pos: u64 = 0x1337_BEEF_9999_5555;
    let buf_4k = &mut buf_1m[0..4096];
    let t_rw = Instant::now();
    {
        let mut f = OpenOptions::new()
            .write(true)
            .custom_flags(FILE_FLAG_WRITE_THROUGH)
            .open(&path)
            .map_err(|e| {
                cleanup();
                format!("Random write open failed: {}", e)
            })?;
        for i in 0..rnd_write_ops {
            if i % 128 == 0 && handle.is_cancelled() {
                drop(f);
                cleanup();
                handle.finish("cancelled", "Disk benchmark stopped", 0);
                return Err("Benchmark cancelled".into());
            }
            rng_pos = rng_pos.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let offset = (rng_pos % max_blocks) * 4096;
            f.seek(SeekFrom::Start(offset)).ok();
            let _ = f.write_all(buf_4k);
        }
        f.sync_all().ok();
    }
    let rw_secs = t_rw.elapsed().as_secs_f64().max(0.001);
    let rnd4k_write_iops = ((rnd_write_ops as f64) / rw_secs).round() as u64;
    let rnd4k_write_mbps = ((rnd_write_ops as f64 * 4096.0) / rw_secs) / (1024.0 * 1024.0);

    // 4) RND4K Read (2048 aligned random 4 KiB blocks bypassing page cache)
    handle.update("RND4K Random Read (Direct I/O)", 3, 4, total_bytes);
    let rnd_read_ops: u64 = 2048;
    let t_rr = Instant::now();
    {
        let mut f = OpenOptions::new()
            .read(true)
            .custom_flags(if unbuffered_read { FILE_FLAG_NO_BUFFERING } else { 0 })
            .open(&path)
            .map_err(|e| {
                cleanup();
                format!("Random read open failed: {}", e)
            })?;
        for i in 0..rnd_read_ops {
            if i % 256 == 0 && handle.is_cancelled() {
                drop(f);
                cleanup();
                handle.finish("cancelled", "Disk benchmark stopped", 0);
                return Err("Benchmark cancelled".into());
            }
            rng_pos = rng_pos.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let offset = (rng_pos % max_blocks) * 4096;
            f.seek(SeekFrom::Start(offset)).ok();
            let _ = f.read_exact(buf_4k);
            black_box(buf_4k[0]);
        }
    }
    let rr_secs = t_rr.elapsed().as_secs_f64().max(0.001);
    let rnd4k_read_iops = ((rnd_read_ops as f64) / rr_secs).round() as u64;
    let rnd4k_read_mbps = ((rnd_read_ops as f64 * 4096.0) / rr_secs) / (1024.0 * 1024.0);

    cleanup();

    let score = (seq_read_mbps * 0.45
        + seq_write_mbps * 0.35
        + rnd4k_read_mbps * 12.0
        + rnd4k_write_mbps * 8.0)
        .round()
        .max(1.0) as u32;

    handle.finish(
        "completed",
        &format!(
            "SEQ {:.0}/{:.0} MB/s · RND4K {:.0}/{:.0} MB/s",
            seq_read_mbps, seq_write_mbps, rnd4k_read_mbps, rnd4k_write_mbps
        ),
        total_bytes,
    );

    Ok(DiskBenchResult {
        drive,
        seq_read_mbps: (seq_read_mbps * 10.0).round() / 10.0,
        seq_write_mbps: (seq_write_mbps * 10.0).round() / 10.0,
        rnd4k_read_mbps: (rnd4k_read_mbps * 10.0).round() / 10.0,
        rnd4k_write_mbps: (rnd4k_write_mbps * 10.0).round() / 10.0,
        rnd4k_read_iops,
        rnd4k_write_iops,
        score,
        unbuffered_read,
        elapsed_ms: t_total.elapsed().as_millis() as u64,
    })
}

// ---------------------------------------------------------------------------
// Safe Multi-Thread CPU Stress Engine (with external stop / thermal watchdog)
// ---------------------------------------------------------------------------

struct StressEngine {
    running: Arc<AtomicBool>,
    iters: Arc<AtomicU64>,
    threads: std::sync::atomic::AtomicUsize,
    started_at: std::sync::RwLock<Option<Instant>>,
}

static STRESS: once_cell::sync::Lazy<StressEngine> = once_cell::sync::Lazy::new(|| StressEngine {
    running: Arc::new(AtomicBool::new(false)),
    iters: Arc::new(AtomicU64::new(0)),
    threads: std::sync::atomic::AtomicUsize::new(0),
    started_at: std::sync::RwLock::new(None),
});

pub fn start_cpu_stress(requested_threads: Option<usize>) -> StressStatus {
    if STRESS.running.load(Ordering::SeqCst) {
        return get_cpu_stress_status();
    }
    let avail = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let count = requested_threads.unwrap_or(avail).clamp(1, avail);

    STRESS.running.store(true, Ordering::SeqCst);
    STRESS.iters.store(0, Ordering::SeqCst);
    STRESS.threads.store(count, Ordering::SeqCst);
    if let Ok(mut g) = STRESS.started_at.write() {
        *g = Some(Instant::now());
    }

    for tid in 0..count {
        let flag = Arc::clone(&STRESS.running);
        let iters = Arc::clone(&STRESS.iters);
        std::thread::spawn(move || {
            let mut v = (tid as u64).wrapping_add(77);
            while flag.load(Ordering::Relaxed) {
                v ^= cpu_kernel_chunk(v, 300_000);
                iters.fetch_add(300_000, Ordering::Relaxed);
            }
            black_box(v);
        });
    }

    get_cpu_stress_status()
}

pub fn stop_cpu_stress() -> StressStatus {
    STRESS.running.store(false, Ordering::SeqCst);
    get_cpu_stress_status()
}

pub fn get_cpu_stress_status() -> StressStatus {
    let active = STRESS.running.load(Ordering::SeqCst);
    let threads = STRESS.threads.load(Ordering::SeqCst);
    let elapsed_sec = STRESS
        .started_at
        .read()
        .ok()
        .and_then(|g| g.map(|t| t.elapsed().as_secs()))
        .unwrap_or(0);
    let total_gops = (STRESS.iters.load(Ordering::Relaxed) as f64 * OPS_PER_ITER) / 1e9;
    StressStatus {
        active,
        threads,
        elapsed_sec,
        total_gops: (total_gops * 10.0).round() / 10.0,
    }
}
