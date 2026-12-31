<p align="center">
  <img src="docs/readme/logo.png" width="96" alt="Kyrus Manager Logo" />
</p>

<h1 align="center">Kyrus Manager</h1>

<p align="center">
  <strong>One native Rust Windows control center replacing 11+ scattered system, hardware &amp; benchmark utilities.</strong><br />
  NTFS <code>$MFT</code> storage scanner · Unlocked DX12/Vulkan FurMark 3D benchmarks · CPU-Z / GPU-Z / HWMonitor / CrystalDiskInfo / DxDiag · Non-blocking uninstalls &amp; reversible deletes.
</p>

<p align="center">
  <a href="https://github.com/arnabpluxury/kyrus-manager/stargazers"><img src="https://img.shields.io/github/stars/arnabpluxury/kyrus-manager?style=flat-square&label=Stars&color=176c5b" alt="GitHub Stars" /></a>
  <a href="https://github.com/arnabpluxury/kyrus-manager/releases/latest"><img src="https://img.shields.io/github/v/release/arnabpluxury/kyrus-manager?style=flat-square&label=Latest&color=176c5b" alt="Latest Release" /></a>
  <a href="https://github.com/arnabpluxury/kyrus-manager/releases"><img src="https://img.shields.io/github/downloads/arnabpluxury/kyrus-manager/total?style=flat-square&label=Downloads&color=2b6cb0" alt="Total Downloads" /></a>
  <a href="https://github.com/arnabpluxury/kyrus-manager/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/arnabpluxury/kyrus-manager/ci.yml?branch=main&style=flat-square&label=Windows%20CI" alt="Windows CI" /></a>
  <img src="https://img.shields.io/badge/Installer-3.7%20MB%20NSIS%20%7C%205.2%20MB%20MSI-1f2937?style=flat-square" alt="Installer Size" />
  <img src="https://img.shields.io/badge/Telemetry-Zero%20%2F%20100%25%20Local-176c5b?style=flat-square" alt="Zero Telemetry" />
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20x64-b48736?style=flat-square" alt="Windows 10/11 x64" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Open%20Contribution-292f2d?style=flat-square" alt="License" /></a>
</p>

<p align="center">
  <a href="https://github.com/arnabpluxury/kyrus-manager/releases/latest"><img src="https://img.shields.io/badge/Download%20Windows%20Setup-(NSIS%20.exe)-176c5b?style=for-the-badge&logo=windows&logoColor=white" alt="Download NSIS Setup" /></a>
  &nbsp;
  <a href="https://github.com/arnabpluxury/kyrus-manager/releases/latest"><img src="https://img.shields.io/badge/Download%20Enterprise-(MSI)-2b6cb0?style=for-the-badge&logo=windows&logoColor=white" alt="Download MSI" /></a>
  &nbsp;
  <a href="https://ko-fi.com/arnabimperiale"><img src="https://img.shields.io/badge/Support-Ko--fi-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white" alt="Support on Ko-fi" /></a>
</p>

<p align="center">
  <a href="#why-choose-kyrus-manager">Why Kyrus</a> ·
  <a href="#visual-tour">Screenshots</a> ·
  <a href="#unlocked-fps-native-dx12--vulkan-benchmarks">Benchmarks</a> ·
  <a href="#built-for-trust--security">Trust &amp; Security</a> ·
  <a href="#install">Install</a> ·
  <a href="#build-from-source">Build from Source</a>
</p>

---

<p align="center">
  <img src="docs/readme/hero-overview.png" alt="Kyrus Manager Overview Workbench in Obsidian Dark Mode" width="940" />
</p>
<p align="center"><sub><b>Overview Workbench</b> · Live Rust background telemetry thread, connected volumes, detected brand status, top live processes, and instant <code>Ctrl+K</code> command search paired with the top-bar Activity Ring.</sub></p>

---

## Why Choose Kyrus Manager?

Power users on Windows normally have to install **a dozen separate closed-source utilities** just to understand and maintain one PC — half of them ad-supported, bundled with updaters, or trapped inside 1998 MMC dialogs.

**Kyrus Manager replaces them all with one `3.7 MB`, open-source, native Rust + Win32 application** — zero accounts, zero cloud, zero background bloat, and both **Matte Obsidian Dark** and **Creamy Pearl-Stone Light** modes.

