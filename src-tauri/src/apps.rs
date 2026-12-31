use crate::cache::{self, TimedCache};
use crate::models::{InstalledApp, UninstallResult};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use once_cell::sync::Lazy;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use winreg::enums::*;
use winreg::RegKey;

static APPS_CACHE: Lazy<TimedCache<Vec<InstalledApp>>> =
    Lazy::new(|| TimedCache::new(Duration::from_secs(60)));

fn read_string(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name)
        .ok()
        .filter(|s| !s.is_empty())
}

fn read_dword(key: &RegKey, name: &str) -> Option<u32> {
    key.get_value::<u32, _>(name).ok()
}

fn expand_env_vars(raw: &str) -> String {
    if !raw.contains('%') {
        return raw.to_string();
    }
    let mut out = raw.to_string();
    for var in [
        "SystemRoot",
        "WINDIR",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "LOCALAPPDATA",
        "APPDATA",
        "USERPROFILE",
        "ProgramData",
    ] {
        if let Ok(val) = std::env::var(var) {
            let needle_lo = format!("%{}%", var.to_lowercase());
            if out.to_lowercase().contains(&needle_lo) {
                // Case-insensitive replace
                let mut res = String::with_capacity(out.len());
                let lo = out.to_lowercase();
                let mut idx = 0;
                while let Some(pos) = lo[idx..].find(&needle_lo) {
                    res.push_str(&out[idx..idx + pos]);
                    res.push_str(&val);
                    idx += pos + needle_lo.len();
                }
                res.push_str(&out[idx..]);
                out = res;
            }
        }
    }
    out
}

/// Encode 32-bit BGRA pixels (top-down) into a crisp true-alpha PNG data URI.
fn bgra_to_png_data_uri(bgra: &[u8], width: u32, height: u32) -> Option<String> {
    let mut rgba = Vec::with_capacity(bgra.len());
    let mut any_alpha = false;
    for px in bgra.chunks_exact(4) {
        if px[3] != 0 {
            any_alpha = true;
        }
    }
    for px in bgra.chunks_exact(4) {
        rgba.push(px[2]); // R
        rgba.push(px[1]); // G
        rgba.push(px[0]); // B
        // Legacy non-alpha 24-bit icons have all-0 alpha; treat non-black pixels as opaque
        let a = if any_alpha {
            px[3]
        } else if px[0] == 0 && px[1] == 0 && px[2] == 0 {
            0
        } else {
            255
        };
        rgba.push(a);
    }

    let mut png_bytes = Vec::with_capacity(2048);
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
    }
    Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(png_bytes)
    ))
}

#[cfg(windows)]
fn hicon_to_png_data_uri(icon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<String> {
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DrawIconEx, DI_NORMAL};

    let size = 40i32;
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return None;
        }
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size, // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0 as u32,
            ..Default::default()
        };
        let info = BITMAPINFO {
            bmiHeader: header,
            bmiColors: [Default::default()],
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(hdc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(hdc);
            return None;
        };
        if dib.is_invalid() || bits.is_null() {
            let _ = DeleteDC(hdc);
            return None;
        }
        let len = (size * size * 4) as usize;
        std::ptr::write_bytes(bits as *mut u8, 0, len);
        let old = SelectObject(hdc, dib.into());
        let _ = DrawIconEx(hdc, 0, 0, icon, size, size, 0, None, DI_NORMAL);
        let slice = std::slice::from_raw_parts(bits as *const u8, len);
        let res = bgra_to_png_data_uri(slice, size as u32, size as u32);
        SelectObject(hdc, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(hdc);
        res
    }
}

#[cfg(windows)]
fn extract_icon_with_index_uncached(path: &str, index: i32) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{
        ExtractIconExW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

    // Direct PNG / WebP / JPEG image files (common for Electron, Steam, Store apps)
    let lower = path.to_lowercase();
    if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".webp") {
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.len() > 64 && bytes.len() < 512 * 1024 {
                let mime = if lower.ends_with(".png") {
                    "image/png"
                } else if lower.ends_with(".webp") {
                    "image/webp"
                } else {
                    "image/jpeg"
                };
                return Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)));
            }
        }
    }

    let wide: Vec<u16> = Path::new(path)
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();

    unsafe {
        // 1. Try ExtractIconExW with exact resource index
        let mut large = [HICON::default(); 1];
        let count = ExtractIconExW(
            windows::core::PCWSTR(wide.as_ptr()),
            index,
            Some(large.as_mut_ptr()),
            None,
            1,
        );
        if count > 0 && !large[0].is_invalid() {
            let png = hicon_to_png_data_uri(large[0]);
            let _ = DestroyIcon(large[0]);
            if png.is_some() {
                return png;
            }
        }

        // 2. Fallback to Windows Explorer/Settings SHGetFileInfoW (handles .lnk, .ico, .exe, .msi)
        let mut shfi = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            windows::core::PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut shfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok != 0 && !shfi.hIcon.is_invalid() {
            let png = hicon_to_png_data_uri(shfi.hIcon);
            let _ = DestroyIcon(shfi.hIcon);
            return png;
        }
    }
    None
}

