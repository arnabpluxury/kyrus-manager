use crate::cache::TimedCache;
use crate::models::ServiceInfo;
use once_cell::sync::Lazy;
use rayon::prelude::*;
use std::time::Duration;

static SERVICES_CACHE: Lazy<TimedCache<Vec<ServiceInfo>>> =
    Lazy::new(|| TimedCache::new(Duration::from_secs(20)));

fn clean_service_exe(path_name: &str) -> Option<String> {
    let trimmed = path_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let exe = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or(rest)
    } else if let Some(pos) = trimmed.to_lowercase().find(".exe") {
        &trimmed[..pos + 4]
    } else {
        trimmed.split_whitespace().next().unwrap_or(trimmed)
    };
    let exe = exe.trim().trim_matches('"');
    if !exe.is_empty() && std::path::Path::new(exe).exists() {
        Some(exe.to_string())
    } else {
        None
    }
}

#[cfg(windows)]
fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }
}

#[cfg(windows)]
fn list_services_native() -> Result<Vec<ServiceInfo>, String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Services::{
        CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW,
        QueryServiceConfigW, ENUM_SERVICE_STATUS_PROCESSW, QUERY_SERVICE_CONFIGW,
        SC_ENUM_PROCESS_INFO, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_AUTO_START,
        SERVICE_BOOT_START, SERVICE_CONTINUE_PENDING, SERVICE_DEMAND_START, SERVICE_DISABLED,
        SERVICE_PAUSED, SERVICE_PAUSE_PENDING, SERVICE_QUERY_CONFIG, SERVICE_RUNNING,
        SERVICE_START_PENDING, SERVICE_STATE_ALL, SERVICE_STOPPED, SERVICE_STOP_PENDING,
        SERVICE_SYSTEM_START, SERVICE_WIN32,
    };
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    struct RawSvc {
        name: String,
        display_name: String,
        status: String,
        pid: Option<u32>,
    }

    let raw_list: Vec<RawSvc> = unsafe {
        let scm = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ENUMERATE_SERVICE)
            .map_err(|e| format!("OpenSCManagerW failed: {e}"))?;

        let mut bytes_needed = 0u32;
        let mut services_returned = 0u32;
        let mut resume_handle = 0u32;

        let _ = EnumServicesStatusExW(
            scm,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            None,
            &mut bytes_needed,
            &mut services_returned,
            Some(&mut resume_handle),
            PCWSTR::null(),
        );

        let mut buf = vec![0u8; (bytes_needed as usize).max(4096)];
        let ok = EnumServicesStatusExW(
            scm,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            Some(&mut buf),
            &mut bytes_needed,
            &mut services_returned,
            Some(&mut resume_handle),
            PCWSTR::null(),
        );
        let _ = CloseServiceHandle(scm);

        if ok.is_err() {
            return Err("EnumServicesStatusExW failed".into());
        }

        let ptr = buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW;
        let slice = std::slice::from_raw_parts(ptr, services_returned as usize);
        slice
            .iter()
            .map(|e| {
                let status = match e.ServiceStatusProcess.dwCurrentState {
                    SERVICE_RUNNING => "Running",
                    SERVICE_STOPPED => "Stopped",
                    SERVICE_PAUSED => "Paused",
                    SERVICE_START_PENDING => "Starting",
                    SERVICE_STOP_PENDING => "Stopping",
                    SERVICE_PAUSE_PENDING => "Pausing",
                    SERVICE_CONTINUE_PENDING => "Resuming",
                    _ => "Unknown",
                };
                let pid = e.ServiceStatusProcess.dwProcessId;
                RawSvc {
                    name: wide_ptr_to_string(e.lpServiceName.0),
                    display_name: wide_ptr_to_string(e.lpDisplayName.0),
                    status: status.into(),
                    pid: if pid > 0 { Some(pid) } else { None },
                }
            })
            .collect()
    };

    // Enrich start_type, binary_path, description directly from Registry (microseconds per service, parallel via Rayon)
    // and extract cached icons in parallel.
    let mut out: Vec<ServiceInfo> = raw_list
        .into_par_iter()
        .map(|s| {
            let reg_path = format!("SYSTEM\\CurrentControlSet\\Services\\{}", s.name);
            let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
            let (start_type, binary_raw, description) = if let Ok(key) = hklm.open_subkey(&reg_path)
            {
                let start_num: u32 = key.get_value("Start").unwrap_or(99);
                let st = match start_num {
                    0 => "Boot",
                    1 => "System",
                    2 => "Auto",
                    3 => "Manual",
                    4 => "Disabled",
                    _ => "-",
                };
                let img: Option<String> = key.get_value("ImagePath").ok();
                let desc: Option<String> = key
                    .get_value::<String, _>("Description")
                    .ok()
                    .filter(|d| !d.is_empty() && !d.starts_with('@'));
                (st.to_string(), img, desc)
            } else {
                // Fallback to QueryServiceConfigW if registry unreadable
                let mut st = "-".to_string();
                let mut img = None;
                unsafe {
                    if let Ok(scm) = OpenSCManagerW(
                        PCWSTR::null(),
                        PCWSTR::null(),
                        SC_MANAGER_ENUMERATE_SERVICE,
                    ) {
                        let wname: Vec<u16> = s.name.encode_utf16().chain(Some(0)).collect();
                        if let Ok(svc) =
                            OpenServiceW(scm, PCWSTR(wname.as_ptr()), SERVICE_QUERY_CONFIG)
                        {
                            let mut needed = 0u32;
                            let _ = QueryServiceConfigW(svc, None, 0, &mut needed);
                            if needed > 0 {
                                let mut cbuf = vec![0u8; needed as usize];
                                if QueryServiceConfigW(
                                    svc,
                                    Some(cbuf.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW),
                                    needed,
                                    &mut needed,
                                )
                                .is_ok()
                                {
                                    let cfg = &*(cbuf.as_ptr() as *const QUERY_SERVICE_CONFIGW);
                                    st = match cfg.dwStartType {
                                        SERVICE_BOOT_START => "Boot",
                                        SERVICE_SYSTEM_START => "System",
                                        SERVICE_AUTO_START => "Auto",
                                        SERVICE_DEMAND_START => "Manual",
                                        SERVICE_DISABLED => "Disabled",
                                        _ => "-",
                                    }
                                    .to_string();
                                    let bp = wide_ptr_to_string(cfg.lpBinaryPathName.0);
                                    if !bp.is_empty() {
                                        img = Some(bp);
                                    }
                                }
                            }
                            let _ = CloseServiceHandle(svc);
                        }
                        let _ = CloseServiceHandle(scm);
                    }
                }
                (st, img, None)
            };

            let expanded = binary_raw.map(|raw| {
                if raw.contains('%') {
                    raw.replace("%SystemRoot%", r"C:\Windows")
                        .replace("%systemroot%", r"C:\Windows")
                        .replace("%ProgramFiles%", r"C:\Program Files")
                } else {
                    raw
                }
            });
            let binary = expanded.as_deref().and_then(clean_service_exe);
            let icon = binary.as_deref().and_then(|path| {
                let lower = path.to_lowercase();
                if lower.ends_with("\\svchost.exe")
                    || lower.ends_with("\\dllhost.exe")
                    || (lower.contains("\\windows\\system32\\")
                        && (lower.ends_with("\\services.exe") || lower.ends_with("\\lsass.exe")))
                {
                    return None;
                }
                crate::apps::extract_icon_base64_pub(path)
            });

            ServiceInfo {
                name: s.name,
                display_name: s.display_name,
                status: s.status,
                start_type,
                description,
                binary_path: binary,
                icon_base64: icon,
                pid: s.pid,
            }
        })
        .collect();

    out.sort_unstable_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    Ok(out)
}