| Instead of installing... | Built natively into Kyrus Manager | How Kyrus does it under the hood |
| --- | --- | --- |
| **WizTree / TreeSize** | **Storage &amp; Disk Treemap** | Direct NTFS `$MFT` volume reader (`\\.\C:`) with parallel Win32 `FindFirstFileExW` fallback, space prediction, and **O(1) atomic reversible deletes**. |
| **FurMark / 3D Stress Tools** | **Native Unlocked-FPS GPU 3D Bench** | Embedded Rust `wgpu 25` (DirectX 12 &amp; Vulkan) engine with **4 heavy 3D scenes** (Donut, Knot, Mandelbulb Raymarcher, Crystal Storm), GPU-drawn OSD + trace graph, `F11` fullscreen, and **VSync bypass without altering NVIDIA/AMD settings**. |
| **CPU-Z &amp; GPU-Z** | **Hardware &amp; Specs + GPU View** | Native CPUID instruction flags, SMBIOS CPU/Mainboard/BIOS, per-DIMM RAM SPD bars, 64-bit VRAM detection, NVML live clocks/power/fan, and **66 official auto-matched brand &amp; sub-product SVG banners** (`GeForce RTX/GTX`, `Intel Core`, `AMD Ryzen/Radeon`, `ASUS ROG`, `Samsung`, `WD_BLACK`, `Corsair`, etc.). |
| **CrystalDiskInfo &amp; CrystalDiskMark** | **SSD SMART Health &amp; Direct-I/O Disk Bench** | Live SMART temperatures, SSD wear bars, power-on hours, error counters, plus unbuffered (`FILE_FLAG_NO_BUFFERING` / `FILE_FLAG_WRITE_THROUGH`) `SEQ1M` &amp; `RND4K` IOPS speed tests. |
| **CPUID HWMonitor** | **Sensors &amp; Temps** | Live NVML GPU, Storage SMART, ACPI thermal zones, Battery, and optional LibreHardwareMonitor WMI bridge with session **Min / Current / Max** tracking and thermal callouts. |
| **Cinebench / AIDA64 Memory** | **CPU Per-Core &amp; RAM Bandwidth Bench** | Pure compiled Rust (`std::hint::black_box`) single-core, Win32 `SetThreadAffinityMask` per-core, and multi-core scoring + 256 MiB DRAM Read/Write/Copy (GB/s) &amp; 32 MiB pointer-chasing latency (ns). |
| **Windows Task Manager / Services** | **Processes, Services, Startup &amp; Scheduler** | Native Win32 SCM (`OpenSCManagerW`), `NtSuspendProcess` / `NtResumeProcess`, end process tree, priority control, startup registry editor, and Task Scheduler control. |
| **DxDiag** | **DxDiag View** | DirectX 12, WDDM display adapter modes, driver dates, audio devices, and Windows build summary in one panel. |
| **Revo Uninstaller / Debloaters** | **Applications &amp; Bloatware Free** | Windows Settings-grade transparent PNG app icons, quiet multi-app uninstallers tracked by PID (Pause / Resume / Stop from top-bar Activity Ring), and transparent AppX / OEM / Defender / telemetry audit. |
| **UFO Test / Dead-Pixel / TCPView / BatteryInfoView** | **Hardware Lab** | Live `rAF` Refresh Rate (Hz) verifier, fullscreen Dead-Pixel cycler, UFO motion clarity strip, native Rust TCP/ICMP Ping &amp; Jitter monitor, active Listening Ports inspector, and Battery wear/cycle health. |

---

