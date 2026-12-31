//! Native WinHTTP GitHub Releases Auto-Updater for `arnabpluxury/kyrus-manager`.
//! Checks `https://api.github.com/repos/arnabpluxury/kyrus-manager/releases/latest`,
//! compares semantic versions, streams the Windows installer with live progress events,
//! and launches the upgrade seamlessly.

use crate::progress::ProgressEmitter;
use serde::{Deserialize, Serialize};
use std::io::Write;

const REPO_OWNER: &str = "arnabpluxury";
const REPO_NAME: &str = "kyrus-manager";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_name: String,
    pub notes: String,
    pub published_at: String,
    pub release_url: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
    html_url: String,
    assets: Vec<GhAsset>,
}

fn parse_semver(raw: &str) -> (u64, u64, u64) {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next().unwrap_or(clean);
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[cfg(windows)]
fn parse_https_url(url: &str) -> Result<(String, u16, String, bool), String> {
    let (is_https, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err("Unsupported URL scheme".into());
    };
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (
            h.to_string(),
            p.parse::<u16>().unwrap_or(if is_https { 443 } else { 80 }),
        ),
        None => (host_port.to_string(), if is_https { 443 } else { 80 }),
    };
    Ok((host, port, path.to_string(), is_https))
}

#[cfg(windows)]
fn winhttp_get_stream<F>(url: &str, accept: &str, mut on_chunk: F) -> Result<u64, String>
where
    F: FnMut(&[u8], u64, u64) -> Result<(), String>,
{
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    let (host, port, path, is_https) = parse_https_url(url)?;
    let ua: Vec<u16> = format!("Kyrus-Manager/{CURRENT_VERSION}\0")
        .encode_utf16()
        .collect();
    let whost: Vec<u16> = host.encode_utf16().chain(Some(0)).collect();
    let wverb: Vec<u16> = "GET\0".encode_utf16().collect();
    let wpath: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let headers: Vec<u16> = format!("Accept: {accept}\r\nX-GitHub-Api-Version: 2022-11-28\r\n\0")
        .encode_utf16()
        .collect();

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }

        let conn = WinHttpConnect(session, PCWSTR(whost.as_ptr()), port, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".into());
        }

        let flags = if is_https { WINHTTP_FLAG_SECURE } else { Default::default() };
        let req = WinHttpOpenRequest(
            conn,
            PCWSTR(wverb.as_ptr()),
            PCWSTR(wpath.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".into());
        }

        let send_ok = WinHttpSendRequest(
            req,
            Some(&headers[..headers.len() - 1]),
            None,
            0,
            0,
            0,
        );
        if send_ok.is_err() {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return Err("Could not reach GitHub (network offline or blocked)".into());
        }

        if WinHttpReceiveResponse(req, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return Err("Failed receiving GitHub response".into());
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut _ as *mut _),
            &mut status_len,
            std::ptr::null_mut(),
        );
        if status_code >= 400 {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return Err(format!("GitHub returned HTTP {status_code}"));
        }

        let mut content_len: u32 = 0;
        let mut cl_size = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut content_len as *mut _ as *mut _),
            &mut cl_size,
            std::ptr::null_mut(),
        );
        let total_expected = content_len as u64;

        let mut total_read = 0u64;
        let mut buf = vec![0u8; 65_536];
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(buf.len());
            let mut got = 0u32;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut _, to_read as u32, &mut got).is_err()
                || got == 0
            {
                break;
            }
            total_read += got as u64;
            on_chunk(&buf[..got as usize], total_read, total_expected)?;
        }

        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(conn);
        let _ = WinHttpCloseHandle(session);
        Ok(total_read)
    }
}

#[cfg(not(windows))]
fn winhttp_get_stream<F>(_url: &str, _accept: &str, _on_chunk: F) -> Result<u64, String>
where
    F: FnMut(&[u8], u64, u64) -> Result<(), String>,
{
    Err("Auto-updater is Windows-only".into())
}

pub fn check_for_update() -> Result<UpdateInfo, String> {
    let api_url = format!("https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest");
    let mut body = Vec::with_capacity(8192);
    winhttp_get_stream(&api_url, "application/vnd.github+json", |chunk, _, _| {
        body.extend_from_slice(chunk);
        Ok(())
    })?;

    let rel: GhRelease = serde_json::from_slice(&body)
        .map_err(|e| format!("Invalid GitHub release payload: {e}"))?;

    let latest_ver = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
    let has_update = parse_semver(&latest_ver) > parse_semver(CURRENT_VERSION);

    // Prefer NSIS *-setup.exe installer, fallback to .msi
    let asset = rel
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_lowercase();
            n.ends_with("-setup.exe") || n.ends_with(".exe")
        })
        .or_else(|| {
            rel.assets
                .iter()
                .find(|a| a.name.to_lowercase().ends_with(".msi"))
        });

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: latest_ver,
        has_update,
        release_name: rel.name.unwrap_or_else(|| rel.tag_name.clone()),
        notes: rel.body.unwrap_or_default(),
        published_at: rel.published_at.unwrap_or_default(),
        release_url: rel.html_url,
        asset_name: asset.map(|a| a.name.clone()),
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size: asset.map(|a| a.size),
    })
}

pub fn download_and_launch_update(
    url: &str,
    asset_name: &str,
    expected_size: Option<u64>,
    progress: Option<&ProgressEmitter>,
) -> Result<String, String> {
    // Only allow official GitHub release download URLs for safety
    if !(url.starts_with("https://github.com/arnabpluxury/kyrus-manager/")
        || url.starts_with("https://objects.githubusercontent.com/")
        || url.starts_with("https://release-assets.githubusercontent.com/"))
    {
        return Err("Refusing update download from untrusted host".into());
    }

    let safe_name: String = asset_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_' || *c == ' ')
        .collect();
    if safe_name.is_empty() {
        return Err("Invalid installer filename".into());
    }

    let dir = std::env::temp_dir().join("kyrus-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(&safe_name);

    if let Some(p) = progress {
        p.emit("downloading", &safe_name, 0, expected_size.unwrap_or(0), 0, true);
    }

    let mut file = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    let total_hint = expected_size.unwrap_or(0);

    winhttp_get_stream(url, "application/octet-stream", |chunk, read, hdr_total| {
        file.write_all(chunk).map_err(|e| e.to_string())?;
        if let Some(p) = progress {
            let total = if hdr_total > 0 { hdr_total } else { total_hint };
            p.emit("downloading", &safe_name, read, total, read, false);
        }
        Ok(())
    })?;
    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    if let Some(p) = progress {
        p.emit("installing", &format!("Launching {safe_name}"), 1, 1, 0, true);
    }

    let dest_str = dest.to_string_lossy().to_string();
    if dest_str.to_lowercase().ends_with(".msi") {
        std::process::Command::new("msiexec")
            .args(["/i", &dest_str])
            .spawn()
            .map_err(|e| e.to_string())?;
    } else {
        std::process::Command::new(&dest)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    if let Some(p) = progress {
        p.finish("Installer launched");
    }

    Ok(format!("Launched update installer: {safe_name}"))
}
