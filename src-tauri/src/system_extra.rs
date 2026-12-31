//! Extra system-level helpers: environment, native Registry power plans, fast event errors.

use crate::cache::TimedCache;
use crate::shellutil;
use once_cell::sync::Lazy;
use serde::Serialize;
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvVar {
    pub name: String,
    pub value: String,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventEntry {
    pub time: String,
    pub level: String,
    pub source: String,
    pub event_id: String,
    pub message: String,
}

static POWER_CACHE: Lazy<TimedCache<Vec<PowerPlan>>> =
    Lazy::new(|| TimedCache::new(Duration::from_secs(30)));

pub fn list_env_vars() -> Vec<EnvVar> {
    let mut out = Vec::new();
    for (name, value) in std::env::vars() {
        out.push(EnvVar {
            name,
            value,
            scope: "Process".into(),
        });
    }
    out.sort_unstable_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Native Registry power plan reader (< 0.5 ms vs ~80 ms powercfg).
#[cfg(windows)]
fn list_power_plans_native() -> Result<Vec<PowerPlan>, String> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let base = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes")
        .map_err(|e| e.to_string())?;
    let active_guid: String = base.get_value("ActivePowerScheme").unwrap_or_default();

    let mut plans = Vec::new();
    for guid in base.enum_keys().filter_map(|k| k.ok()) {
        if guid.len() != 36 || !guid.contains('-') {
            continue;
        }
        let Ok(sk) = base.open_subkey(&guid) else {
            continue;
        };
        let raw_name: String = sk.get_value("FriendlyName").unwrap_or_default();
        let clean = raw_name
            .rsplit(',')
            .next()
            .unwrap_or(&raw_name)
            .trim()
            .to_string();
        let name = if clean.is_empty() || clean.starts_with('@') {
            match guid.to_lowercase().as_str() {
                "381b4222-f694-41f0-9685-ff5bb260df2e" => "Balanced".into(),
                "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" => "High performance".into(),
                "a1841308-3541-4fab-bc81-f71556f20b4a" => "Power saver".into(),
                "e9a42b02-d5df-448d-aa00-03f14749eb61" => "Ultimate Performance".into(),
                _ => guid.clone(),
            }
        } else {
            clean
        };
        plans.push(PowerPlan {
            active: guid.eq_ignore_ascii_case(&active_guid),
            guid,
            name,
        });
    }
    if plans.is_empty() {
        return list_power_plans_cli();
    }
    Ok(plans)
}

#[cfg(not(windows))]
fn list_power_plans_native() -> Result<Vec<PowerPlan>, String> {
    list_power_plans_cli()
}

fn list_power_plans_cli() -> Result<Vec<PowerPlan>, String> {
    let output = shellutil::run_hidden("powercfg", &["/list"])?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut plans = Vec::new();
    for line in text.lines() {
        if !line.to_lowercase().contains("guid") {
            continue;
        }
        let active = line.contains('*');
        let guid = line
            .split_whitespace()
            .find(|t| t.len() == 36 && t.contains('-'))
            .unwrap_or("")
            .to_string();
        let name = line
            .find('(')
            .and_then(|s| {
                line[s + 1..]
                    .find(')')
                    .map(|e| line[s + 1..s + 1 + e].to_string())
            })
            .unwrap_or_else(|| "Unknown".into());
        if guid.is_empty() {
            continue;
        }
        plans.push(PowerPlan { guid, name, active });
    }
    Ok(plans)
}

pub fn list_power_plans() -> Result<Vec<PowerPlan>, String> {
    POWER_CACHE.get_or_try_compute(list_power_plans_native)
}

pub fn set_power_plan(guid: &str) -> Result<String, String> {
    let status = shellutil::status_hidden("powercfg", &["/setactive", guid])?;
    if status.success() {
        POWER_CACHE.invalidate();
        Ok(format!("Active power plan set to {guid}"))
    } else {
        Err("powercfg /setactive failed".into())
    }
}

pub fn recent_errors(limit: usize) -> Result<Vec<EventEntry>, String> {
    let rows = crate::winmgmt::list_events("System", limit, Some("Warning".into()))?;
    Ok(rows
        .into_iter()
        .map(|e| EventEntry {
            time: e.time,
            level: e.level,
            source: e.source,
            event_id: e.event_id,
            message: e.message,
        })
        .collect())
}

/// Open Explorer at a path (or select a file).
pub fn reveal_in_explorer(path: &str) -> Result<String, String> {
    let p = std::path::Path::new(path);
    if !p.exists() {
        return Err(format!("Path does not exist: {path}"));
    }
    if p.is_file() {
        Command::new("explorer")
            .args(["/select,", path])
            .spawn()
            .map_err(|e| e.to_string())?;
    } else {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(format!("Opened Explorer for {path}"))
}