## Visual Tour

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/readme/gpu-brands.png" alt="GPU view with official GeForce RTX logo banner" />
      <p align="center"><b>GPU &amp; Graphics (GPU-Z Class)</b><br /><sub>Auto-matched official sub-product banners (GeForce RTX/GTX, Radeon RX, Intel Arc) &amp; live NVML utilization/VRAM bars.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/readme/hardware-cpu.png" alt="Hardware & Specs CPU-Z view" />
      <p align="center"><b>Hardware &amp; Specs (CPU-Z · RAM · Mobo)</b><br /><sub>Core/thread topology, clocks, L2/L3 cache, native CPUID instruction flags, RAM SPD bars &amp; BIOS firmware.</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/readme/hardware-ssd-cream.png" alt="CrystalDiskInfo SMART Health in Creamy Pearl-Stone Light Mode" />
      <p align="center"><b>SSD &amp; SMART Health · Creamy Pearl-Stone Light Mode</b><br /><sub>Instant Obsidian Dark ↔ Creamy Light theme toggle with real vendor marks (Samsung, WD_BLACK, Crucial, SK hynix) &amp; life bars.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/readme/benchmarks-furmark.png" alt="Native Unlocked-FPS DX12/Vulkan FurMark 3D Benchmarks" />
      <p align="center"><b>Unlocked-FPS FurMark 3D &amp; System Benchmarks</b><br /><sub>4 native DX12/Vulkan heavy 3D scenes, fullscreen F11, live GPU OSD, plus CPU Per-Core, RAM GB/s &amp; Direct-I/O SSD tests.</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/readme/sensors-activity-ring.png" alt="HWMonitor Sensors & Top-Bar Activity Ring Popover" />
      <p align="center"><b>Sensors &amp; Temps + Top-Bar Activity Ring</b><br /><sub>HWMonitor Min/Current/Max tables paired with the top-bar progress ring to <b>Pause, Resume, Stop, or Revert (Undo)</b> background jobs from any screen.</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/readme/hardware-lab.png" alt="Hardware Lab Monitor & Network Diagnostics" />
      <p align="center"><b>Hardware Lab</b><br /><sub>Live Refresh Rate (Hz) verifier, fullscreen Dead-Pixel tester, UFO ghosting strip, Ping/Jitter, Listening Ports &amp; Battery wear.</sub></p>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/readme/control-center.png" alt="Control Center with 80+ Windows Launchers" width="820" />
</p>
<p align="center"><sub><b>Control Center</b> · 80+ categorized Windows Settings, MMC snap-ins, Win+X tools, and diagnostics launchers — all searchable via <code>Ctrl+K</code>.</sub></p>

---

## Unlocked-FPS Native DX12 / Vulkan Benchmarks

Every single benchmark in Kyrus Manager executes **100% real hardware workloads** — zero pre-written scores, zero simulated metrics, and zero WebView 60 FPS throttling.

- **How VSync Is Bypassed Safely:** Instead of touching your NVIDIA Control Panel or AMD Adrenalin global settings, `kyrus-manager.exe --gpu-bench` launches an isolated native **`wgpu 25` (DirectX 12 / Vulkan)** window that renders full exact-resolution (`720p`, `1080p`, `1440p`, `3440×1440`, `4K UHD`) offscreen frames synced via real GPU hardware fences (`queue.on_submitted_work_done`), while blitting the live preview + GPU-rendered FurMark OSD smoothly to your screen.
- **Live On-Screen Display (OSD) Inside the 3D Window:** Big live FPS readout, Avg / Min / Max / 1% Low / 0.1% Low, Frame Time (ms), GPU Temp / Max / Cutoff, Power W / Limit, Core Clock MHz, Fan %, VRAM MiB, and a live rolling **FPS + Temperature dual-trace graph**.
- **In-Window Hotkeys:** `F11` Fullscreen · `1`–`4` Switch heavy scenes live · `H` / `Space` Toggle HUD · `Esc` Stop &amp; return score.
- **Verified Real Hardware Run (`NVIDIA GeForce RTX 2070` · `1920×1080` · `FurMark 2 Knot` · 48 Fur Shells · Vulkan):**
  - **`100.0%` GPU Utilization** · **`173.8 W / 175 W` TDP** (`174.5 W` peak) · **`1,845 MHz`** core boost
  - **`303.2 FPS` Avg** (`202.4 FPS` 1% Low · `3.13 ms` avg frame time · `18,194` Score)

---

## Built for Trust &amp; Security

Running an elevated Windows system utility requires **earned trust**. Here is exactly how Kyrus Manager protects your machine and stays 100% auditable:

