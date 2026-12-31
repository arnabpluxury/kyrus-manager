//! Bloatware Free Operation — fast single-pass AppX + provisioned + Defender + native SCM telemetry scan.

use crate::progress::ProgressEmitter;
use crate::shellutil;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BloatItem {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub publisher: String,
    pub version: String,
    pub size_bytes: u64,
    pub reason: String,
    pub severity: String,
    pub removable: bool,
    pub provisioned: bool,
    pub path: String,
    pub details: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BloatScanResult {
    pub items: Vec<BloatItem>,
    pub scanned_packages: u64,
    pub threat_count: u64,
    pub bloat_count: u64,
    pub reclaimable_bytes: u64,
    pub elevated: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BloatRemoveResult {
    pub id: String,
    pub ok: bool,
    pub message: String,
}

fn ps_json(script: &str) -> Result<String, String> {
    shellutil::powershell_json(script)
}

const BLOAT_PATTERNS: &[&str] = &[
    "Microsoft.BingNews",
    "Microsoft.BingWeather",
    "Microsoft.BingSearch",
    "Microsoft.GetHelp",
    "Microsoft.Getstarted",
    "Microsoft.MicrosoftOfficeHub",
    "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.People",
    "Microsoft.SkypeApp",
    "Microsoft.WindowsFeedbackHub",
    "Microsoft.XboxApp",
    "Microsoft.Xbox.TCUI",
    "Microsoft.XboxGameOverlay",
    "Microsoft.XboxGamingOverlay",
    "Microsoft.XboxIdentityProvider",
    "Microsoft.XboxSpeechToTextOverlay",
    "Microsoft.GamingApp",
    "Microsoft.ZuneMusic",
    "Microsoft.ZuneVideo",
    "Microsoft.YourPhone",
    "Microsoft.WindowsMaps",
    "Microsoft.WindowsSoundRecorder",
    "Microsoft.MixedReality.Portal",
    "Microsoft.Microsoft3DViewer",
    "Microsoft.Print3D",
    "Microsoft.OneConnect",
    "Microsoft.549981C3F5F10",
    "Clipchamp.Clipchamp",
    "Microsoft.Todos",
    "Microsoft.PowerAutomateDesktop",
    "MicrosoftTeams",
    "MSTeams",
    "Microsoft.OutlookForWindows",
    "MicrosoftCorporationII.QuickAssist",
    "MicrosoftWindows.Client.WebExperience",
    "Microsoft.Windows.DevHome",
    "Microsoft.GamingServices",
    "Disney",
    "Spotify",
    "TikTok",
    "Facebook",
    "Instagram",
    "Netflix",
    "PrimeVideo",
    "LinkedIn",
    "CandyCrush",
    "BubbleWitch",
    "MarchofEmpires",
    "RoyalRevolt",
    "FarmVille",
    "Asphalt",
    "Dolby",
    "McAfee",
    "Norton",
    "WildTangent",
    "Booking",
    "AdobeNotificationClient",
    "king.com",
];

fn classify_package(name: &str) -> Option<(String, String)> {
    let lower = name.to_lowercase();
    for pat in BLOAT_PATTERNS {
        if lower.contains(&pat.to_lowercase()) {
            let severity = if pat.contains("Xbox")
                || pat.contains("Bing")
                || pat.contains("Candy")
                || pat.contains("McAfee")
                || pat.contains("Teams")
            {
                "high"
            } else {
                "medium"
            };
            return Some((
                format!("Matches known bloat pattern: {pat}"),
                severity.into(),
            ));
        }
    }
    None
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PsPkg {
    name: Option<String>,
    package_full_name: Option<String>,
    publisher: Option<String>,
    version: Option<String>,
    install_location: Option<String>,
    is_framework: Option<bool>,
    signature_kind: Option<String>,
    provisioned: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PsThreat {
    threat_name: Option<String>,
    resources: Option<String>,
    status: Option<String>,
    detection_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CombinedBloat {
    pkgs: Option<Vec<PsPkg>>,
    threats: Option<Vec<PsThreat>>,
}

pub fn scan_bloatware(progress: Option<&ProgressEmitter>) -> Result<BloatScanResult, String> {
    if let Some(p) = progress {
        p.emit(
            "scanning",
            "Enumerating AppX packages, Defender & telemetry services",
            0,
            0,
            0,
            true,
        );
    }

    // Run native Win32 SCM telemetry check in parallel with ONE combined PowerShell query (3x faster than 3 sequential PS boots).
    let (ps_res, svc_items) = rayon::join(
        || {
            let script = r#"
$ErrorActionPreference='SilentlyContinue'
$pkgs = @(Get-AppxPackage -AllUsers -ErrorAction SilentlyContinue | ForEach-Object {
  [PSCustomObject]@{
    Name=$_.Name; PackageFullName=$_.PackageFullName; Publisher=$_.Publisher;
    Version="$($_.Version)"; InstallLocation="$($_.InstallLocation)";
    IsFramework=[bool]$_.IsFramework; SignatureKind="$($_.SignatureKind)"; Provisioned=$false
  }
})
$prov = @(Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | ForEach-Object {
  [PSCustomObject]@{
    Name=$_.DisplayName; PackageFullName=$_.PackageName; Publisher='Provisioned';
    Version="$($_.Version)"; InstallLocation=''; IsFramework=$false; SignatureKind='Store'; Provisioned=$true
  }
})
$threats = @(Get-MpThreatDetection -ErrorAction SilentlyContinue | Select-Object -First 100 | ForEach-Object {
  [PSCustomObject]@{
    ThreatName=("$($_.ThreatName)");
    Resources=(($($_.Resources) | Out-String).Trim()); Status=("$($_.CurrentThreatExecutionStatusID)");
    DetectionId=("$($_.DetectionID)")
  }
})
[PSCustomObject]@{ Pkgs=@($pkgs + $prov); Threats=$threats } | ConvertTo-Json -Depth 4 -Compress
"#;
            ps_json(script).unwrap_or_else(|_| "{}".into())
        },
        || {
            let target_names = [
                "DiagTrack",
                "dmwappushservice",
                "SysMain",
                "WSearch",
                "RetailDemo",
                "XboxGipSvc",
                "XblAuthManager",
                "XblGameSave",
                "XboxNetApiSvc",
            ];
            let mut out = Vec::new();
            if let Ok(all_svcs) = crate::services::list_services() {
                for s in all_svcs {
                    if target_names.iter().any(|t| t.eq_ignore_ascii_case(&s.name))
                        && !s.start_type.eq_ignore_ascii_case("Disabled")
                    {
                        out.push(BloatItem {
                            id: format!("svc:{}", s.name),
                            name: if s.display_name.is_empty() {
                                s.name.clone()
                            } else {
                                s.display_name
                            },
                            kind: "service".into(),
                            publisher: "Windows".into(),
                            version: s.start_type.clone(),
                            size_bytes: 0,
                            reason: format!(
                                "Background service tied to telemetry, indexing, or Xbox ({})",
                                s.status
                            ),
                            severity: "low".into(),
                            removable: true,
                            provisioned: false,
                            path: s.name,
                            details: format!("StartType={}", s.start_type),
                        });
                    }
                }
            }
            out
        },
    );

    let parsed: CombinedBloat = serde_json::from_str(&ps_res).unwrap_or(CombinedBloat {
        pkgs: None,
        threats: None,
    });
    let pkgs = parsed.pkgs.unwrap_or_default();
    let threats = parsed.threats.unwrap_or_default();
    let scanned = pkgs.len() as u64;

    let critical = [
        "Microsoft.WindowsStore",
        "Microsoft.WindowsCalculator",
        "Microsoft.Windows.Photos",
        "Microsoft.WindowsNotepad",
        "Microsoft.DesktopAppInstaller",
        "Microsoft.WindowsTerminal",
        "Microsoft.UI.Xaml",
        "Microsoft.VCLibs",
        "Microsoft.NET",
        "windows.immersivecontrolpanel",
        "Microsoft.Windows.ShellExperienceHost",
        "Microsoft.Windows.StartMenuExperienceHost",
        "Microsoft.LockApp",
        "Microsoft.SecHealthUI",
    ];

    let mut items = Vec::new();
    for pkg in &pkgs {
        let name = pkg.name.clone().unwrap_or_default();
        if pkg.is_framework.unwrap_or(false) {
            continue;
        }
        if critical
            .iter()
            .any(|c| name.eq_ignore_ascii_case(c) || name.starts_with(c))
        {
            continue;
        }
        if let Some((reason, severity)) = classify_package(&name) {
            let id = pkg
                .package_full_name
                .clone()
                .unwrap_or_else(|| format!("pkg:{name}"));
            let provisioned = pkg.provisioned.unwrap_or(false);
            items.push(BloatItem {
                id,
                name,
                kind: if provisioned {
                    "provisioned".into()
                } else {
                    "appx".into()
                },
                publisher: pkg.publisher.clone().unwrap_or_default(),
                version: pkg.version.clone().unwrap_or_default(),
                size_bytes: 0,
                reason,
                severity,
                removable: true,
                provisioned,
                path: pkg.install_location.clone().unwrap_or_default(),
                details: pkg.signature_kind.clone().unwrap_or_default(),
            });
        }
    }

    let threat_count = threats.len() as u64;
    for t in threats {
        let name = t.threat_name.unwrap_or_else(|| "Unknown threat".into());
        let id = format!("threat:{}", t.detection_id.unwrap_or_else(|| name.clone()));
        items.push(BloatItem {
            id,
            name,
            kind: "threat".into(),
            publisher: "Microsoft Defender".into(),
            version: String::new(),
            size_bytes: 0,
            reason: "Defender threat detection: review and remediate".into(),
            severity: "critical".into(),
            removable: true,
            provisioned: false,
            path: t.resources.unwrap_or_default(),
            details: t.status.unwrap_or_default(),
        });
    }

    items.extend(svc_items);

    items.sort_unstable_by(|a, b| {
        severity_rank(&b.severity)
            .cmp(&severity_rank(&a.severity))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let bloat_count = items.iter().filter(|i| i.kind != "threat").count() as u64;
    let reclaimable: u64 = items.iter().map(|i| i.size_bytes).sum();
    let elevated = crate::admin::is_elevated();
    let mut notes = vec![
        "Every item is listed with its exact reason; nothing is removed until you confirm.".into(),
        "AppX removals use Remove-AppxPackage and Remove-AppxProvisionedPackage (admin recommended).".into(),
        "Core system packages (Store, Photos, Calculator, Shell) are never flagged.".into(),
    ];
    if !elevated {
        notes.push("Not elevated: run as Administrator to remove provisioned OEM packages and disable protected services.".into());
    }

    if let Some(p) = progress {
        p.finish(&format!("{} items · {} threats", items.len(), threat_count));
    }

    Ok(BloatScanResult {
        items,
        scanned_packages: scanned,
        threat_count,
        bloat_count,
        reclaimable_bytes: reclaimable,
        elevated,
        notes,
    })
}

fn severity_rank(s: &str) -> u8 {
    match s {
        "critical" => 4,
        "high" => 3,
        "medium" => 2,
        "low" => 1,
        _ => 0,
    }
}

pub fn remove_bloat_items(ids: Vec<String>) -> Vec<BloatRemoveResult> {
    ids.into_iter()
        .map(|id| match remove_one(&id) {
            Ok(msg) => BloatRemoveResult {
                id,
                ok: true,
                message: msg,
            },
            Err(e) => BloatRemoveResult {
                id,
                ok: false,
                message: e,
            },
        })
        .collect()
}

fn remove_one(id: &str) -> Result<String, String> {
    if let Some(name) = id.strip_prefix("svc:") {
        let _ = crate::services::control_service(name, "stop");
        crate::services::control_service(name, "disabled")?;
        return Ok(format!("Service {name} stopped and disabled"));
    }
    if id.starts_with("threat:") {
        let _ = ps_json("Start-MpScan -ScanType QuickScan -ErrorAction SilentlyContinue; 'ok'")?;
        return Ok("Started Defender quick scan for threat remediation".into());
    }
    let safe = id.replace('\'', "''");
    let script = format!(
        r#"
$ErrorActionPreference='Stop'
$id = '{safe}'
$pkg = Get-AppxPackage -AllUsers | Where-Object {{ $_.PackageFullName -eq $id -or $_.Name -eq $id }} | Select-Object -First 1
if ($pkg) {{
  Remove-AppxPackage -Package $pkg.PackageFullName -AllUsers -ErrorAction SilentlyContinue
  Remove-AppxPackage -Package $pkg.PackageFullName -ErrorAction SilentlyContinue
  'removed-appx'
}} else {{
  $prov = Get-AppxProvisionedPackage -Online | Where-Object {{ $_.PackageName -eq $id -or $_.DisplayName -eq $id }} | Select-Object -First 1
  if ($prov) {{
    Remove-AppxProvisionedPackage -Online -PackageName $prov.PackageName | Out-Null
    'removed-provisioned'
  }} else {{
    throw 'Package not found'
  }}
}}
"#
    );
    let out = ps_json(&script)?;
    Ok(format!("Removed ({out})"))
}
