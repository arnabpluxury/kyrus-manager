//! Comprehensive Hardware Diagnostics & Live Sensors Engine:
//! Replaces CPU-Z, GPU-Z, CrystalDiskInfo, HWMonitor, and DxDiag inside Kyrus Manager.

use crate::cache::TimedCache;
use crate::shellutil;
use crate::silicon_specs::{inspect_cpu_silicon, inspect_gpuz_deep, CpuSiliconDetails, GpuZDeepSpec};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuZSpec {
    pub name: String,
    pub vendor: String,
    pub caption: String,
    pub socket: String,
    pub architecture: String,
    pub physical_cores: u32,
    pub logical_threads: u32,
    pub base_clock_mhz: u32,
    pub current_clock_mhz: u32,
    pub l2_cache_kb: u32,
    pub l3_cache_kb: u32,
    pub voltage_v: Option<f64>,
    pub virtualization: bool,
    pub instructions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MainboardSpec {
    pub manufacturer: String,
    pub product: String,
    pub version: String,
    pub serial: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub smbios_version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RamStick {
    pub slot: String,
    pub bank: String,
    pub manufacturer: String,
    pub part_number: String,
    pub capacity_bytes: u64,
    pub speed_mhz: u32,
    pub configured_mhz: u32,
    pub memory_type: String,
    pub form_factor: String,
    pub voltage_mv: Option<u32>,
    pub serial_number: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskHealthInfo {
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub bus_type: String,
    pub media_type: String,
    pub size_bytes: u64,
    pub health_status: String,
    pub operational_status: String,
    pub temperature_c: Option<i32>,
    pub temperature_max_c: Option<i32>,
    pub wear_percent: Option<u32>,
    pub power_on_hours: Option<u64>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundDeviceSpec {
    pub name: String,
    pub manufacturer: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySpec {
    pub name: String,
    pub vendor: String,
    pub video_processor: String,
    pub vram_bytes: Option<u64>,
    pub resolution: String,
    pub refresh_hz: Option<u32>,
    pub driver_version: String,
    pub driver_date: String,
    pub status: String,
    pub pnp_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareSuite {
    pub cpu: CpuZSpec,
    pub cpu_silicon: CpuSiliconDetails,
    pub gpuz: GpuZDeepSpec,
    pub mainboard: MainboardSpec,
    pub ram_sticks: Vec<RamStick>,
    pub ram_channel_mode: String,
    pub total_ram_bytes: u64,
    pub ram_slots_total: u32,
    pub disks: Vec<DiskHealthInfo>,
    pub displays: Vec<DisplaySpec>,
    pub sound_devices: Vec<SoundDeviceSpec>,
    pub directx_version: String,
    pub os_caption: String,
    pub os_build: String,
    pub pagefile_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorReading {
    pub id: String,
    pub group: String,
    pub name: String,
    pub kind: String, // "temp" | "clock" | "power" | "fan" | "load" | "voltage"
    pub unit: String,
    pub current: f64,
    pub min: f64,
    pub max: f64,
    pub warn_above: Option<f64>,
    pub crit_above: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorSnapshot {
    pub readings: Vec<SensorReading>,
    pub sources: Vec<String>,
    pub note: String,
}

static SUITE_CACHE: Lazy<TimedCache<HardwareSuite>> =
    Lazy::new(|| TimedCache::new(Duration::from_secs(120)));

static SENSOR_MINMAX: Lazy<Mutex<HashMap<String, (f64, f64)>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

static SENSOR_CACHE: Lazy<TimedCache<SensorSnapshot>> =
    Lazy::new(|| TimedCache::new(Duration::from_millis(1800)));

fn detect_cpu_instructions() -> Vec<String> {
    let mut flags = Vec::new();
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if std::arch::is_x86_feature_detected!("sse2") {
            flags.push("SSE2".into());
        }
        if std::arch::is_x86_feature_detected!("sse3") {
            flags.push("SSE3".into());
        }
        if std::arch::is_x86_feature_detected!("ssse3") {
            flags.push("SSSE3".into());
        }
        if std::arch::is_x86_feature_detected!("sse4.1") {
            flags.push("SSE4.1".into());
        }
        if std::arch::is_x86_feature_detected!("sse4.2") {
            flags.push("SSE4.2".into());
        }
        if std::arch::is_x86_feature_detected!("aes") {
            flags.push("AES-NI".into());
        }
        if std::arch::is_x86_feature_detected!("avx") {
            flags.push("AVX".into());
        }
        if std::arch::is_x86_feature_detected!("avx2") {
            flags.push("AVX2".into());
        }
        if std::arch::is_x86_feature_detected!("fma") {
            flags.push("FMA3".into());
        }
        if std::arch::is_x86_feature_detected!("sha") {
            flags.push("SHA".into());
        }
        if std::arch::is_x86_feature_detected!("avx512f") {
            flags.push("AVX-512".into());
        }
    }
    flags
}

fn detect_vendor_from_name(name: &str) -> String {
    let lo = name.to_lowercase();
    if lo.contains("intel") || lo.contains("genuineintel") {
        "Intel".into()
    } else if lo.contains("amd") || lo.contains("ryzen") || lo.contains("radeon") || lo.contains("authenticamd") {
        "AMD".into()
    } else if lo.contains("nvidia") || lo.contains("geforce") || lo.contains("rtx") || lo.contains("gtx") {
        "NVIDIA".into()
    } else if lo.contains("qualcomm") || lo.contains("snapdragon") || lo.contains("arm") {
        "ARM".into()
    } else {
        "Unknown".into()
    }
}

fn smbios_mem_type(code: u32) -> &'static str {
    match code {
        20 => "DDR",
        21 => "DDR2",
        24 => "DDR3",
        26 => "DDR4",
        27 => "LPDDR",
        28 => "LPDDR2",
        29 => "LPDDR3",
        30 => "LPDDR4",
        34 => "DDR5",
        35 => "LPDDR5",
        _ => "DDR",
    }
}

fn form_factor_label(code: u32) -> &'static str {
    match code {
        8 => "DIMM",
        12 => "SO-DIMM",
        13 => "SRIMM",
        _ => "DIMM",
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawSuite {
    cpu: Option<RawCpu>,
    board: Option<RawBoard>,
    bios: Option<RawBios>,
    ram: Option<Vec<RawRam>>,
    ram_slots: Option<u32>,
    disks: Option<Vec<RawDisk>>,
    displays: Option<Vec<RawDisp>>,
    sound: Option<Vec<RawSound>>,
    pagefile_mb: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawCpu {
    name: Option<String>,
    manufacturer: Option<String>,
    caption: Option<String>,
    socket: Option<String>,
    cores: Option<u32>,
    threads: Option<u32>,
    max_clock: Option<u32>,
    cur_clock: Option<u32>,
    l2: Option<u32>,
    l3: Option<u32>,
    voltage: Option<u32>,
    virt: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawBoard {
    manufacturer: Option<String>,
    product: Option<String>,
    version: Option<String>,
    serial: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawBios {
    manufacturer: Option<String>,
    version: Option<String>,
    release_date: Option<String>,
    smbios: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawRam {
    slot: Option<String>,
    bank: Option<String>,
    manufacturer: Option<String>,
    part: Option<String>,
    capacity: Option<u64>,
    speed: Option<u32>,
    cfg_speed: Option<u32>,
    mem_type: Option<u32>,
    form_factor: Option<u32>,
    voltage: Option<u32>,
    serial: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawDisk {
    model: Option<String>,
    serial: Option<String>,
    firmware: Option<String>,
    bus: Option<String>,
    media: Option<String>,
    size: Option<u64>,
    health: Option<String>,
    status: Option<String>,
    temp: Option<i32>,
    temp_max: Option<i32>,
    wear: Option<u32>,
    hours: Option<u64>,
    read_err: Option<u64>,
    write_err: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawDisp {
    name: Option<String>,
    video_proc: Option<String>,
    res_x: Option<u32>,
    res_y: Option<u32>,
    hz: Option<u32>,
    driver_ver: Option<String>,
    status: Option<String>,
    pnp: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawSound {
    name: Option<String>,
    manufacturer: Option<String>,
    status: Option<String>,
}

fn fetch_hardware_suite() -> Result<HardwareSuite, String> {
    // Single combined CIM query fetches CPU-Z + Mainboard + RAM SPD + CrystalDiskInfo SMART + DxDiag Display/Sound at once
    let script = r#"
$ErrorActionPreference='SilentlyContinue'
$c = Get-CimInstance Win32_Processor | Select-Object -First 1
$mb = Get-CimInstance Win32_BaseBoard | Select-Object -First 1
$bi = Get-CimInstance Win32_BIOS | Select-Object -First 1
$arr = Get-CimInstance Win32_PhysicalMemoryArray | Select-Object -First 1
$ram = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
  [PSCustomObject]@{
    Slot="$($_.DeviceLocator)"; Bank="$($_.BankLabel)"; Manufacturer=("$($_.Manufacturer)").Trim();
    Part=("$($_.PartNumber)").Trim(); Capacity=[uint64]$_.Capacity;
    Speed=[uint32]$_.Speed; CfgSpeed=[uint32]$_.ConfiguredClockSpeed;
    MemType=[uint32]$_.SMBIOSMemoryType; FormFactor=[uint32]$_.FormFactor;
    Voltage=[uint32]$_.ConfiguredVoltage; Serial=("$($_.SerialNumber)").Trim()
  }
})
$disks = @(Get-PhysicalDisk | ForEach-Object {
  $rel = $_ | Get-StorageReliabilityCounter -ErrorAction SilentlyContinue
  [PSCustomObject]@{
    Model="$($_.FriendlyName)"; Serial=("$($_.SerialNumber)").Trim(); Firmware="$($_.FirmwareVersion)";
    Bus="$($_.BusType)"; Media="$($_.MediaType)"; Size=[uint64]$_.Size;
    Health="$($_.HealthStatus)"; Status="$($_.OperationalStatus)";
    Temp=$(if($rel -and $rel.Temperature -gt 0){[int]$rel.Temperature}else{$null});
    TempMax=$(if($rel -and $rel.TemperatureMax -gt 0){[int]$rel.TemperatureMax}else{$null});
    Wear=$(if($rel -and $rel.Wear -ne $null){[uint32]$rel.Wear}else{$null});
    Hours=$(if($rel -and $rel.PowerOnHours -ne $null){[uint64]$rel.PowerOnHours}else{$null});
    ReadErr=$(if($rel -and $rel.ReadErrorsTotal -ne $null){[uint64]$rel.ReadErrorsTotal}else{$null});
    WriteErr=$(if($rel -and $rel.WriteErrorsTotal -ne $null){[uint64]$rel.WriteErrorsTotal}else{$null})
  }
})
$disp = @(Get-CimInstance Win32_VideoController | ForEach-Object {
  [PSCustomObject]@{
    Name="$($_.Name)"; VideoProc="$($_.VideoProcessor)";
    ResX=[uint32]$_.CurrentHorizontalResolution; ResY=[uint32]$_.CurrentVerticalResolution;
    Hz=[uint32]$_.CurrentRefreshRate; DriverVer="$($_.DriverVersion)";
    Status="$($_.Status)"; Pnp="$($_.PNPDeviceID)"
  }
})
$snd = @(Get-CimInstance Win32_SoundDevice | ForEach-Object {
  [PSCustomObject]@{ Name="$($_.Name)"; Manufacturer="$($_.Manufacturer)"; Status="$($_.Status)" }
})
$pf = (Get-CimInstance Win32_PageFileUsage | Measure-Object -Property AllocatedBaseSize -Sum).Sum
[PSCustomObject]@{
  Cpu=[PSCustomObject]@{
    Name=("$($c.Name)").Trim(); Manufacturer="$($c.Manufacturer)"; Caption="$($c.Caption)";
    Socket="$($c.SocketDesignation)"; Cores=[uint32]$c.NumberOfCores; Threads=[uint32]$c.NumberOfLogicalProcessors;
    MaxClock=[uint32]$c.MaxClockSpeed; CurClock=[uint32]$c.CurrentClockSpeed;
    L2=[uint32]$c.L2CacheSize; L3=[uint32]$c.L3CacheSize; Voltage=[uint32]$c.CurrentVoltage;
    Virt=[bool]$c.VirtualizationFirmwareEnabled
  }
  Board=[PSCustomObject]@{
    Manufacturer="$($mb.Manufacturer)"; Product="$($mb.Product)"; Version="$($mb.Version)"; Serial="$($mb.SerialNumber)"
  }
  Bios=[PSCustomObject]@{
    Manufacturer="$($bi.Manufacturer)"; Version="$($bi.SMBIOSBIOSVersion)";
    ReleaseDate=$(if($bi.ReleaseDate){$bi.ReleaseDate.ToString('yyyy-MM-dd')}else{''});
    Smbios="$($bi.SMBIOSMajorVersion).$($bi.SMBIOSMinorVersion)"
  }
  Ram=$ram
  RamSlots=[uint32]$arr.MemoryDevices
  Disks=$disks
  Displays=$disp
  Sound=$snd
  PagefileMb=[uint64]$pf
} | ConvertTo-Json -Depth 5 -Compress
"#;

    let text = shellutil::powershell_json(script)?;
    let raw: RawSuite = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let about = crate::winmgmt::system_about().ok();
    let reg_gpus = crate::gpu::list_gpus();

    let cpu_raw = raw.cpu;
    let cpu_name = cpu_raw
        .as_ref()
        .and_then(|c| c.name.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| about.as_ref().map(|a| a.processor.clone()))
        .unwrap_or_else(|| "Processor".into());
    let cpu_vendor = detect_vendor_from_name(
        &format!(
            "{} {}",
            cpu_name,
            cpu_raw
                .as_ref()
                .and_then(|c| c.manufacturer.as_deref())
                .unwrap_or("")
        ),
    );
    let voltage_v = cpu_raw
        .as_ref()
        .and_then(|c| c.voltage)
        .filter(|&v| v > 0 && v < 100)
        .map(|v| v as f64 / 10.0);

    let cpu = CpuZSpec {
        name: cpu_name,
        vendor: cpu_vendor,
        caption: cpu_raw
            .as_ref()
            .and_then(|c| c.caption.clone())
            .unwrap_or_default(),
        socket: cpu_raw
            .as_ref()
            .and_then(|c| c.socket.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "-".into()),
        architecture: std::env::var("PROCESSOR_ARCHITECTURE").unwrap_or_else(|_| "x64".into()),
        physical_cores: cpu_raw.as_ref().and_then(|c| c.cores).unwrap_or(0),
        logical_threads: cpu_raw.as_ref().and_then(|c| c.threads).unwrap_or(0),
        base_clock_mhz: cpu_raw.as_ref().and_then(|c| c.max_clock).unwrap_or(0),
        current_clock_mhz: cpu_raw.as_ref().and_then(|c| c.cur_clock).unwrap_or(0),
        l2_cache_kb: cpu_raw.as_ref().and_then(|c| c.l2).unwrap_or(0),
        l3_cache_kb: cpu_raw.as_ref().and_then(|c| c.l3).unwrap_or(0),
        voltage_v,
        virtualization: cpu_raw.as_ref().and_then(|c| c.virt).unwrap_or(false),
        instructions: detect_cpu_instructions(),
    };

    let board = raw.board;
    let bios = raw.bios;
    let mainboard = MainboardSpec {
        manufacturer: board
            .as_ref()
            .and_then(|b| b.manufacturer.clone())
            .unwrap_or_default(),
        product: board
            .as_ref()
            .and_then(|b| b.product.clone())
            .unwrap_or_default(),
        version: board
            .as_ref()
            .and_then(|b| b.version.clone())
            .unwrap_or_default(),
        serial: board
            .as_ref()
            .and_then(|b| b.serial.clone())
            .unwrap_or_default(),
        bios_vendor: bios
            .as_ref()
            .and_then(|b| b.manufacturer.clone())
            .unwrap_or_default(),
        bios_version: bios
            .as_ref()
            .and_then(|b| b.version.clone())
            .unwrap_or_default(),
        bios_date: bios
            .as_ref()
            .and_then(|b| b.release_date.clone())
            .unwrap_or_default(),
        smbios_version: bios
            .as_ref()
            .and_then(|b| b.smbios.clone())
            .unwrap_or_default(),
    };

    let ram_sticks: Vec<RamStick> = raw
        .ram
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            let speed = r.speed.unwrap_or(0);
            let cfg = r.cfg_speed.filter(|&v| v > 0).unwrap_or(speed);
            RamStick {
                slot: r.slot.unwrap_or_default(),
                bank: r.bank.unwrap_or_default(),
                manufacturer: r.manufacturer.filter(|s| !s.is_empty()).unwrap_or_else(|| "Unknown".into()),
                part_number: r.part.filter(|s| !s.is_empty()).unwrap_or_else(|| "-".into()),
                capacity_bytes: r.capacity.unwrap_or(0),
                speed_mhz: speed,
                configured_mhz: cfg,
                memory_type: smbios_mem_type(r.mem_type.unwrap_or(0)).into(),
                form_factor: form_factor_label(r.form_factor.unwrap_or(0)).into(),
                voltage_mv: r.voltage.filter(|&v| v > 0),
                serial_number: r.serial.filter(|s| !s.is_empty()).unwrap_or_else(|| "-".into()),
            }
        })
        .collect();

    let ram_channel_mode = match ram_sticks.len() {
        0 => "-".into(),
        1 => "Single Channel".into(),
        2 | 3 => "Dual Channel".into(),
        _ => "Quad / Multi-Channel".into(),
    };

    let total_ram_bytes = if !ram_sticks.is_empty() {
        ram_sticks.iter().map(|s| s.capacity_bytes).sum()
    } else {
        about.as_ref().map(|a| a.total_memory_bytes).unwrap_or(0)
    };

    let disks: Vec<DiskHealthInfo> = raw
        .disks
        .unwrap_or_default()
        .into_iter()
        .map(|d| DiskHealthInfo {
            model: d.model.unwrap_or_else(|| "Drive".into()),
            serial: d.serial.unwrap_or_default(),
            firmware: d.firmware.unwrap_or_default(),
            bus_type: d.bus.unwrap_or_else(|| "Unknown".into()),
            media_type: d.media.unwrap_or_else(|| "SSD".into()),
            size_bytes: d.size.unwrap_or(0),
            health_status: d.health.unwrap_or_else(|| "Healthy".into()),
            operational_status: d.status.unwrap_or_else(|| "OK".into()),
            temperature_c: d.temp,
            temperature_max_c: d.temp_max,
            wear_percent: d.wear,
            power_on_hours: d.hours,
            read_errors: d.read_err,
            write_errors: d.write_err,
        })
        .collect();

    let displays: Vec<DisplaySpec> = raw
        .displays
        .unwrap_or_default()
        .into_iter()
        .map(|d| {
            let name = d.name.unwrap_or_else(|| "Display Adapter".into());
            let reg_match = reg_gpus
                .iter()
                .find(|g| g.name.eq_ignore_ascii_case(&name) || name.to_lowercase().contains(&g.name.to_lowercase()));
            let res = match (d.res_x, d.res_y) {
                (Some(x), Some(y)) if x > 0 && y > 0 => format!("{x} x {y}"),
                _ => "Headless / Secondary".into(),
            };
            DisplaySpec {
                vendor: reg_match
                    .map(|g| g.vendor.clone())
                    .unwrap_or_else(|| detect_vendor_from_name(&name)),
                vram_bytes: reg_match.and_then(|g| g.adapter_ram_bytes),
                driver_date: reg_match
                    .and_then(|g| g.driver_date.clone())
                    .unwrap_or_default(),
                video_processor: d
                    .video_proc
                    .filter(|s| !s.is_empty())
                    .or_else(|| reg_match.and_then(|g| g.video_processor.clone()))
                    .unwrap_or_default(),
                name,
                resolution: res,
                refresh_hz: d.hz.filter(|&h| h > 0),
                driver_version: d.driver_ver.unwrap_or_default(),
                status: d.status.unwrap_or_else(|| "OK".into()),
                pnp_id: d.pnp.unwrap_or_default(),
            }
        })
        .collect();

    let sound_devices: Vec<SoundDeviceSpec> = raw
        .sound
        .unwrap_or_default()
        .into_iter()
        .map(|s| SoundDeviceSpec {
            name: s.name.unwrap_or_default(),
            manufacturer: s.manufacturer.unwrap_or_default(),
            status: s.status.unwrap_or_else(|| "OK".into()),
        })
        .collect();

    let directx_version = if about
        .as_ref()
        .and_then(|a| a.os_build.parse::<u32>().ok())
        .unwrap_or(0)
        >= 10240
    {
        "DirectX 12".into()
    } else {
        "DirectX 11".into()
    };

    let cpu_silicon = inspect_cpu_silicon(
        &cpu.vendor,
        &cpu.name,
        cpu.physical_cores,
        cpu.current_clock_mhz,
        cpu.base_clock_mhz,
        cpu.l2_cache_kb,
        cpu.l3_cache_kb,
    );

    let primary_disp = displays
        .iter()
        .find(|d| d.vendor.eq_ignore_ascii_case("nvidia") || d.vendor.eq_ignore_ascii_case("amd"))
        .or_else(|| displays.first());
    let gpuz = if let Some(d) = primary_disp {
        inspect_gpuz_deep(
            &d.name,
            &d.vendor,
            &d.driver_version,
            &d.driver_date,
            d.vram_bytes,
            &d.pnp_id,
        )
    } else {
        inspect_gpuz_deep("Graphics Adapter", "Unknown", "-", "-", None, "")
    };

    Ok(HardwareSuite {
        cpu,
        cpu_silicon,
        gpuz,
        mainboard,
        ram_sticks,
        ram_channel_mode,
        total_ram_bytes,
        ram_slots_total: raw.ram_slots.unwrap_or(0),
        disks,
        displays,
        sound_devices,
        directx_version,
        os_caption: about.as_ref().map(|a| a.os_name.clone()).unwrap_or_default(),
        os_build: about.as_ref().map(|a| a.os_build.clone()).unwrap_or_default(),
        pagefile_mb: raw.pagefile_mb.unwrap_or(0),
    })
}

pub fn hardware_suite(force_refresh: bool) -> Result<HardwareSuite, String> {
    if force_refresh {
        SUITE_CACHE.invalidate();
    }
    SUITE_CACHE.get_or_try_compute(fetch_hardware_suite)
}

fn push_sensor(
    out: &mut Vec<SensorReading>,
    id: String,
    group: &str,
    name: &str,
    kind: &str,
    unit: &str,
    current: f64,
    warn_above: Option<f64>,
    crit_above: Option<f64>,
) {
    if !current.is_finite() {
        return;
    }
    let (min, max) = {
        let mut mm = SENSOR_MINMAX.lock();
        let entry = mm.entry(id.clone()).or_insert((current, current));
        if current < entry.0 {
            entry.0 = current;
        }
        if current > entry.1 {
            entry.1 = current;
        }
        *entry
    };
    out.push(SensorReading {
        id,
        group: group.into(),
        name: name.into(),
        kind: kind.into(),
        unit: unit.into(),
        current,
        min,
        max,
        warn_above,
        crit_above,
    });
}

/// Live HWMonitor-style sensor aggregation (NVIDIA GPU + ACPI thermal zones + NVMe/SSD temps + optional LibreHardwareMonitor WMI bridge).
pub fn sensors_snapshot() -> SensorSnapshot {
    SENSOR_CACHE.get_or_compute(collect_sensors_now)
}

fn collect_sensors_now() -> SensorSnapshot {
    let mut readings = Vec::new();
    let mut sources: Vec<String> = Vec::new();

    // 1. Live CPU & Memory utilization + clock from instant telemetry engine
    let perf = crate::performance::snapshot();
    push_sensor(
        &mut readings,
        "cpu:load".into(),
        "Processor",
        &format!("{} Load", perf.cpu_brand),
        "load",
        "%",
        perf.cpu_usage as f64,
        Some(80.0),
        Some(95.0),
    );
    if let Some(mhz) = perf.frequency_mhz {
        push_sensor(
            &mut readings,
            "cpu:clock".into(),
            "Processor",
            "Core Clock",
            "clock",
            "MHz",
            mhz as f64,
            None,
            None,
        );
    }
    if perf.memory_total > 0 {
        let mem_pct = (perf.memory_used as f64 / perf.memory_total as f64) * 100.0;
        push_sensor(
            &mut readings,
            "ram:load".into(),
            "Memory",
            "Physical Memory Load",
            "load",
            "%",
            mem_pct,
            Some(80.0),
            Some(92.0),
        );
    }

    // 2. Live NVIDIA GPU telemetry (extended query with mem clock, PCIe, power, fan, temp)
    if let Ok(out) = shellutil::run_hidden(
        "nvidia-smi",
        &[
            "--query-gpu=index,name,temperature.gpu,utilization.gpu,utilization.memory,power.draw,power.limit,fan.speed,clocks.current.graphics,clocks.current.memory",
            "--format=csv,noheader,nounits",
        ],
    ) {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut any = false;
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                let p: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
                let idx = p.first().copied().unwrap_or("0");
                let gname = p.get(1).copied().unwrap_or("NVIDIA GPU");
                let grp = format!("GPU {idx} · {gname}");
                any = true;

                if let Some(v) = p.get(2).and_then(|s| s.parse::<f64>().ok()) {
                    push_sensor(&mut readings, format!("gpu:{idx}:temp"), &grp, "GPU Core Temperature", "temp", "°C", v, Some(78.0), Some(88.0));
                }
                if let Some(v) = p.get(3).and_then(|s| s.parse::<f64>().ok()) {
                    push_sensor(&mut readings, format!("gpu:{idx}:load"), &grp, "GPU Core Load", "load", "%", v, Some(85.0), Some(98.0));
                }
                if let Some(v) = p.get(4).and_then(|s| s.parse::<f64>().ok()) {
                    push_sensor(&mut readings, format!("gpu:{idx}:memload"), &grp, "VRAM Controller Load", "load", "%", v, Some(85.0), Some(96.0));
                }
                if let Some(v) = p.get(5).and_then(|s| s.parse::<f64>().ok()) {
                    let lim = p.get(6).and_then(|s| s.parse::<f64>().ok());
                    push_sensor(&mut readings, format!("gpu:{idx}:power"), &grp, "Board Power Draw", "power", "W", v, lim.map(|l| l * 0.85), lim.map(|l| l * 0.98));
                }
                if let Some(v) = p.get(7).and_then(|s| s.parse::<f64>().ok()) {
                    push_sensor(&mut readings, format!("gpu:{idx}:fan"), &grp, "Fan Duty", "fan", "%", v, None, None);
                }
                if let Some(v) = p.get(8).and_then(|s| s.parse::<f64>().ok()) {
                    push_sensor(&mut readings, format!("gpu:{idx}:gclk"), &grp, "Graphics Clock", "clock", "MHz", v, None, None);
                }
                if let Some(v) = p.get(9).and_then(|s| s.parse::<f64>().ok()) {
                    push_sensor(&mut readings, format!("gpu:{idx}:mclk"), &grp, "Memory Clock", "clock", "MHz", v, None, None);
                }
            }
            if any {
                sources.push("NVIDIA NVML".into());
            }
        }
    }

    // 3. Cached Disk / NVMe SMART temperatures from hardware suite (zero extra cost!)
    if let Some(suite) = SUITE_CACHE.get_any() {
        let mut any_disk = false;
        for (i, d) in suite.disks.iter().enumerate() {
            if let Some(t) = d.temperature_c {
                any_disk = true;
                push_sensor(
                    &mut readings,
                    format!("disk:{i}:temp"),
                    "Storage & NVMe",
                    &format!("{} Temperature", d.model),
                    "temp",
                    "°C",
                    t as f64,
                    Some(55.0),
                    Some(70.0),
                );
            }
            if let Some(w) = d.wear_percent {
                push_sensor(
                    &mut readings,
                    format!("disk:{i}:life"),
                    "Storage & NVMe",
                    &format!("{} Remaining Life", d.model),
                    "load",
                    "%",
                    (100u32.saturating_sub(w)) as f64,
                    None,
                    None,
                );
            }
        }
        if any_disk {
            sources.push("Storage SMART".into());
        }
    }

    // 4. ACPI Thermal Zones + Optional LibreHardwareMonitor / OpenHardwareMonitor WMI bridge (for CPU package & Motherboard SuperIO sensors)
    let wmi_script = r#"
$ErrorActionPreference='SilentlyContinue'
$out = @()
Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction SilentlyContinue | ForEach-Object {
  $c = [math]::Round(($_.CurrentTemperature - 2732) / 10.0, 1)
  if ($c -gt 0 -and $c -lt 130) {
    $out += [PSCustomObject]@{ Group='Motherboard / ACPI'; Name=$_.InstanceName; Kind='temp'; Unit='°C'; Val=$c }
  }
}
foreach ($ns in @('root/LibreHardwareMonitor','root/OpenHardwareMonitor')) {
  $s = Get-CimInstance -Namespace $ns -ClassName Sensor -ErrorAction SilentlyContinue
  if ($s) {
    foreach ($x in $s) {
      if ($x.SensorType -in @('Temperature','Fan','Voltage','Power','Clock')) {
        $unit = switch ($x.SensorType) { 'Temperature'{'°C'} 'Fan'{'RPM'} 'Voltage'{'V'} 'Power'{'W'} 'Clock'{'MHz'} }
        $out += [PSCustomObject]@{ Group='Board & CPU Sensors'; Name=$x.Name; Kind=$x.SensorType.ToLower(); Unit=$unit; Val=[math]::Round([double]$x.Value,2) }
      }
    }
    break
  }
}
$bat = Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
if ($bat) {
  $out += [PSCustomObject]@{ Group='Power & Battery'; Name='Battery Charge'; Kind='load'; Unit='%'; Val=[double]$bat.EstimatedChargeRemaining }
  if ($bat.DesignVoltage -gt 0) {
    $out += [PSCustomObject]@{ Group='Power & Battery'; Name='Battery Voltage'; Kind='voltage'; Unit='V'; Val=[math]::Round($bat.DesignVoltage / 1000.0, 2) }
  }
}
$out | ConvertTo-Json -Compress
"#;

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct WmiSensor {
        group: String,
        name: String,
        kind: String,
        unit: String,
        val: f64,
    }

    if let Ok(json) = shellutil::powershell_json(wmi_script) {
        if !json.is_empty() && json != "null" {
            let rows: Vec<WmiSensor> = if json.starts_with('{') {
                serde_json::from_str::<WmiSensor>(&json).into_iter().collect()
            } else {
                serde_json::from_str(&json).unwrap_or_default()
            };
            if !rows.is_empty() {
                sources.push("ACPI / WMI Sensors".into());
            }
            for (idx, r) in rows.into_iter().enumerate() {
                let (w, c) = if r.kind == "temp" || r.kind == "temperature" {
                    (Some(75.0), Some(90.0))
                } else {
                    (None, None)
                };
                let kind = if r.kind == "temperature" { "temp" } else { r.kind.as_str() };
                push_sensor(
                    &mut readings,
                    format!("wmi:{idx}:{}", r.name),
                    &r.group,
                    &r.name,
                    kind,
                    &r.unit,
                    r.val,
                    w,
                    c,
                );
            }
        }
    }

    if sources.is_empty() {
        sources.push("Native Telemetry".into());
    }

    let note = if sources.iter().any(|s| s.contains("ACPI")) {
        "Live hardware telemetry from NVML, Storage SMART, and WMI thermal sensors (Min/Current/Max tracked in session).".into()
    } else {
        "Showing live NVML, SMART, and native CPU/RAM sensors. Windows restricts raw motherboard SuperIO/per-core MSR registers without a signed kernel sensor driver (or LibreHardwareMonitor WMI bridge).".into()
    };

    SensorSnapshot {
        readings,
        sources,
        note,
    }
}
