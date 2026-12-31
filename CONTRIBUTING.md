# Contributing to Kyrus Manager

Thank you for helping make Kyrus Manager the fastest, cleanest open-source Windows control center!

## Prerequisites

- **OS:** Windows 10 or Windows 11 (x64)
- **Node.js:** v20+ (`npm` included)
- **Rust:** Stable toolchain (`rustup` with `x86_64-pc-windows-msvc`)
- **C++ Build Tools:** Visual Studio 2022 Build Tools with *Desktop development with C++* (`link.exe` / Windows SDK)
- **WebView2:** Pre-installed on Windows 11 (or Evergreen Bootstrapper on Windows 10)

## Local Development

```bash
git clone https://github.com/arnabpluxury/kyrus-manager.git
cd kyrus-manager
npm install

# Start hot-reloading frontend + Rust backend
npm run tauri:dev
```

## Verification Before Opening a Pull Request

Run both frontend and backend checks cleanly before submitting:

```bash
# 1. TypeScript typecheck + Vite production bundle
npm run build

# 2. Rust backend compile check
cd src-tauri && cargo check && cd ..

# 3. Optional: Build fresh Windows MSI & NSIS installers
npm run tauri:build:fresh
```

## Repository Architecture

```text
kyrus-manager/
├── src/                          # React 19 + TypeScript frontend
│   ├── App.tsx                   # Shell, topbar Ctrl+K search, Activity Ring, nav rail
│   ├── App.css                   # Matte Obsidian Dark & Creamy Pearl-Stone Light design system
│   ├── assets/brands/            # 66 official hardware vendor & sub-product SVGs
│   ├── components/               # HardwareBanner, BrandMark, ActiveJobsRing, Callout, PixelLoader, Charts
│   ├── lib/                      # api.ts, brands.ts, jobs.tsx, telemetry.tsx, cache.ts, prefs.tsx
│   └── views/                    # Overview, Storage, Benchmarks, Hardware, Sensors, DxDiag, HardwareLab, etc.
└── src-tauri/src/                # Native Rust + Win32 backend
    ├── main.rs                   # Entrypoint (--gpu-bench intercept before Tauri init)
    ├── lib.rs                    # Async Tauri command registry
    ├── mft.rs & storage.rs       # Direct NTFS $MFT reader + parallel FindFirstFileExW scanner
    ├── gpu_bench_native.rs       # Unlocked-FPS wgpu 25 (DX12/Vulkan) FurMark 3D engine
    ├── gpu_bench_hud.rs          # GPU-drawn FurMark OSD overlay & live rolling trace graph
    ├── benchmarks.rs             # Native Rust CPU Per-Core, RAM GB/s & ns, Direct-I/O Disk benchmarks
    ├── hardware.rs               # CPU-Z, RAM SPD, CrystalDiskInfo SMART, HWMonitor sensors, DxDiag
    ├── jobs.rs                   # Global background job manager, O(1) undo staging, PID suspend/cancel
    ├── apps.rs                   # Registry inventory, transparent PNG icons, MSIX logos, tracked uninstallers
    ├── tools.rs                  # TCP/ICMP Ping, Listening Ports, Battery Health
    ├── updater.rs                # WinHTTP GitHub Releases auto-updater
    └── services.rs / process.rs / firewall.rs / network.rs / bloatware.rs / system_extra.rs
```

## Engineering Guidelines

1. **Prefer native Win32 & Rust APIs** over spawning PowerShell or CLI subprocesses wherever possible.
2. **Never block the UI thread:** Long-running commands must run inside `tauri::async_runtime::spawn_blocking` and report progress to `jobs::JobHandle`.
3. **Keep telemetry and benchmarks 100% real:** Never emit simulated, placeholder, or pre-written numbers.
4. **Preserve both themes:** Verify every UI addition in both **Matte Obsidian Dark** and **Creamy Pearl-Stone Light** modes with recessed borderless cards (zero card borders or drop shadows).
5. **Respect the Open Contribution License:** Any redistributed or commercial modification must be published as open source under the same license (see [LICENSE](LICENSE) and [TERMS.md](TERMS.md)).