- **100% Local &amp; Zero Telemetry:** No user accounts, no analytics SDKs, no crash uploaders, no adware, and no background services left running after you close the app.
- **Single Auditable Outbound Endpoint:** The only network call Kyrus Manager makes on its own is a read-only HTTPS `GET` via native Windows WinHTTP to `api.github.com/repos/arnabpluxury/kyrus-manager/releases/latest` to check whether a newer GitHub Release exists. Updates are **never** downloaded or installed without your explicit click. Audit the full 180 lines yourself in [`src-tauri/src/updater.rs`](src-tauri/src/updater.rs).
- **Reversible Atomic Deletes:** Deleting files or folders on the same volume stages them atomically in `<Drive>:\.kyrus-trash\<job-id>\` so you can click **Revert** directly inside the top-bar Activity Ring if you change your mind.
- **Thermal Safety Cutoff Watchdog:** GPU &amp; CPU stress tests continuously monitor live NVML temperatures and automatically halt workloads at your chosen cutoff (`82°C`, `86°C`, or `90°C`).
- **Explicit Confirmations for Every Destructive Action:** Bloatware removal, disk offline/GPT init, service stops, and deletions always explain *why* an item is flagged and require confirmation.
- **Why Administrator Access Is Requested:** Release builds prompt via UAC so native Win32 APIs can read raw NTFS `$MFT` records (`\\.\C:`), control Windows Services, query full Storage SMART reliability counters, and remediate provisioned OEM packages. Every native call lives cleanly inside [`src-tauri/src/`](src-tauri/src/).

See [SECURITY.md](SECURITY.md) for the complete security audit guide and responsible disclosure policy.

---

## Install

Download the latest signed-free open-source Windows x64 installer directly from [GitHub Releases](https://github.com/arnabpluxury/kyrus-manager/releases/latest):

| Installer | Size | Best For |
| --- | --- | --- |
| **`Kyrus Manager_*_x64-setup.exe`** | ~3.7 MB | Fast NSIS wizard install for personal Windows 10/11 PCs |
| **`Kyrus Manager_*_x64_en-US.msi`** | ~5.2 MB | Standard Windows Installer package / enterprise deployment |

> **Note on Windows SmartScreen:** Because Kyrus Manager is an independent open-source project without a paid EV code-signing certificate yet, Windows SmartScreen may show *"Windows protected your PC"* on first launch. You can verify the SHA-256 hash on the Release page, inspect our [Windows CI build](https://github.com/arnabpluxury/kyrus-manager/actions/workflows/ci.yml), or compile directly from source in under 5 minutes below.

---

## Architecture &amp; Tech Stack

| Layer | Technology | Purpose |
| --- | --- | --- |
| **Desktop Core** | **Rust** + **Tauri v2** | Sub-millisecond native Win32 APIs, async `spawn_blocking` workers, zero Electron RAM bloat |
| **3D GPU Benchmark** | **`wgpu 25`** (DirectX 12 / Vulkan) + **`winit 0.30`** | Native unlocked-FPS 3D FurMark scenes &amp; GPU-rendered OSD |
| **Windows Native APIs** | `windows` 0.61 crate | Direct NTFS `$MFT`, Win32 SCM, `NtSuspendProcess`, Registry readers, `FindFirstFileExW`, WinHTTP |
| **Frontend UI** | **React 19** · **TypeScript** · **Vite 6** | Recessed borderless Obsidian &amp; Creamy Pearl-Stone console, Phosphor Duotone icons, 66 official brand SVGs |

---

## Build from Source

Requires **Windows 10/11 x64**, **Node.js 20+**, **Rust (stable MSVC toolchain)**, and **Visual Studio C++ Build Tools**.

```bash
git clone https://github.com/arnabpluxury/kyrus-manager.git
cd kyrus-manager
npm install

# Run in development mode
npm run tauri:dev

# Build fresh production MSI & NSIS installers
npm run tauri:build:fresh
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the full module map, architecture guidelines, and PR checklist.

---

## Project Pulse

<p align="center">
  <a href="https://star-history.com/#arnabpluxury/kyrus-manager&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=arnabpluxury/kyrus-manager&type=Date&theme=dark" />
      <img src="https://api.star-history.com/chart?repos=arnabpluxury/kyrus-manager&type=Date" alt="Kyrus Manager Star History" width="820" />
    </picture>
  </a>
</p>

---

## Support &amp; Community

If Kyrus Manager saves you from installing a dozen bloated PC utilities, **drop a star** ⭐ to help other Windows power users discover it — or support ongoing development on Ko-fi:

<p align="center">
  <a href="https://ko-fi.com/arnabimperiale"><img src="https://img.shields.io/badge/Buy%20me%20a%20coffee-Ko--fi-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white" alt="Support on Ko-fi" /></a>
</p>

Optional — Kyrus Manager remains free and open source under the **Kyrus Manager Source License (Open Contribution)**. Personal &amp; non-commercial use is free; distributed or commercial modifications must be shared as open source under the same license. See [LICENSE](LICENSE) and [TERMS.md](TERMS.md).

---

<p align="center">
  <a href="https://github.com/arnabpluxury/kyrus-manager/releases/latest">Releases</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="https://github.com/arnabpluxury/kyrus-manager/issues">Issues</a> ·
  <a href="TERMS.md">Terms</a>
</p>