#[cfg(windows)]
pub(crate) fn extract_icon_base64_pub(path: &str) -> Option<String> {
    extract_icon_index_cached(path, 0)
}

#[cfg(not(windows))]
pub(crate) fn extract_icon_base64_pub(_path: &str) -> Option<String> {
    None
}

/// Fast parallel cached batch icon extractor for Processes, Startup, Services, and Overview rows.
pub fn get_exe_icons_batch(paths: Vec<String>) -> HashMap<String, String> {
    let mut unique: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw in paths {
        let trimmed = raw.trim().trim_matches('"').to_string();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            unique.push(trimmed);
        }
    }

    unique
        .into_par_iter()
        .filter_map(|p| {
            let icon = extract_icon_base64_pub(&p)?;
            Some((p, icon))
        })
        .collect()
}

#[cfg(windows)]
fn extract_icon_index_cached(path: &str, index: i32) -> Option<String> {
    let key = format!("{path}#{index}");
    cache::cached_icon(&key, || extract_icon_with_index_uncached(path, index))
}

#[cfg(not(windows))]
fn extract_icon_index_cached(_path: &str, _index: i32) -> Option<String> {
    None
}

/// Parse `"C:\Path\App.exe",-101` or `C:\Path\App.exe,0` into `(expanded_path, icon_index)`.
fn parse_icon_spec(raw: &str) -> Option<(String, i32)> {
    let expanded = expand_env_vars(raw.trim());
    let (path_part, idx) = if let Some((l, r)) = expanded.rsplit_once(',') {
        if let Ok(n) = r.trim().parse::<i32>() {
            (l, n)
        } else {
            (expanded.as_str(), 0)
        }
    } else {
        (expanded.as_str(), 0)
    };
    let cleaned = path_part.trim().trim_matches('"').trim();
    if cleaned.is_empty() {
        return None;
    }
    if Path::new(cleaned).exists() {
        return Some((cleaned.to_string(), idx));
    }
    // Sometimes UninstallString has command arguments after .exe
    let lo = cleaned.to_lowercase();
    if let Some(pos) = lo.find(".exe") {
        let exe = cleaned[..pos + 4].trim().trim_matches('"');
        if Path::new(exe).exists() {
            return Some((exe.to_string(), 0));
        }
    }
    None
}

fn icon_from_display_or_uninstall(
    display_icon: Option<&str>,
    uninstall: Option<&str>,
) -> Option<String> {
    for raw in [display_icon, uninstall].into_iter().flatten() {
        if let Some((path, idx)) = parse_icon_spec(raw) {
            if let Some(icon) = extract_icon_index_cached(&path, idx) {
                return Some(icon);
            }
        }
    }
    None
}

fn icon_from_install_dir(dir: &str) -> Option<String> {
    let expanded = expand_env_vars(dir.trim().trim_matches('"'));
    let root = Path::new(&expanded);
    if !root.is_dir() {
        return None;
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten().take(48) {
            let p = e.path();
            let ext = p
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext == "exe" || ext == "ico" {
                candidates.push(p);
            }
        }
    }
    candidates.sort_by_key(|p| {
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if name.contains("uninstall")
            || name.contains("unins")
            || name.contains("setup")
            || name.contains("update")
            || name.contains("crash")
        {
            2
        } else {
            0
        }
    });
    for p in candidates.into_iter().take(4) {
        if let Some(icon) = extract_icon_index_cached(&p.to_string_lossy(), 0) {
            return Some(icon);
        }
    }
    None
}

