# Changelog

All notable changes to **Kyrus Manager** are documented here. Release binaries (MSI & NSIS) are attached to every tag on [GitHub Releases](https://github.com/arnabpluxury/kyrus-manager/releases).

## [0.6.0] - 2026-12-31

### Added
- **Native Unlocked-FPS FurMark 3D GPU Engine (`wgpu 25` DX12 / Vulkan + `winit 0.30`):** Launches an isolated native 3D benchmark process via `kyrus-manager.exe --gpu-bench` with decoupled exact-resolution offscreen rendering and hardware GPU fence sync (`queue.on_submitted_work_done`), completely eliminating the 60 FPS WebView VSync cap without modifying any NVIDIA or AMD user driver settings.
- **4 Heavy Native 3D Benchmark Scenes:**
  - `FurMark Donut` (40–64 extruded volumetric fur shells over animated spiral plasma vortex)
  - `FurMark 2 Knot` (high-poly `(p=2, q=3)` trefoil torus-knot wrapped in 40–64 volumetric fur shells)
  - `Fractal Raymarch Extreme` (88-step 3D Mandelbulb signed-distance PBR raymarcher)
  - `Geometry Storm` (48,000 instanced metallic PBR crystals, 1.5M+ vertices/frame)
- **GPU-Rendered FurMark On-Screen Display (OSD):** Live big FPS, Avg/Min/Max/1% Low/0.1% Low, Frame Time (ms), Score, Benchmark Progress Bar, NVML GPU Temp/Power/Clock/Fan/VRAM, rolling **FPS + Temperature dual-trace graph**, and hotkeys (`F11` Fullscreen, `1–4` Switch Scene, `H`/`Space` Toggle HUD, `Esc` Stop).

## [0.5.0] - 2026-12-31

### Added
- **66 Official Hardware Brand & Sub-Product SVG Banners:** Dynamically resolves exact installed hardware vendor & sub-product tier (`GeForce RTX/GTX`, `AMD Radeon RX/Ryzen`, `Intel Core/Ultra/Arc/Xeon`, `ASUS ROG`, `MSI`, `Gigabyte/AORUS`, `ASRock`, `Samsung`, `WD_BLACK`, `Crucial`, `Corsair`, `Kingston`, `SK hynix`, `Realtek`, etc.) on dark/cream engineered stages with inline `<BrandMark>` badges across cards.
- **Real-Time Native Rust Benchmarks (`benchmarks.rs`):** CPU Single-Core, Win32 `SetThreadAffinityMask` Per-Core, and Multi-Core compute; 256 MiB DRAM Read/Write/Copy + 32 MiB Sattolo pointer-chasing latency (ns); CrystalDiskMark-class Direct-I/O (`FILE_FLAG_NO_BUFFERING` / `FILE_FLAG_WRITE_THROUGH`) SEQ1M & RND4K IOPS; safe Multi-Thread CPU Stress Test with thermal cutoff watchdog.
- **Hardware Lab (`tools.rs` + `HardwareTools.tsx`):** Live Monitor Refresh Rate (Hz) verifier, fullscreen Dead-Pixel cycler, UFO motion clarity strip, TCP/ICMP Ping & Jitter monitor, active Listening Ports inspector, and Battery wear/cycle health.
- **Full Icon Coverage:** Upgraded Control Center, System Tools, Admin Console, Disk Management, Network, DxDiag, and Overview cards with category-matched Phosphor Duotone icon wells and brand badges.

## [0.4.0] - 2026-12-31

### Added
- **All-in-One Hardware Diagnostics Suite (`hardware.rs`):** Built-in CPU-Z (native CPUID flags), RAM SPD big bars, CrystalDiskInfo SMART drive health & wear bars, Motherboard/BIOS, HWMonitor live Sensors & Temps (Min/Current/Max across NVML, SMART, ACPI, optional LibreHardwareMonitor WMI), and DxDiag.
- **Non-Blocking Background Jobs & Top-Bar Activity Ring (`jobs.rs` + `ActiveJobsRing.tsx`):** Circular SVG progress ring beside `Ctrl+K` search with Pause / Resume / Stop / Instant Undo (`Revert`) controls, O(1) same-volume atomic staging vault for reversible deletes, and PID-tracked uninstallers (`NtSuspendProcess` / `NtResumeProcess`).
- **Highlighted Tactile `<Callout>` Warnings** across Storage, Bloatware, Apps, Cleanup, Hardware, Sensors, GPU, and Performance.

## [0.3.0] - 2026-12-31

### Added
- **Direct NTFS `$MFT` Volume Scanner (`mft.rs`)** + parallel Win32 `FindFirstFileExW` fallback for near-instant drive sizing.
- **Native WinHTTP GitHub Releases Auto-Updater (`updater.rs`)** with live progress & one-click installer launch.
- **Windows Settings-Grade App Icons** (transparent PNG Win32 HICON extraction + MSIX AppxManifest logos).
- **Phosphor Duotone Bubbly Icons**, ClivneDesk v5 blurry edge-aurora HUD, and machined obsidian-titanium squircle Kyrus logo.

## [0.2.0] - 2026-12-30

### Added
- Millisecond Rust backend overhaul: async `spawn_blocking` commands, real-time telemetry push thread, startup pre-warm cache, native Win32 SCM & Registry readers.
- Recessed borderless **Matte Obsidian Dark** and **Creamy Pearl-Stone Light** console UI with 268px collapsible rail and `Ctrl+K` global command palette.

## [0.1.0] - 2026-12-29

### Added
- Initial Tauri v2 + React + Rust Windows system control center with Storage, Processes, Services, Disk Management, Device Manager, Bloatware Free, and Control Center.
