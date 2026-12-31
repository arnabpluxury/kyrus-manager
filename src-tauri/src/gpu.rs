use crate::cache::TimedCache;
use once_cell::sync::Lazy;
use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub adapter_ram_bytes: Option<u64>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub video_processor: Option<String>,
    pub status: Option<String>,
    pub pnp_device_id: Option<String>,
    pub vendor: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NvidiaSnapshot {
    pub available: bool,
    pub raw: String,
    pub gpus: Vec<NvidiaGpu>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NvidiaGpu {
    pub index: String,
    pub name: String,
    pub utilization_gpu: Option<String>,
    pub utilization_mem: Option<String>,
    pub memory_total: Option<String>,
    pub memory_used: Option<String>,
    pub temperature: Option<String>,
    pub power_draw: Option<String>,
    pub power_limit: Option<String>,
    pub fan_speed: Option<String>,
    pub clocks_graphics: Option<String>,
}

static GPU_CACHE: Lazy<TimedCache<Vec<GpuInfo>>> =
    Lazy::new(|| TimedCache::new(Duration::from_secs(120)));

static NVIDIA_CACHE: Lazy<TimedCache<NvidiaSnapshot>> =
    Lazy::new(|| TimedCache::new(Duration::from_millis(1500)));

fn detect_vendor(name: &str, pnp: Option<&str>) -> String {
    let hay = format!("{} {}", name, pnp.unwrap_or("")).to_lowercase();
    if hay.contains("nvidia") || hay.contains("ven_10de") {
        "NVIDIA".into()
    } else if hay.contains("amd") || hay.contains("radeon") || hay.contains("ven_1002") {
        "AMD".into()
    } else if hay.contains("intel") || hay.contains("ven_8086") {
        "Intel".into()
    } else {
        "Unknown".into()
    }
}

/// Native Windows Registry Display Class reader (< 1 ms vs ~1200 ms PowerShell Get-CimInstance).
/// Also reads 64-bit `HardwareInformation.qwMemorySize` so GPUs with > 4 GB VRAM report exact size!
#[cfg(windows)]
fn list_gpus_native() -> Vec<GpuInfo> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(cls) = hklm.open_subkey(
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}",
    ) else {
        return vec![];
    };

    let mut out = Vec::new();
    for sub in cls.enum_keys().filter_map(|k| k.ok()) {
        if sub.len() != 4 || !sub.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(key) = cls.open_subkey(&sub) else {
            continue;
        };
        let name: String = match key.get_value::<String, _>("DriverDesc") {
            Ok(n) if !n.is_empty() => n,
            _ => continue,
        };
        let pnp: Option<String> = key.get_value("MatchingDeviceId").ok();
        let driver_version: Option<String> = key.get_value("DriverVersion").ok();
        let driver_date: Option<String> = key.get_value("DriverDate").ok();
        let video_processor: Option<String> = key
            .get_value("HardwareInformation.ChipType")
            .ok()
            .or_else(|| key.get_value("HardwareInformation.AdapterString").ok());

        let vram: Option<u64> = key
            .get_value::<u64, _>("HardwareInformation.qwMemorySize")
            .ok()
            .or_else(|| {
                key.get_raw_value("HardwareInformation.MemorySize")
                    .ok()
                    .and_then(|v| {
                        if v.bytes.len() >= 8 {
                            Some(u64::from_le_bytes(v.bytes[..8].try_into().ok()?))
                        } else if v.bytes.len() >= 4 {
                            Some(u32::from_le_bytes(v.bytes[..4].try_into().ok()?) as u64)
                        } else {
                            None
                        }
                    })
            });

        let vendor = detect_vendor(&name, pnp.as_deref());
        out.push(GpuInfo {
            name,
            adapter_ram_bytes: vram.filter(|&b| b > 0),
            driver_version,
            driver_date,
            video_processor,
            status: Some("OK".into()),
            pnp_device_id: pnp,
            vendor,
        });
    }
    out
}

#[cfg(not(windows))]
fn list_gpus_native() -> Vec<GpuInfo> {
    vec![]
}

pub fn list_gpus() -> Vec<GpuInfo> {
    GPU_CACHE.get_or_compute(list_gpus_native)
}

pub fn nvidia_snapshot() -> NvidiaSnapshot {
    NVIDIA_CACHE.get_or_compute(query_nvidia_smi)
}

fn query_nvidia_smi() -> NvidiaSnapshot {
    let out = match crate::shellutil::run_hidden(
        "nvidia-smi",
        &[
            "--query-gpu=index,name,utilization.gpu,utilization.memory,memory.total,memory.used,temperature.gpu,power.draw,power.limit,fan.speed,clocks.current.graphics",
            "--format=csv,noheader,nounits",
        ],
    ) {
        Ok(o) => o,
        Err(_) => {
            return NvidiaSnapshot {
                available: false,
                raw: "nvidia-smi not found".into(),
                gpus: vec![],
            };
        }
    };
    let raw = String::from_utf8_lossy(&out.stdout).to_string();
    if !out.status.success() {
        return NvidiaSnapshot {
            available: false,
            raw: String::from_utf8_lossy(&out.stderr).to_string(),
            gpus: vec![],
        };
    }

    let gpus: Vec<NvidiaGpu> = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            NvidiaGpu {
                index: parts.first().unwrap_or(&"0").to_string(),
                name: parts.get(1).unwrap_or(&"").to_string(),
                utilization_gpu: parts.get(2).map(|s| s.to_string()),
                utilization_mem: parts.get(3).map(|s| s.to_string()),
                memory_total: parts.get(4).map(|s| s.to_string()),
                memory_used: parts.get(5).map(|s| s.to_string()),
                temperature: parts.get(6).map(|s| s.to_string()),
                power_draw: parts.get(7).map(|s| s.to_string()),
                power_limit: parts.get(8).map(|s| s.to_string()),
                fan_speed: parts.get(9).map(|s| s.to_string()),
                clocks_graphics: parts.get(10).map(|s| s.to_string()),
            }
        })
        .collect();

    NvidiaSnapshot {
        available: !gpus.is_empty(),
        raw,
        gpus,
    }
}