/// Index Start Menu `.lnk` shortcuts once so apps without `DisplayIcon` match Windows Settings icons.
fn build_start_menu_index() -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    let mut roots = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        roots.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(ad).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    for root in roots {
        if !root.exists() {
            continue;
        }
        for entry in walkdir::WalkDir::new(root)
            .max_depth(3)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let p = entry.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false)
            {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    let key = stem.to_lowercase();
                    if !key.contains("uninstall") && !key.contains("readme") && !key.contains("help") {
                        map.entry(key).or_insert_with(|| p.to_path_buf());
                    }
                }
            }
        }
    }
    map
}

/// Resolve high-DPI PNG logo for an MSIX / Windows Store app directly from its `AppxManifest.xml`.
fn resolve_appx_logo(install_dir: &str) -> Option<String> {
    let root = Path::new(install_dir);
    let manifest_path = root.join("AppxManifest.xml");
    let xml = std::fs::read_to_string(&manifest_path).ok()?;

    // Extract Logo path from <Logo>...</Logo> or Square44x44Logo="..." / Square150x150Logo="..."
    let mut rel_candidates: Vec<String> = Vec::new();
    for attr in ["Square44x44Logo=\"", "Square150x150Logo=\"", "Square71x71Logo=\""] {
        if let Some(pos) = xml.find(attr) {
            let rest = &xml[pos + attr.len()..];
            if let Some(end) = rest.find('"') {
                rel_candidates.push(rest[..end].to_string());
            }
        }
    }
    if let Some(pos) = xml.find("<Logo>") {
        let rest = &xml[pos + 6..];
        if let Some(end) = rest.find("</Logo>") {
            rel_candidates.push(rest[..end].trim().to_string());
        }
    }

    for rel in rel_candidates {
        let clean_rel = rel.replace('/', "\\");
        let direct = root.join(&clean_rel);
        if direct.is_file() {
            if let Some(uri) = extract_icon_index_cached(&direct.to_string_lossy(), 0) {
                return Some(uri);
            }
        }
        // Windows Store packages store scaled variants: e.g. Logo.scale-200.png or Logo.targetsize-48.png
        if let (Some(parent), Some(stem)) = (direct.parent(), direct.file_stem().and_then(|s| s.to_str())) {
            if let Ok(rd) = std::fs::read_dir(parent) {
                let prefix = format!("{}.", stem.to_lowercase());
                let mut matches: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        let name = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        name.starts_with(&prefix) && name.ends_with(".png") && !name.contains("contrast-")
                    })
                    .collect();
                matches.sort_by_key(|p| {
                    let n = p
                        .file_name()
                        .and_then(|x| x.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    if n.contains("targetsize-48") || n.contains("scale-200") {
                        0
                    } else if n.contains("targetsize-32") || n.contains("scale-150") || n.contains("scale-100") {
                        1
                    } else {
                        2
                    }
                });
                if let Some(best) = matches.first() {
                    if let Some(uri) = extract_icon_index_cached(&best.to_string_lossy(), 0) {
                        return Some(uri);
                    }
                }
            }
        }
    }
    None
}

struct RawAppRow {
    id: String,
    name: String,
    publisher: Option<String>,
    version: Option<String>,
    install_date: Option<String>,
    install_location: Option<String>,
    uninstall_string: Option<String>,
    quiet_uninstall_string: Option<String>,
    display_icon: Option<String>,
    estimated_size_bytes: Option<u64>,
    source: String,
    architecture: String,
}

fn collect_raw(
    root: &RegKey,
    subpath: &str,
    prefix: &str,
    arch: &str,
    out: &mut Vec<RawAppRow>,
    seen: &mut HashSet<String>,
) {
    let Ok(uninstall) = root.open_subkey_with_flags(subpath, KEY_READ) else {
        return;
    };
    for name in uninstall.enum_keys().filter_map(|k| k.ok()) {
        let Ok(key) = uninstall.open_subkey(&name) else {
            continue;
        };
        let Some(display_name) = read_string(&key, "DisplayName") else {
            continue;
        };
        if read_dword(&key, "SystemComponent").unwrap_or(0) == 1 {
            continue;
        }
        let id = format!("{prefix}:{name}");
        if !seen.insert(id.clone()) {
            continue;
        }
        out.push(RawAppRow {
            id,
            name: display_name,
            publisher: read_string(&key, "Publisher"),
            version: read_string(&key, "DisplayVersion"),
            install_date: read_string(&key, "InstallDate"),
            install_location: read_string(&key, "InstallLocation"),
            uninstall_string: read_string(&key, "UninstallString"),
            quiet_uninstall_string: read_string(&key, "QuietUninstallString"),
            display_icon: read_string(&key, "DisplayIcon"),
            estimated_size_bytes: read_dword(&key, "EstimatedSize").map(|kb| kb as u64 * 1024),
            source: "Win32".into(),
            architecture: arch.into(),
        });
    }
}

