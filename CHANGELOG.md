# Changelog

All notable changes to **Kyrus Manager** are documented here. Release binaries (MSI & NSIS) are attached to every tag on [GitHub Releases](https://github.com/arnabpluxury/kyrus-manager/releases).

## [0.7.0] - 2026-12-31

### Added
- **6 Heavy Native 3D Scenes + GTA-6-Style Full Graphics Customization (`gpu_bench_native.rs`):**
  - Added 3 flagship next-gen scenes alongside `FurMark Donut`, `FurMark 2 Knot`, and `Geometry Storm`: **`Vice Neon Waterfront`** (coastal twilight skyline, skyscrapers, ocean waves, rain-wet reflections), **`Alpine Sunlit Valley`** (daylight canyon, Rayleigh sky, volumetric sun shafts, Fresnel lake), and **`RT Mirror Cathedral`** (multi-bounce real-time ray-traced chrome/gold/emerald gallery).
  - Full individual graphics controls wired directly to real DX12 / Vulkan WGSL uniforms and offscreen render targets: **Texture Quality**, **Mesh Quality**, **Real-Time Ray Tracing** (`Off` to `Path 3-Bounce`), **Ray Reconstruction** (9-tap edge-preserving bilateral denoiser), **Reflections Quality**, **Volumetrics & Shadows**, and **Upscaler Render Scale** (`Native 100%` down to `Ultra Perf 35%` + real GPU CAS sharpening) with zero fake/interpolated FPS counting.
  - Auto-detected hardware quality presets (`Auto`, `Low / Esports`, `Medium`, `High`, `Ultra`, `RT Overdrive`, `Custom`), real **3DMark Time Spy-style combined Graphics + CPU scoring**, and measured game-category readiness profiles.
- **Clivne-Grade Anti-Aliased TrueType 3D HUD (`gpu_bench_hud.rs`):** Replaced the blocky bitmap overlay with rounded SDF smoked-obsidian glass cards, anti-aliased Segoe UI Semibold TrueType typography (`ab_glyph`), pill badges, and a shaded dual-trace FPS/Temp area graph.
- **Opt-In Local LLM & AI Agent Benchmark (`llm_bench.rs`):** Zero bundled weights in the installer. Probes local **Ollama** (`127.0.0.1:11434`) & **LM Studio** (`127.0.0.1:1234`) for real live prompt + JSON agent tool-call inference, or offers an opt-in temporary Hugging Face GGUF weight download (`SmolLM2-135M` ~105 MB / `Qwen2.5-0.5B` ~491 MB) into `%TEMP%` with **auto-delete enabled by default**.
- **Complete CPU-Z & TechPowerUp GPU-Z Silicon Parity (`silicon_specs.rs`):** Executes real x86 CPUID leaves (`0x01`, `0x04`, `0x07`, `0x80000001`, `0x8000001D`) and Registry microcode reads for Codename, Process nm, Max TDP, Family/Model/Stepping/ExtModel, Microcode, Multiplier/Bus Speed, exact L1D/L1I/L2/L3 cache associativity, RAM Channel Mode & Serial Numbers, plus full GPU-Z Die Code, Die Size, Transistors, VBIOS Version, Device ID, PCIe Interface, ROPs/TMUs, Shaders, Pixel/Texture Fillrates, Bandwidth, Power/Temp Limits, Mem Ctrl & Video Engine load, and NVIDIA DLSS / Ray Reconstruction / AMD FSR 3 / Intel XeSS capability detection.
- **Real Extracted Windows `.exe` Icons Everywhere (`get_exe_icons` + `exeIcons.ts`):** Crisp Win32 `ExtractIconExW` transparent PNG icons across **Processes**, **Overview → Top Live Processes**, **Startup**, and **Services**.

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
