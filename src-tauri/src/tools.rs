use crate::shellutil;
use serde::Serialize;
use std::net::{TcpStream, ToSocketAddrs};
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub host: String,
    pub label: String,
    pub ok: bool,
    pub rtt_ms: Option<f64>,
    pub method: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningPort {
    pub protocol: String,
    pub local_address: String,
    pub port: u16,
    pub state: String,
    pub pid: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryHealth {
    pub present: bool,
    pub ac_online: bool,
    pub charge_percent: Option<u8>,
    pub status: String,
    pub design_capacity_mwh: Option<u32>,
    pub full_charge_capacity_mwh: Option<u32>,
    pub wear_percent: Option<f64>,
    pub cycle_count: Option<u32>,
    pub estimated_runtime_min: Option<u32>,
}

/// Ultra-fast native TCP connect RTT ping (no subprocess!) with ICMP ping fallback.
pub fn ping_target(host: String, label: String, port: u16) -> PingResult {
    let addr_str = format!("{}:{}", host.trim(), port);
    if let Ok(mut addrs) = addr_str.to_socket_addrs() {
        if let Some(addr) = addrs.next() {
            let t0 = Instant::now();
            if TcpStream::connect_timeout(&addr, Duration::from_millis(1200)).is_ok() {
                let rtt = t0.elapsed().as_secs_f64() * 1000.0;
                return PingResult {
                    host,
                    label,
                    ok: true,
                    rtt_ms: Some((rtt * 10.0).round() / 10.0),
                    method: format!("TCP:{}", port),
                };
            }
        }
    }

    // Fallback to native Windows ping.exe (single echo)
    let mut cmd = Command::new("ping");
    shellutil::hide(&mut cmd);
    let out = cmd.args(["-n", "1", "-w", "1000", host.trim()]).output();
    if let Ok(o) = out {
        let text = String::from_utf8_lossy(&o.stdout);
        for tok in text.split_whitespace() {
            let lo = tok.to_lowercase();
            if (lo.starts_with("time=") || lo.starts_with("time<")) && lo.ends_with("ms") {
                let num = lo
                    .trim_start_matches("time=")
                    .trim_start_matches("time<")
                    .trim_end_matches("ms");
                if let Ok(ms) = num.parse::<f64>() {
                    return PingResult {
                        host,
                        label,
                        ok: true,
                        rtt_ms: Some(ms),
                        method: "ICMP".into(),
                    };
                }
            }
        }
    }

    PingResult {
        host,
        label,
        ok: false,
        rtt_ms: None,
        method: "Timeout".into(),
    }
}

/// Lists active TCP/UDP listening sockets via native `netstat -ano` (no PowerShell).
pub fn list_listening_ports(limit: usize) -> Vec<ListeningPort> {
    let mut cmd = Command::new("netstat");
    shellutil::hide(&mut cmd);
    let Ok(out) = cmd.args(["-ano"]).output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rows = Vec::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let proto = cols[0];
        if proto != "TCP" && proto != "UDP" {
            continue;
        }
        let local = cols[1];
        let state = if proto == "TCP" && cols.len() >= 5 {
            cols[3]
        } else {
            "OPEN"
        };
        if proto == "TCP" && state != "LISTENING" && state != "ESTABLISHED" {
            continue;
        }
        let pid_str = cols.last().copied().unwrap_or("0");
        let pid = pid_str.parse::<u32>().unwrap_or(0);
        let port = local
            .rsplit(':')
            .next()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(0);
        if port == 0 {
            continue;
        }
        rows.push(ListeningPort {
            protocol: proto.to_string(),
            local_address: local.to_string(),
            port,
            state: state.to_string(),
            pid,
        });
        if rows.len() >= limit {
            break;
        }
    }
    rows.sort_by_key(|r| (r.state != "LISTENING", r.port));
    rows
}

/// Reads Windows native battery & power health (handles desktops gracefully).
pub fn get_battery_health() -> BatteryHealth {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut sps: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        let ok = unsafe { GetSystemPowerStatus(&mut sps) }.is_ok();
        if ok {
            let no_bat = (sps.BatteryFlag & 128) != 0 || sps.BatteryLifePercent == 255;
            let ac_online = sps.ACLineStatus == 1;
            if no_bat {
                return BatteryHealth {
                    present: false,
                    ac_online,
                    charge_percent: None,
                    status: "Desktop AC Power (No battery detected)".into(),
                    design_capacity_mwh: None,
                    full_charge_capacity_mwh: None,
                    wear_percent: None,
                    cycle_count: None,
                    estimated_runtime_min: None,
                };
            }

            let runtime = if sps.BatteryLifeTime != u32::MAX && sps.BatteryLifeTime > 0 {
                Some(sps.BatteryLifeTime / 60)
            } else {
                None
            };
            let status = if ac_online {
                if sps.BatteryLifePercent >= 99 {
                    "Plugged in · Full"
                } else {
                    "Plugged in · Charging"
                }
            } else {
                "On Battery"
            }
            .to_string();

            // Query WMI root\wmi battery design vs full-charge capacity (only when a battery is present!)
            let ps = r#"
$s = Get-CimInstance -Namespace root/wmi -ClassName BatteryStaticData -EA SilentlyContinue | Select-Object -First 1
$f = Get-CimInstance -Namespace root/wmi -ClassName BatteryFullChargedCapacity -EA SilentlyContinue | Select-Object -First 1
$c = Get-CimInstance -Namespace root/wmi -ClassName BatteryCycleCount -EA SilentlyContinue | Select-Object -First 1
[PSCustomObject]@{
  design = if($s){ [int]$s.DesignedCapacity } else { $null }
  full = if($f){ [int]$f.FullChargedCapacity } else { $null }
  cycles = if($c){ [int]$c.CycleCount } else { $null }
} | ConvertTo-Json -Compress
"#;
            let mut design: Option<u32> = None;
            let mut full: Option<u32> = None;
            let mut cycles: Option<u32> = None;
            if let Ok(out) = shellutil::powershell_output(ps) {
                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    design = v.get("design").and_then(|x| x.as_u64()).map(|n| n as u32);
                    full = v.get("full").and_then(|x| x.as_u64()).map(|n| n as u32);
                    cycles = v.get("cycles").and_then(|x| x.as_u64()).map(|n| n as u32);
                }
            }

            let wear = match (design, full) {
                (Some(d), Some(f)) if d > 0 => {
                    let w = (1.0 - (f as f64 / d as f64)) * 100.0;
                    Some((w.clamp(0.0, 100.0) * 10.0).round() / 10.0)
                }
                _ => None,
            };

            return BatteryHealth {
                present: true,
                ac_online,
                charge_percent: Some(sps.BatteryLifePercent),
                status,
                design_capacity_mwh: design,
                full_charge_capacity_mwh: full,
                wear_percent: wear,
                cycle_count: cycles,
                estimated_runtime_min: runtime,
            };
        }
    }

    BatteryHealth {
        present: false,
        ac_online: true,
        charge_percent: None,
        status: "AC Power".into(),
        design_capacity_mwh: None,
        full_charge_capacity_mwh: None,
        wear_percent: None,
        cycle_count: None,
        estimated_runtime_min: None,
    }
}