/// Fast direct registry enumeration of user-facing Windows Store / MSIX apps (zero PowerShell!).
fn collect_store_apps(out: &mut Vec<RawAppRow>, seen: &mut HashSet<String>) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(pkgs) = hkcu.open_subkey_with_flags(
        r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages",
        KEY_READ,
    ) else {
        return;
    };

    for pkg_full in pkgs.enum_keys().filter_map(|k| k.ok()) {
        let Ok(key) = pkgs.open_subkey(&pkg_full) else {
            continue;
        };
        let Some(root_folder) = read_string(&key, "PackageRootFolder") else {
            continue;
        };
        let display_name = read_string(&key, "DisplayName").unwrap_or_default();
        // Skip system/framework/resource-only packages (`@{...}` unresolved or runtime libs)
        if display_name.is_empty()
            || display_name.starts_with("@{")
            || display_name.starts_with("ms-resource:")
            || pkg_full.contains(".VCLibs")
            || pkg_full.contains(".UI.Xaml")
            || pkg_full.contains(".NET.")
            || pkg_full.contains("Framework")
        {
            continue;
        }
        let id = format!("MSIX:{pkg_full}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let parts: Vec<&str> = pkg_full.split('_').collect();
        let version = parts.get(1).map(|s| s.to_string());
        let arch = parts.get(2).unwrap_or(&"msix").to_string();
        out.push(RawAppRow {
            id,
            name: display_name,
            publisher: read_string(&key, "Publisher")
                .map(|p| p.trim_start_matches("CN=").split(',').next().unwrap_or(&p).to_string()),
            version,
            install_date: None,
            install_location: Some(root_folder),
            uninstall_string: Some(format!(
                "powershell -NoProfile -Command \"Remove-AppxPackage -Package '{pkg_full}'\""
            )),
            quiet_uninstall_string: Some(format!(
                "powershell -NoProfile -Command \"Remove-AppxPackage -Package '{pkg_full}'\""
            )),
            display_icon: None,
            estimated_size_bytes: None,
            source: "Store".into(),
            architecture: arch,
        });
    }
}

fn compute_installed_apps() -> Vec<InstalledApp> {
    let mut raw = Vec::with_capacity(320);
    let mut seen = HashSet::with_capacity(320);

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    collect_raw(
        &hklm,
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKLM:native",
        "x64",
        &mut raw,
        &mut seen,
    );
    collect_raw(
        &hklm,
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKLM:x86",
        "x86",
        &mut raw,
        &mut seen,
    );
    collect_raw(
        &hkcu,
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKCU:user",
        "user",
        &mut raw,
        &mut seen,
    );
    collect_store_apps(&mut raw, &mut seen);

    let start_menu = build_start_menu_index();

    let mut out: Vec<InstalledApp> = raw
        .into_par_iter()
        .map(|r| {
            let mut icon_base64 = if r.source == "Store" {
                r.install_location.as_deref().and_then(resolve_appx_logo)
            } else {
                icon_from_display_or_uninstall(
                    r.display_icon.as_deref(),
                    r.uninstall_string.as_deref(),
                )
            };
            if icon_base64.is_none() {
                if let Some(loc) = r.install_location.as_deref() {
                    icon_base64 = icon_from_install_dir(loc);
                }
            }
            if icon_base64.is_none() {
                let lo = r.name.to_lowercase();
                if let Some(lnk) = start_menu.get(&lo).or_else(|| {
                    start_menu
                        .iter()
                        .find(|(k, _)| k.len() >= 4 && (lo.starts_with(k.as_str()) || k.starts_with(&lo)))
                        .map(|(_, v)| v)
                }) {
                    icon_base64 = extract_icon_index_cached(&lnk.to_string_lossy(), 0);
                }
            }
            InstalledApp {
                id: r.id,
                name: r.name,
                publisher: r.publisher,
                version: r.version,
                install_date: r.install_date,
                install_location: r.install_location,
                uninstall_string: r.uninstall_string,
                quiet_uninstall_string: r.quiet_uninstall_string,
                estimated_size_bytes: r.estimated_size_bytes,
                icon_base64,
                source: r.source,
                architecture: r.architecture,
            }
        })
        .collect();

    out.sort_unstable_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    APPS_CACHE.get_or_compute(compute_installed_apps)
}

