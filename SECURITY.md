# Security Policy & Audit Guide

Kyrus Manager is a native Windows system control center that runs with Administrator privileges when installed. We treat transparency and system safety as first-class requirements.

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.6.x` (Latest) | ✅ Actively maintained |
| `< 0.6.0` | ❌ Please update via GitHub Releases or the in-app updater |

## Zero-Telemetry & Network Transparency

Kyrus Manager is **100% local-first**:

- **No telemetry, analytics, crash reporting, or tracking IDs.**
- **No user accounts or cloud storage.**
- **Exact outbound network surface:**
  1. **Update check** ([`src-tauri/src/updater.rs`](src-tauri/src/updater.rs)): A single read-only HTTPS `GET` request via native Windows WinHTTP to `https://api.github.com/repos/arnabpluxury/kyrus-manager/releases/latest`.
  2. **Update download (explicit opt-in only)**: Downloads the official Windows installer asset from `github.com` / `objects.githubusercontent.com` **only** when the user explicitly clicks **Download & install**.
  3. **Hardware Lab Ping tool (explicit opt-in only)** ([`src-tauri/src/tools.rs`](src-tauri/src/tools.rs)): Performs TCP/ICMP latency checks to `1.1.1.1`, `8.8.8.8`, and `github.com` **only** when the user clicks **Start Live Ping** or **Ping Once**.

## Why Administrator Elevation Is Requested

Release installers elevate via UAC so native Win32 APIs can access protected Windows subsystems without spawning external tools:

| Capability | Native API / Mechanism | Source Module |
| --- | --- | --- |
| Direct NTFS `$MFT` fast scanning | `CreateFileW("\\.\C:")` + `FSCTL_GET_NTFS_VOLUME_DATA` | [`src-tauri/src/mft.rs`](src-tauri/src/mft.rs) |
| Windows Service control | `OpenSCManagerW` / `StartServiceW` / `ControlService` | [`src-tauri/src/services.rs`](src-tauri/src/services.rs) |
| Process suspend / resume / kill | `NtSuspendProcess` / `NtResumeProcess` / `TerminateProcess` | [`src-tauri/src/process.rs`](src-tauri/src/process.rs) |
| Hardware & SMART diagnostics | SMBIOS/CIM, Storage Reliability Counters, NVML (`nvidia-smi`) | [`src-tauri/src/hardware.rs`](src-tauri/src/hardware.rs) |
| Unlocked GPU 3D benchmarks | `wgpu 25` (DX12 / Vulkan) offscreen render target — zero driver setting changes | [`src-tauri/src/gpu_bench_native.rs`](src-tauri/src/gpu_bench_native.rs) |

## Safety Guardrails Built Into the App

- **Reversible same-volume deletions:** Deletes stage files atomically in `<Drive>:\.kyrus-trash\<job-id>\` so you can restore them via **Revert** in the top-bar Activity Ring.
- **Thermal cutoff watchdog:** Native GPU and CPU stress tests monitor live temperatures and automatically terminate workloads at your configured threshold (`82°C`, `86°C`, or `90°C`).
- **System & boot disk protection:** Offline/GPT disk actions block system and boot volumes.

## Reporting a Vulnerability

If you discover a security issue (privilege escalation flaw, command injection, unsafe file deletion path, or updater integrity issue), **please do not open a public issue**.

Instead, report it privately via **GitHub Security Advisories**:
https://github.com/arnabpluxury/kyrus-manager/security/advisories/new

We aim to acknowledge reports within 48 hours and publish a fix as promptly as possible.
