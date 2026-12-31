use crate::cache::TimedCache;
use once_cell::sync::Lazy;
use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallProfile {
    pub name: String,
    pub state: String,
    pub inbound: String,
    pub outbound: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallRule {
    pub name: String,
    pub enabled: String,
    pub direction: String,
    pub profiles: String,
    pub action: String,
}

static PROFILES_CACHE: Lazy<TimedCache<Vec<FirewallProfile>>> =
    Lazy::new(|| TimedCache::new(Duration::from_secs(15)));

static RULES_CACHE: Lazy<TimedCache<Vec<FirewallRule>>> =
    Lazy::new(|| TimedCache::new(Duration::from_secs(30)));

/// Native Registry Firewall Profile reader (< 0.5 ms vs ~250 ms netsh).
#[cfg(windows)]
fn read_profiles_native() -> Result<Vec<FirewallProfile>, String> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let base = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";
    let defs = [
        ("Domain", "DomainProfile"),
        ("Private", "StandardProfile"),
        ("Public", "PublicProfile"),
    ];

    let mut out = Vec::with_capacity(3);
    for (label, sub) in defs {
        let Ok(key) = hklm.open_subkey(format!(r"{base}\{sub}")) else {
            continue;
        };
        let enabled: u32 = key.get_value("EnableFirewall").unwrap_or(1);
        let in_act: u32 = key.get_value("DefaultInboundAction").unwrap_or(1);
        let out_act: u32 = key.get_value("DefaultOutboundAction").unwrap_or(0);
        out.push(FirewallProfile {
            name: label.into(),
            state: if enabled != 0 { "ON".into() } else { "OFF".into() },
            inbound: if in_act != 0 {
                "BlockInbound".into()
            } else {
                "AllowInbound".into()
            },
            outbound: if out_act != 0 {
                "BlockOutbound".into()
            } else {
                "AllowOutbound".into()
            },
        });
    }
    if out.is_empty() {
        return list_profiles_netsh();
    }
    Ok(out)
}

#[cfg(not(windows))]
fn read_profiles_native() -> Result<Vec<FirewallProfile>, String> {
    list_profiles_netsh()
}

fn list_profiles_netsh() -> Result<Vec<FirewallProfile>, String> {
    let output = crate::shellutil::run_hidden("netsh", &["advfirewall", "show", "allprofiles"])?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut profiles = Vec::new();
    let mut current: Option<FirewallProfile> = None;

    for line in text.lines() {
        let trim = line.trim();
        if trim.ends_with("Profile Settings:") {
            if let Some(p) = current.take() {
                profiles.push(p);
            }
            let name = trim.replace(" Profile Settings:", "");
            current = Some(FirewallProfile {
                name,
                state: "-".into(),
                inbound: "-".into(),
                outbound: "-".into(),
            });
            continue;
        }
        let Some(p) = current.as_mut() else {
            continue;
        };
        if let Some(rest) = trim.strip_prefix("State") {
            p.state = rest.trim().trim_start_matches(':').trim().to_string();
        } else if trim.starts_with("Firewall Policy") || trim.starts_with("Inbound") {
            if let Some((_, rhs)) = trim.split_once(char::is_whitespace) {
                let rhs = rhs.trim();
                if rhs.contains(',') {
                    let parts: Vec<&str> = rhs.split(',').collect();
                    if parts.len() >= 2 {
                        p.inbound = parts[0].to_string();
                        p.outbound = parts[1].to_string();
                    }
                }
            }
        }
    }
    if let Some(p) = current {
        profiles.push(p);
    }
    Ok(profiles)
}

pub fn list_profiles() -> Result<Vec<FirewallProfile>, String> {
    PROFILES_CACHE.get_or_try_compute(read_profiles_native)
}

/// Native Registry Firewall Rules parser (~4 ms vs ~1600 ms netsh).
#[cfg(windows)]
fn read_rules_native() -> Result<Vec<FirewallRule>, String> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey(
            r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules",
        )
        .map_err(|e| e.to_string())?;

    let mut rules = Vec::with_capacity(512);
    for res in key.enum_values() {
        let Ok((val_name, val)) = res else {
            continue;
        };
        let raw = val.to_string();
        let mut name = String::new();
        let mut enabled = String::from("Yes");
        let mut direction = String::from("In");
        let mut action = String::from("Allow");
        let mut profiles: Vec<&str> = Vec::new();

        for part in raw.split('|') {
            if let Some(v) = part.strip_prefix("Name=") {
                if !v.starts_with('@') {
                    name = v.to_string();
                }
            } else if let Some(v) = part.strip_prefix("Active=") {
                enabled = if v.eq_ignore_ascii_case("TRUE") {
                    "Yes".into()
                } else {
                    "No".into()
                };
            } else if let Some(v) = part.strip_prefix("Dir=") {
                direction = v.to_string();
            } else if let Some(v) = part.strip_prefix("Action=") {
                action = v.to_string();
            } else if let Some(v) = part.strip_prefix("Profile=") {
                profiles.push(v);
            }
        }
        if name.is_empty() {
            name = val_name;
        }
        rules.push(FirewallRule {
            name,
            enabled,
            direction,
            profiles: if profiles.is_empty() {
                "Any".into()
            } else {
                profiles.join(", ")
            },
            action,
        });
    }
    rules.sort_unstable_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(rules)
}

#[cfg(not(windows))]
fn read_rules_native() -> Result<Vec<FirewallRule>, String> {
    Ok(vec![])
}

pub fn list_rules(limit: usize) -> Result<Vec<FirewallRule>, String> {
    let mut all = RULES_CACHE.get_or_try_compute(read_rules_native)?;
    if all.len() > limit {
        all.truncate(limit);
    }
    Ok(all)
}

pub fn set_profile_state(profile: &str, enable: bool) -> Result<String, String> {
    let state = if enable { "on" } else { "off" };
    let profile_arg = match profile.to_lowercase().as_str() {
        "domain" => "domainprofile",
        "private" => "privateprofile",
        "public" => "publicprofile",
        "all" => "allprofiles",
        _ => return Err("Profile must be domain, private, public, or all".into()),
    };
    let status = crate::shellutil::status_hidden(
        "netsh",
        &["advfirewall", "set", profile_arg, "state", state],
    )?;
    if status.success() {
        PROFILES_CACHE.invalidate();
        Ok(format!("Firewall {profile_arg} set to {state}"))
    } else {
        Err("Failed to change firewall state (elevate as Administrator)".into())
    }
}