pub fn invalidate_apps_cache() {
    APPS_CACHE.invalidate();
}

fn find_app(id: &str) -> Option<InstalledApp> {
    list_installed_apps().into_iter().find(|a| a.id == id)
}

fn parse_command_line(cmd: &str) -> (String, Vec<String>) {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in cmd.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' if !in_quotes => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    if parts.is_empty() {
        return (cmd.to_string(), vec![]);
    }
    let exe = parts.remove(0);
    (exe, parts)
}

fn spawn_uninstaller(command: &str) -> Result<(), String> {
    spawn_uninstaller_tracked(command).map(|_| ())
}

pub(crate) fn spawn_uninstaller_tracked(command: &str) -> Result<std::process::Child, String> {
    let (exe, args) = parse_command_line(command);
    let mut cmd = Command::new(&exe);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn().map_err(|e| e.to_string())
}

pub(crate) fn spawn_auto_advance_once() {
    thread::spawn(auto_click_uninstaller_buttons);
}

#[cfg(windows)]
fn auto_click_uninstaller_buttons() {
    use uiautomation::controls::ControlType;
    use uiautomation::types::UIProperty;
    use uiautomation::variants::Variant;
    use uiautomation::{UIAutomation, UIMatcher};

    let labels = [
        "Next", "Yes", "OK", "Uninstall", "Remove", "Continue", "Finish", "Close", "Accept",
        "&Next", "&Yes", "&OK", "&Uninstall", "&Finish",
    ];

    for _ in 0..40 {
        thread::sleep(Duration::from_millis(600));
        let automation = match UIAutomation::new() {
            Ok(a) => a,
            Err(_) => continue,
        };
        let root = match automation.get_root_element() {
            Ok(r) => r,
            Err(_) => continue,
        };
        for label in labels {
            let matcher: UIMatcher = automation
                .create_matcher()
                .from(root.clone())
                .control_type(ControlType::Button)
                .name(label)
                .depth(12)
                .timeout(200);
            if let Ok(btn) = matcher.find_first() {
                let _ = btn.click();
                thread::sleep(Duration::from_millis(350));
            }
            let _ = UIProperty::Name;
            let _ = Variant::from(label);
        }
    }
}

#[cfg(not(windows))]
fn auto_click_uninstaller_buttons() {}

pub fn uninstall_app(id: &str, prefer_quiet: bool, auto_advance: bool) -> UninstallResult {
    let Some(app) = find_app(id) else {
        return UninstallResult {
            id: id.into(),
            started: false,
            mode: "none".into(),
            message: "Application not found".into(),
        };
    };

    let quiet = app.quiet_uninstall_string.clone();
    let normal = app.uninstall_string.clone();

    let (cmd, mode) = if prefer_quiet {
        if let Some(q) = quiet {
            (Some(q), "quiet")
        } else if let Some(n) = normal {
            (Some(n), "interactive")
        } else {
            (None, "none")
        }
    } else if let Some(n) = normal.or(quiet) {
        (Some(n), "interactive")
    } else {
        (None, "none")
    };

    let Some(command) = cmd else {
        return UninstallResult {
            id: id.into(),
            started: false,
            mode: mode.into(),
            message: "No uninstall command registered".into(),
        };
    };

    match spawn_uninstaller(&command) {
        Ok(()) => {
            invalidate_apps_cache();
            if auto_advance && mode == "interactive" {
                thread::spawn(auto_click_uninstaller_buttons);
            }
            UninstallResult {
                id: id.into(),
                started: true,
                mode: mode.into(),
                message: format!("Started uninstaller for {}", app.name),
            }
        }
        Err(e) => UninstallResult {
            id: id.into(),
            started: false,
            mode: mode.into(),
            message: e,
        },
    }
}

#[allow(dead_code)]
pub fn uninstall_many(
    ids: Vec<String>,
    prefer_quiet: bool,
    auto_advance: bool,
) -> Vec<UninstallResult> {
    ids.into_iter()
        .map(|id| uninstall_app(&id, prefer_quiet, auto_advance))
        .collect()
}

pub fn app_size_bytes(id: &str) -> u64 {
    let Some(app) = find_app(id) else {
        return 0;
    };
    if let Some(sz) = app.estimated_size_bytes {
        return sz;
    }
    if let Some(loc) = app.install_location {
        return crate::storage::path_size(&loc);
    }
    0
}