#[cfg(not(windows))]
fn list_services_native() -> Result<Vec<ServiceInfo>, String> {
    Ok(vec![])
}

pub fn list_services() -> Result<Vec<ServiceInfo>, String> {
    SERVICES_CACHE.get_or_try_compute(list_services_native)
}

pub fn invalidate_services_cache() {
    SERVICES_CACHE.invalidate();
}

/// Direct Win32 SCM service control (< 5 ms vs 900 ms PowerShell).
#[cfg(windows)]
pub fn control_service(name: &str, action: &str) -> Result<String, String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Services::{
        ChangeServiceConfigW, CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW,
        StartServiceW, ENUM_SERVICE_TYPE, SC_MANAGER_CONNECT, SERVICE_AUTO_START,
        SERVICE_CHANGE_CONFIG, SERVICE_CONTROL_CONTINUE, SERVICE_CONTROL_PAUSE,
        SERVICE_CONTROL_STOP, SERVICE_DEMAND_START, SERVICE_DISABLED, SERVICE_ERROR,
        SERVICE_NO_CHANGE, SERVICE_PAUSE_CONTINUE, SERVICE_START, SERVICE_STATUS, SERVICE_STOP,
    };

    let wname: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let res: Result<String, String> = unsafe {
        let scm = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT)
            .map_err(|e| format!("SCM access denied (elevate as Administrator): {e}"))?;

        let result = match action {
            "start" => {
                let svc = OpenServiceW(scm, PCWSTR(wname.as_ptr()), SERVICE_START)
                    .map_err(|e| format!("Access denied opening {name}: {e}"))?;
                let r = StartServiceW(svc, None).map_err(|e| e.to_string());
                let _ = CloseServiceHandle(svc);
                r.map(|_| format!("Started · {name}"))
            }
            "stop" => {
                let svc = OpenServiceW(scm, PCWSTR(wname.as_ptr()), SERVICE_STOP)
                    .map_err(|e| format!("Access denied opening {name}: {e}"))?;
                let mut st = SERVICE_STATUS::default();
                let r = ControlService(svc, SERVICE_CONTROL_STOP, &mut st)
                    .map_err(|e| e.to_string());
                let _ = CloseServiceHandle(svc);
                r.map(|_| format!("Stopped · {name}"))
            }
            "restart" => {
                let svc = OpenServiceW(
                    scm,
                    PCWSTR(wname.as_ptr()),
                    SERVICE_STOP | SERVICE_START,
                )
                .map_err(|e| format!("Access denied opening {name}: {e}"))?;
                let mut st = SERVICE_STATUS::default();
                let _ = ControlService(svc, SERVICE_CONTROL_STOP, &mut st);
                std::thread::sleep(Duration::from_millis(350));
                let r = StartServiceW(svc, None).map_err(|e| e.to_string());
                let _ = CloseServiceHandle(svc);
                r.map(|_| format!("Restarted · {name}"))
            }
            "pause" => {
                let svc = OpenServiceW(scm, PCWSTR(wname.as_ptr()), SERVICE_PAUSE_CONTINUE)
                    .map_err(|e| format!("Access denied opening {name}: {e}"))?;
                let mut st = SERVICE_STATUS::default();
                let r = ControlService(svc, SERVICE_CONTROL_PAUSE, &mut st)
                    .map_err(|e| e.to_string());
                let _ = CloseServiceHandle(svc);
                r.map(|_| format!("Paused · {name}"))
            }
            "continue" => {
                let svc = OpenServiceW(scm, PCWSTR(wname.as_ptr()), SERVICE_PAUSE_CONTINUE)
                    .map_err(|e| format!("Access denied opening {name}: {e}"))?;
                let mut st = SERVICE_STATUS::default();
                let r = ControlService(svc, SERVICE_CONTROL_CONTINUE, &mut st)
                    .map_err(|e| e.to_string());
                let _ = CloseServiceHandle(svc);
                r.map(|_| format!("Continued · {name}"))
            }
            "auto" | "manual" | "disabled" => {
                let start_type = match action {
                    "auto" => SERVICE_AUTO_START,
                    "manual" => SERVICE_DEMAND_START,
                    _ => SERVICE_DISABLED,
                };
                let svc = OpenServiceW(scm, PCWSTR(wname.as_ptr()), SERVICE_CHANGE_CONFIG)
                    .map_err(|e| format!("Access denied opening {name}: {e}"))?;
                let r = ChangeServiceConfigW(
                    svc,
                    ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                    start_type,
                    SERVICE_ERROR(SERVICE_NO_CHANGE),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    None,
                    PCWSTR::null(),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    PCWSTR::null(),
                )
                .map_err(|e| e.to_string());
                let _ = CloseServiceHandle(svc);
                r.map(|_| format!("Startup={action} · {name}"))
            }
            _ => Err("Unknown action (start|stop|restart|pause|continue|auto|manual|disabled)".into()),
        };

        let _ = CloseServiceHandle(scm);
        result
    };

    if res.is_ok() {
        invalidate_services_cache();
    }
    res
}

#[cfg(not(windows))]
pub fn control_service(_name: &str, _action: &str) -> Result<String, String> {
    Err("Service control is Windows-only".into())
}
