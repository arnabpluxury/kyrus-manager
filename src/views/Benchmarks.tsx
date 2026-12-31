import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  CornersOut,
  Cpu,
  Cube,
  Fire,
  Flame,
  Gauge,
  HardDrives,
  Lightning,
  Memory,
  Play,
  ShieldCheck,
  Sparkle,
  Spiral,
  Stop,
  Thermometer,
  Trophy,
} from "@phosphor-icons/react";
import { api } from "../lib/api";
import { getCached } from "../lib/cache";
import { useTelemetry } from "../lib/telemetry";
import type {
  CpuBenchResult,
  DiskBenchResult,
  DriveInfo,
  GpuInfo,
  NativeGpuBenchConfig,
  NativeGpuBenchTick,
  NvidiaGpu,
  RamBenchResult,
  StressStatus,
} from "../types";
import { BrandMark } from "../components/BrandMark";
import { Button } from "../components/Button";
import { Callout } from "../components/Callout";
import { Chip } from "../components/Chip";
import { HardwareBanner } from "../components/HardwareBanner";
import { Meter } from "../components/Meter";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };
type BenchTab = "gpu" | "cpu" | "ram" | "disk" | "stress";

type GpuSceneDef = {
  id: NativeGpuBenchConfig["scene"];
  title: string;
  tag: string;
  loadNote: string;
  desc: string;
};

const GPU_SCENES: GpuSceneDef[] = [
  {
    id: "furmark-donut",
    title: "FurMark Donut",
    tag: "Classic TDP Torture",
    loadNote: "40–64 Fur Shells · 655K–1.05M Tris",
    desc: "Iconic volumetric extruded furry torus over animated plasma vortex. Drives peak GPU power & thermals.",
  },
  {
    id: "furmark-knot",
    title: "FurMark 2 Knot",
    tag: "Extreme Overdraw",
    loadNote: "40–64 Fur Shells · 845K–1.35M Tris",
    desc: "High-poly (p=2,q=3) trefoil torus-knot wrapped in volumetric fur shells with heavy self-occlusion.",
  },
  {
    id: "raymarch-cathedral",
    title: "Fractal Raymarch",
    tag: "100% Shader ALU",
    loadNote: "88-Step 3D Mandelbulb · Full-Res",
    desc: "Pure FP32 signed-distance fractal raymarcher with PBR lighting. Saturates shader cores & register files.",
  },
  {
    id: "geometry-storm",
    title: "Geometry Storm",
    tag: "Raster & ROP Load",
    loadNote: "42,000 Instanced Crystals · 1.5M Verts",
    desc: "Swarm of 42,000 metallic PBR crystals orbiting dual lights. Stresses triangle setup, depth & ROPs.",
  },
];

const RES_PRESETS = [
  { id: "720p", label: "720p", width: 1280, height: 720 },
  { id: "1080p", label: "1080p FHD", width: 1920, height: 1080 },
  { id: "1440p", label: "1440p QHD", width: 2560, height: 1440 },
  { id: "uwqhd", label: "3440×1440 UW", width: 3440, height: 1440 },
  { id: "4k", label: "4K UHD", width: 3840, height: 2160 },
];

type SavedBenchHistory = {
  gpuRuns?: (NativeGpuBenchTick & { at: string })[];
  cpu?: CpuBenchResult & { at: string };
  ram?: RamBenchResult & { at: string };
  disk?: DiskBenchResult & { at: string };
};

const STORAGE_KEY = "kyrus.bench.history.v2";

function loadHistory(): SavedBenchHistory {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) || "{}") as SavedBenchHistory;
  } catch {
    return {};
  }
}

function saveHistory(next: SavedBenchHistory) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    /* ignore */
  }
}

function SceneIcon({ id }: { id: GpuSceneDef["id"] }) {
  switch (id) {
    case "furmark-donut":
      return <Flame size={17} weight="duotone" />;
    case "furmark-knot":
      return <Spiral size={17} weight="duotone" />;
    case "raymarch-cathedral":
      return <Sparkle size={17} weight="duotone" />;
    case "geometry-storm":
      return <Cube size={17} weight="duotone" />;
  }
}

export default function BenchmarksView({ notify }: Props) {
  const { perf } = useTelemetry();
  const [tab, setTab] = useState<BenchTab>("gpu");
  const [history, setHistory] = useState<SavedBenchHistory>(loadHistory);
  const [drives, setDrives] = useState<DriveInfo[]>(() => getCached("drives") ?? []);
  const [gpus, setGpus] = useState<GpuInfo[]>(() => getCached("gpus") ?? []);
  const [nvidia, setNvidia] = useState<NvidiaGpu | null>(null);

  // Native Unlocked-FPS FurMark (DX12 / Vulkan) settings
  const [scene, setScene] = useState<NativeGpuBenchConfig["scene"]>("furmark-donut");
  const [resId, setResId] = useState("1080p");
  const [gfxApi, setGfxApi] = useState<NativeGpuBenchConfig["api"]>("auto");
  const [fullscreen, setFullscreen] = useState(true);
  const [furShells, setFurShells] = useState(40);
  const [thermalCutoff, setThermalCutoff] = useState(86);
  const [gpuRunning, setGpuRunning] = useState(false);
  const [gpuTick, setGpuTick] = useState<NativeGpuBenchTick | null>(
    () => loadHistory().gpuRuns?.[0] ?? null,
  );
  const [thermalTripped, setThermalTripped] = useState(false);

  // CPU / RAM / Disk real native Rust benchmark state
  const [cpuRunning, setCpuRunning] = useState(false);
  const [cpuRes, setCpuRes] = useState<CpuBenchResult | null>(() => loadHistory().cpu ?? null);
  const [ramRunning, setRamRunning] = useState(false);
  const [ramRes, setRamRes] = useState<RamBenchResult | null>(() => loadHistory().ram ?? null);
  const [diskDrive, setDiskDrive] = useState("C:\\");
  const [diskRunning, setDiskRunning] = useState(false);
  const [diskRes, setDiskRes] = useState<DiskBenchResult | null>(() => loadHistory().disk ?? null);

  // Safe CPU stress test state
  const [stress, setStress] = useState<StressStatus | null>(null);
  const [stressThreads, setStressThreads] = useState<number>(4);

  useEffect(() => {
    api
      .drives()
      .then((d) => {
        setDrives(d);
        if (d[0]) setDiskDrive(d[0].mountPoint);
      })
      .catch(() => undefined);
    api.gpus().then(setGpus).catch(() => undefined);
    api.cpuStressStatus().then(setStress).catch(() => undefined);
  }, []);

  useEffect(() => {
    if (perf?.cpuCores) setStressThreads(perf.cpuCores);
  }, [perf?.cpuCores]);

  // Listen to live telemetry streamed from the native unlocked-FPS DX12/Vulkan FurMark process
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let alive = true;
    void listen<NativeGpuBenchTick>("gpu-bench-tick", (ev) => {
      if (!alive) return;
      setGpuTick(ev.payload);
      if (ev.payload.thermalCutoffTripped) {
        setThermalTripped(true);
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  // Poll NVML sensors when idle or running CPU stress
  useEffect(() => {
    const poll = () => {
      api
        .nvidia()
        .then((n) => {
          const g = n.gpus?.[0] ?? null;
          setNvidia(g);
          const temp = g?.temperature ? Number(g.temperature) : null;
          if (temp != null && temp >= thermalCutoff && stress?.active) {
            setThermalTripped(true);
            api.stopCpuStress().then(setStress).catch(() => undefined);
            notify(`Thermal safety cutoff triggered at ${temp}°C. Stress test stopped automatically.`);
          }
        })
        .catch(() => undefined);
      if (stress?.active) {
        api.cpuStressStatus().then(setStress).catch(() => undefined);
      }
    };
    poll();
    const id = window.setInterval(poll, 1400);
    return () => window.clearInterval(id);
  }, [stress?.active, thermalCutoff, notify]);

  useEffect(() => {
    return () => {
      api.stopCpuStress().catch(() => undefined);
    };
  }, []);

  const primaryGpu = gpus.find((g) => g.vendor === "NVIDIA" || g.vendor === "AMD") ?? gpus[0];
  const activeRes = RES_PRESETS.find((r) => r.id === resId) ?? RES_PRESETS[1];

  const launchNativeGpu = async (durationSec: number | null) => {
    if (gpuRunning) return;
    setGpuRunning(true);
    setThermalTripped(false);
    try {
      const finalRes = await api.runNativeGpuBenchmark({
        scene,
        width: activeRes.width,
        height: activeRes.height,
        fullscreen,
        durationSec,
        api: gfxApi,
        thermalCutoffC: thermalCutoff,
        furShells,
      });
      setGpuTick(finalRes);
      if (finalRes.thermalCutoffTripped) {
        setThermalTripped(true);
        notify(`Thermal cutoff stopped GPU test safely at ${finalRes.peakTempC ?? thermalCutoff}°C`);
      } else {
        const entry = { ...finalRes, at: new Date().toLocaleTimeString([], { hour12: false }) };
        const prevRuns = history.gpuRuns ?? [];
        const next: SavedBenchHistory = { ...history, gpuRuns: [entry, ...prevRuns].slice(0, 8) };
        setHistory(next);
        saveHistory(next);
        notify(
          `GPU Benchmark complete: ${finalRes.score.toLocaleString()} pts · Avg ${finalRes.avgFps} FPS (1% Low ${finalRes.onePercentLow})`,
        );
      }
    } catch (e) {
      notify(String(e));
    } finally {
      setGpuRunning(false);
    }
  };

  const runCpu = async () => {
    if (cpuRunning) return;
    setCpuRunning(true);
    try {
      const res = await api.runCpuBenchmark();
      setCpuRes(res);
      const next = { ...history, cpu: { ...res, at: new Date().toLocaleTimeString([], { hour12: false }) } };
      setHistory(next);
      saveHistory(next);
      notify(`CPU Benchmark complete: Single ${res.singleCoreScore} · Multi ${res.multiCoreScore}`);
    } catch (e) {
      notify(String(e));
    } finally {
      setCpuRunning(false);
    }
  };

  const runRam = async () => {
    if (ramRunning) return;
    setRamRunning(true);
    try {
      const res = await api.runRamBenchmark();
      setRamRes(res);
      const next = { ...history, ram: { ...res, at: new Date().toLocaleTimeString([], { hour12: false }) } };
      setHistory(next);
      saveHistory(next);
      notify(`RAM Benchmark complete: ${res.readGbps} GB/s Read · ${res.latencyNs} ns Latency`);
    } catch (e) {
      notify(String(e));
    } finally {
      setRamRunning(false);
    }
  };

  const runDisk = async () => {
    if (diskRunning) return;
    setDiskRunning(true);
    try {
      const res = await api.runDiskBenchmark(diskDrive);
      setDiskRes(res);
      const next = { ...history, disk: { ...res, at: new Date().toLocaleTimeString([], { hour12: false }) } };
      setHistory(next);
      saveHistory(next);
      notify(`Disk Benchmark (${res.drive}): ${res.seqReadMbps} MB/s Read · ${res.seqWriteMbps} MB/s Write`);
    } catch (e) {
      notify(String(e));
    } finally {
      setDiskRunning(false);
    }
  };

  const gpuCompare = useMemo(() => {
    const mine = gpuTick?.score ?? 0;
    const rows = [
      { label: `Your Measured GPU (${gpuTick?.adapterName ?? primaryGpu?.name ?? "GPU"})`, value: mine, mine: true },
      { label: "Reference Tier · Entry 1080p GPU", value: 3600, mine: false },
      { label: "Reference Tier · Midrange RTX / RX", value: 7500, mine: false },
      { label: "Reference Tier · Enthusiast 4K Class", value: 14500, mine: false },
    ].filter((r) => !r.mine || r.value > 0);
    const maxVal = Math.max(1, ...rows.map((r) => r.value));
    return rows.map((r) => ({ ...r, pct: Math.min(100, (r.value / maxVal) * 100) }));
  }, [gpuTick, primaryGpu?.name]);

  const cpuCompare = useMemo(() => {
    const mine = cpuRes?.multiCoreScore ?? 0;
    const rows = [
      { label: "Your Measured PC", value: mine, mine: true },
      { label: "Reference Tier · 4-Core Desktop", value: 1800, mine: false },
      { label: "Reference Tier · 8-Core Performance", value: 4200, mine: false },
      { label: "Reference Tier · 16-Core Workstation", value: 8800, mine: false },
    ].filter((r) => !r.mine || r.value > 0);
    const maxVal = Math.max(1, ...rows.map((r) => r.value));
    return rows.map((r) => ({ ...r, pct: Math.min(100, (r.value / maxVal) * 100) }));
  }, [cpuRes]);

  const diskCompare = useMemo(() => {
    const mine = diskRes?.seqReadMbps ?? 0;
    const rows = [
      { label: `Your Measured Drive (${diskRes?.drive ?? diskDrive})`, value: mine, mine: true },
      { label: "Reference Tier · SATA III SSD (550 MB/s)", value: 550, mine: false },
      { label: "Reference Tier · NVMe PCIe 3.0 (3,500 MB/s)", value: 3500, mine: false },
      { label: "Reference Tier · NVMe PCIe 4.0 (7,000 MB/s)", value: 7000, mine: false },
    ].filter((r) => !r.mine || r.value > 0);
    const maxVal = Math.max(1, ...rows.map((r) => r.value));
    return rows.map((r) => ({ ...r, pct: Math.min(100, (r.value / maxVal) * 100) }));
  }, [diskRes, diskDrive]);

  const maxCoreScore = useMemo(() => {
    if (!cpuRes?.perCore.length) return 1;
    return Math.max(1, ...cpuRes.perCore.map((c) => c.score));
  }, [cpuRes]);

  const latestGpuScore = gpuTick?.score ?? history.gpuRuns?.[0]?.score;

  return (
    <div className="view">
      <ViewHead
        title="Benchmarks & Stress"
        subtitle="Unlocked-FPS native DX12 / Vulkan FurMark 3D engine & native Rust CPU, RAM, and Direct-I/O SSD benchmarks."
      >
        {latestGpuScore ? <Chip tone="safe">GPU {latestGpuScore.toLocaleString()}</Chip> : null}
        {cpuRes && <Chip tone="safe">CPU {cpuRes.multiCoreScore.toLocaleString()}</Chip>}
        {ramRes && <Chip tone="safe">RAM {ramRes.readGbps} GB/s</Chip>}
        {diskRes && <Chip tone="safe">SSD {diskRes.seqReadMbps} MB/s</Chip>}
      </ViewHead>

      <div className="ca-subtabs" role="tablist" aria-label="Benchmark modules">
        {(
          [
            ["gpu", "GPU 3D · Native FurMark"],
            ["cpu", "CPU · Per-Core & Multi"],
            ["ram", "RAM · Bandwidth & ns"],
            ["disk", "Storage · CrystalDiskMark"],
            ["stress", "Safe Thermal Stress"],
          ] as [BenchTab, string][]
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className={`ca-subtab${tab === id ? " is-active" : ""}`}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>

      {thermalTripped && (
        <Callout
          tone="danger"
          title={`Thermal watchdog halted workload at ${thermalCutoff}°C`}
          action={
            <Button className="compact" onClick={() => setThermalTripped(false)}>
              Acknowledge
            </Button>
          }
        >
          Your GPU reached the configured safety limit. Allow temperatures to cool before restarting stress testing.
        </Callout>
      )}

      {tab === "gpu" && (
        <>
          <HardwareBanner
            kind="gpu"
            brandHint={`${primaryGpu?.vendor ?? ""} ${primaryGpu?.name ?? gpuTick?.adapterName ?? ""}`}
            brandLabel="Native DirectX 12 / Vulkan Engine · Unlocked VSync (PresentMode::Immediate)"
            title={gpuTick?.adapterName || primaryGpu?.name || "Discrete Graphics Processor"}
            subtitle="Launches a dedicated native 3D benchmark window with FurMark OSD overlay, live FPS/Temp trace graph, and F11 fullscreen without touching NVIDIA Control Panel settings."
            metrics={[
              { label: "VSync", value: "OFF (Swapchain Only)" },
              { label: "API", value: gfxApi === "auto" ? "DX12 / Vulkan" : gfxApi.toUpperCase() },
              { label: "Target", value: `${activeRes.width}×${activeRes.height}${fullscreen ? " FS" : ""}` },
              { label: "GPU Temp", value: (gpuTick?.gpuTempC ?? nvidia?.temperature) ? `${Math.round(Number(gpuTick?.gpuTempC ?? nvidia?.temperature))}°C` : "Live" },
            ]}
          />

          <Callout tone="info" title="Unlocked Framerate (No 60 FPS WebView Cap) · Driver Settings Untouched">
            This benchmark runs on a native Rust wgpu DirectX 12 / Vulkan swapchain with PresentMode::Immediate so FPS
            runs completely uncapped (100+ / 300+ FPS) strictly inside the benchmark window while keeping all your
            NVIDIA / AMD global settings intact. Inside the 3D window press F11 for Fullscreen, 1-4 to switch heavy
            scenes live, H to toggle the FurMark HUD, or Esc to stop.
          </Callout>

          <Panel
            title="1. Select Heavy 3D Benchmark Scene"
            extra={<Chip tone="safe">4 Native 3D Scenes</Chip>}
          >
            <div className="grid-cards" style={{ marginBottom: 0 }}>
              {GPU_SCENES.map((s) => {
                const active = scene === s.id;
                return (
                  <button
                    key={s.id}
                    type="button"
                    className={`stat-card ca-scene-card${active ? " is-selected" : ""}`}
                    onClick={() => setScene(s.id)}
                    disabled={gpuRunning}
                  >
                    <div className="stat-top">
                      <div className="label">{s.tag}</div>
                      <span className={`icon-well${active ? " cpu" : ""}`}>
                        <SceneIcon id={s.id} />
                      </span>
                    </div>
                    <div className="value" style={{ fontSize: 17, marginTop: 8 }}>
                      {s.title}
                    </div>
                    <div className="mono" style={{ fontSize: 11.5, color: "var(--ca-ok)", marginTop: 4 }}>
                      {s.loadNote}
                    </div>
                    <div className="sub" style={{ marginTop: 6 }}>
                      {s.desc}
                    </div>
                  </button>
                );
              })}
            </div>
          </Panel>

          <Panel
            title="2. Configure Resolution, API & FurMark Launch"
            extra={
              <Chip tone={gpuRunning ? "warn" : "neutral"}>
                {gpuRunning ? `Running · ${gpuTick?.fps ?? 0} FPS live` : "Ready to launch"}
              </Chip>
            }
          >
            <div className="ca-bench-controls">
              <div className="ca-bench-ctrl-row">
                <span className="ca-bench-ctrl-lbl">Resolution</span>
                <div className="toolbar" style={{ gap: 6 }}>
                  {RES_PRESETS.map((r) => (
                    <Button
                      key={r.id}
                      className="compact"
                      variant={resId === r.id ? "primary" : "default"}
                      disabled={gpuRunning}
                      onClick={() => setResId(r.id)}
                    >
                      {r.label}
                    </Button>
                  ))}
                </div>
              </div>

              <div className="ca-bench-ctrl-row">
                <span className="ca-bench-ctrl-lbl">Graphics API</span>
                <div className="toolbar" style={{ gap: 6 }}>
                  {(
                    [
                      ["auto", "Auto (Best)"],
                      ["dx12", "DirectX 12"],
                      ["vulkan", "Vulkan"],
                    ] as [NativeGpuBenchConfig["api"], string][]
                  ).map(([id, label]) => (
                    <Button
                      key={id}
                      className="compact"
                      variant={gfxApi === id ? "primary" : "default"}
                      disabled={gpuRunning}
                      onClick={() => setGfxApi(id)}
                    >
                      {label}
                    </Button>
                  ))}
                </div>
              </div>

              <div className="ca-bench-ctrl-row">
                <span className="ca-bench-ctrl-lbl">Window & Load</span>
                <div className="toolbar" style={{ gap: 6 }}>
                  <Button
                    className="compact"
                    variant={fullscreen ? "primary" : "default"}
                    disabled={gpuRunning}
                    onClick={() => setFullscreen(true)}
                  >
                    <CornersOut size={14} weight="bold" />
                    Fullscreen
                  </Button>
                  <Button
                    className="compact"
                    variant={!fullscreen ? "primary" : "default"}
                    disabled={gpuRunning}
                    onClick={() => setFullscreen(false)}
                  >
                    Windowed
                  </Button>
                  <Button
                    className="compact"
                    variant={furShells === 40 ? "primary" : "default"}
                    disabled={gpuRunning}
                    onClick={() => setFurShells(40)}
                  >
                    40 Shells (Standard)
                  </Button>
                  <Button
                    className="compact"
                    variant={furShells === 64 ? "primary" : "default"}
                    disabled={gpuRunning}
                    onClick={() => setFurShells(64)}
                  >
                    64 Shells (Extreme)
                  </Button>
                </div>
              </div>

              <div className="ca-bench-ctrl-row">
                <span className="ca-bench-ctrl-lbl">Thermal Cutoff</span>
                <div className="toolbar" style={{ gap: 6 }}>
                  {[82, 86, 90].map((c) => (
                    <Button
                      key={c}
                      className="compact"
                      variant={thermalCutoff === c ? "primary" : "default"}
                      disabled={gpuRunning}
                      onClick={() => setThermalCutoff(c)}
                    >
                      {c}°C Safety Stop
                    </Button>
                  ))}
                </div>
              </div>
            </div>

            <div className="toolbar" style={{ marginTop: 16, gap: 10 }}>
              <Button variant="primary" disabled={gpuRunning} onClick={() => void launchNativeGpu(60)}>
                <Play size={15} weight="fill" />
                {gpuRunning ? "Native 3D Window Running..." : "Run 60s FurMark Benchmark"}
              </Button>
              <Button disabled={gpuRunning} onClick={() => void launchNativeGpu(30)}>
                <Lightning size={15} weight="duotone" />
                Quick 30s Bench
              </Button>
              <Button variant="danger" disabled={gpuRunning} onClick={() => void launchNativeGpu(null)}>
                <Flame size={15} weight="duotone" />
                Continuous Burn-In Stress
              </Button>
            </div>
          </Panel>

          <div className="grid-cards">
            <StatCard
              label="GPU Score"
              value={gpuTick ? gpuTick.score.toLocaleString() : "-"}
              sub={gpuTick ? `${gpuTick.api} · ${gpuTick.width}×${gpuTick.height}` : "Run native 3D bench"}
              icon={<Trophy size={17} weight="duotone" />}
              well="cpu"
            />
            <StatCard
              label="Avg / Live FPS"
              value={gpuTick ? `${gpuTick.avgFps}` : "-"}
              sub={gpuTick ? `Live ${gpuTick.fps} · Min ${gpuTick.minFps} · Max ${gpuTick.maxFps}` : "Unlocked FPS"}
              icon={<Gauge size={17} weight="duotone" />}
            />
            <StatCard
              label="1% / 0.1% Lows"
              value={gpuTick ? `${gpuTick.onePercentLow} FPS` : "-"}
              sub={gpuTick ? `0.1% Low ${gpuTick.pointOnePercentLow} · ${gpuTick.frameTimeMs} ms` : "Frame pacing"}
              icon={<Fire size={17} weight="duotone" />}
            />
            <StatCard
              label="Peak Temp / Power"
              value={gpuTick?.peakTempC != null ? `${Math.round(gpuTick.peakTempC)}°C` : nvidia?.temperature ? `${nvidia.temperature}°C` : "-"}
              sub={
                gpuTick?.peakPowerW != null
                  ? `Peak ${gpuTick.peakPowerW.toFixed(1)} W · ${gpuTick.peakClockMhz ?? "-"} MHz`
                  : nvidia
                    ? `${nvidia.powerDraw ?? "-"} W · ${nvidia.clocksGraphics ?? "-"} MHz`
                    : "NVML live sensor"
              }
              icon={<Thermometer size={17} weight="duotone" />}
            />
          </div>

          <div className="split">
            <Panel title="GPU Score Reference Comparison">
              <div className="ca-hw-bars" style={{ marginBottom: 0 }}>
                {gpuCompare.map((r) => (
                  <div key={r.label} className="ca-compare-row">
                    <div className="ca-compare-head">
                      <span style={{ fontWeight: r.mine ? 600 : 400, color: r.mine ? "var(--ca-ink)" : "var(--ca-ink-2)" }}>
                        {r.label}
                      </span>
                      <span className="mono" style={{ fontWeight: 600 }}>
                        {r.value.toLocaleString()} pts
                      </span>
                    </div>
                    <Meter value={r.pct} tone={r.mine ? "cpu" : "memory"} compact />
                  </div>
                ))}
              </div>
            </Panel>

            <Panel title="Recent GPU Runs" extra={<Chip>{history.gpuRuns?.length ?? 0} saved</Chip>}>
              <div className="table-wrap" style={{ maxHeight: 240 }}>
                <table className="data">
                  <thead>
                    <tr>
                      <th>Scene</th>
                      <th>Res / API</th>
                      <th>Avg FPS</th>
                      <th>1% Low</th>
                      <th>Score</th>
                      <th>Peak °C</th>
                    </tr>
                  </thead>
                  <tbody>
                    {(history.gpuRuns ?? []).map((r, i) => (
                      <tr key={`${r.at}-${i}`}>
                        <td style={{ fontWeight: 500 }}>{r.scene}</td>
                        <td className="mono">
                          {r.width}×{r.height} · {r.api}
                        </td>
                        <td className="mono" style={{ fontWeight: 600 }}>
                          {r.avgFps}
                        </td>
                        <td className="mono">{r.onePercentLow}</td>
                        <td className="mono" style={{ color: "var(--ca-ok)", fontWeight: 600 }}>
                          {r.score.toLocaleString()}
                        </td>
                        <td className="mono">{r.peakTempC != null ? `${Math.round(r.peakTempC)}°C` : "-"}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {!(history.gpuRuns?.length) && (
                  <div className="empty">Completed native GPU runs appear here for before/after comparison.</div>
                )}
              </div>
            </Panel>
          </div>
        </>
      )}

      {tab === "cpu" && (
        <>
          <HardwareBanner
            kind="cpu"
            brandHint={perf?.cpuBrand ?? ""}
            brandLabel="Native Rust Compute Engine · Cinebench / Geekbench Class"
            title={perf?.cpuBrand || "Processor Benchmark"}
            subtitle="Pure compiled Rust integer crypto mixing + FP64 FMA kernels with Win32 SetThreadAffinityMask per-core testing."
            metrics={[
              { label: "Single-Core", value: cpuRes ? cpuRes.singleCoreScore.toLocaleString() : "-" },
              { label: "Multi-Core", value: cpuRes ? cpuRes.multiCoreScore.toLocaleString() : "-" },
              { label: "MP Scaling", value: cpuRes ? `${cpuRes.mpRatio}x` : "-" },
              { label: "Threads", value: String(perf?.cpuCores ?? cpuRes?.threadsUsed ?? "-") },
            ]}
            right={
              <Button variant="primary" disabled={cpuRunning} onClick={runCpu}>
                <Play size={15} weight="fill" />
                {cpuRunning ? "Benchmarking..." : "Run CPU Benchmark"}
              </Button>
            }
          />

          {cpuRes && (
            <>
              <div className="grid-cards">
                <StatCard
                  label="Single-Core Score"
                  value={cpuRes.singleCoreScore.toLocaleString()}
                  sub={`${cpuRes.singleGops} GOPS measured`}
                  icon={<Cpu size={17} weight="duotone" />}
                  well="cpu"
                />
                <StatCard
                  label="Multi-Core Score"
                  value={cpuRes.multiCoreScore.toLocaleString()}
                  sub={`${cpuRes.multiGops} GOPS across ${cpuRes.threadsUsed} threads`}
                  icon={<Trophy size={17} weight="duotone" />}
                />
                <StatCard
                  label="Multi-Core Ratio"
                  value={`${cpuRes.mpRatio}x`}
                  sub="Measured scaling over 1 thread"
                  icon={<Gauge size={17} weight="duotone" />}
                />
                <StatCard
                  label="Run Duration"
                  value={`${(cpuRes.elapsedMs / 1000).toFixed(1)} s`}
                  sub="Zero pre-written numbers"
                  icon={<ShieldCheck size={17} weight="duotone" />}
                />
              </div>

              <div className="split">
                <Panel title="Per-Core Affinity Scores" extra={<Chip>{cpuRes.perCore.length} logical cores</Chip>}>
                  <div className="ca-core-grid">
                    {cpuRes.perCore.map((c) => (
                      <div key={c.coreIndex} className="ca-core-bar-row">
                        <span className="mono" style={{ width: 64, fontSize: 12, color: "var(--ca-ink-2)" }}>
                          Core {c.coreIndex}
                        </span>
                        <div style={{ flex: 1 }}>
                          <Meter value={(c.score / maxCoreScore) * 100} tone="cpu" compact />
                        </div>
                        <span className="mono" style={{ width: 88, textAlign: "right", fontSize: 12.5, fontWeight: 600 }}>
                          {c.score} pts
                        </span>
                      </div>
                    ))}
                  </div>
                </Panel>

                <Panel title="Multi-Core Reference Tier Comparison">
                  <div className="ca-hw-bars" style={{ marginBottom: 0 }}>
                    {cpuCompare.map((r) => (
                      <div key={r.label} className="ca-compare-row">
                        <div className="ca-compare-head">
                          <span style={{ fontWeight: r.mine ? 600 : 400, color: r.mine ? "var(--ca-ink)" : "var(--ca-ink-2)" }}>
                            {r.label}
                          </span>
                          <span className="mono" style={{ fontWeight: 600 }}>
                            {r.value.toLocaleString()} pts
                          </span>
                        </div>
                        <Meter value={r.pct} tone={r.mine ? "cpu" : "memory"} compact />
                      </div>
                    ))}
                  </div>
                </Panel>
              </div>
            </>
          )}

          {!cpuRes && (
            <Panel>
              <div className="empty">
                Click Run CPU Benchmark to execute real single-core, per-core affinity, and all-thread compute kernels.
              </div>
            </Panel>
          )}
        </>
      )}

      {tab === "ram" && (
        <>
          <HardwareBanner
            kind="ram"
            brandHint="DDR Memory"
            brandLabel="AIDA64-Class Native Memory Engine"
            title="DRAM Bandwidth & Pointer-Chasing Latency"
            subtitle="256 MiB multi-threaded read/write/copy throughput + 32 MiB Sattolo random pointer-chase defeating CPU caches."
            metrics={[
              { label: "Read", value: ramRes ? `${ramRes.readGbps} GB/s` : "-" },
              { label: "Write", value: ramRes ? `${ramRes.writeGbps} GB/s` : "-" },
              { label: "Copy", value: ramRes ? `${ramRes.copyGbps} GB/s` : "-" },
              { label: "Latency", value: ramRes ? `${ramRes.latencyNs} ns` : "-" },
            ]}
            right={
              <Button variant="primary" disabled={ramRunning} onClick={runRam}>
                <Play size={15} weight="fill" />
                {ramRunning ? "Measuring DRAM..." : "Run RAM Benchmark"}
              </Button>
            }
          />

          {ramRes ? (
            <div className="grid-cards">
              <StatCard label="Sequential Read" value={`${ramRes.readGbps} GB/s`} sub="Multi-threaded DRAM read" icon={<Memory size={17} weight="duotone" />} well="cpu" />
              <StatCard label="Sequential Write" value={`${ramRes.writeGbps} GB/s`} sub="Multi-threaded DRAM store" icon={<Memory size={17} weight="duotone" />} />
              <StatCard label="Memory Copy" value={`${ramRes.copyGbps} GB/s`} sub="Read + Write combined" icon={<Gauge size={17} weight="duotone" />} />
              <StatCard label="Random Latency" value={`${ramRes.latencyNs} ns`} sub={`Score ${ramRes.score.toLocaleString()} · 32 MiB cycle`} icon={<Trophy size={17} weight="duotone" />} />
            </div>
          ) : (
            <Panel>
              <div className="empty">
                Click Run RAM Benchmark to measure real DRAM read/write/copy GB/s and random pointer-chasing latency.
              </div>
            </Panel>
          )}
        </>
      )}

      {tab === "disk" && (
        <>
          <HardwareBanner
            kind="ssd"
            brandHint={drives.find((d) => d.mountPoint === diskDrive)?.name ?? "NVMe SSD"}
            brandLabel="CrystalDiskMark-Class Direct I/O Engine"
            title={`Storage Speed Test · ${diskDrive}`}
            subtitle="Uses non-compressible random payloads with Windows FILE_FLAG_WRITE_THROUGH & FILE_FLAG_NO_BUFFERING to bypass RAM cache."
            metrics={[
              { label: "SEQ1M Read", value: diskRes ? `${diskRes.seqReadMbps} MB/s` : "-" },
              { label: "SEQ1M Write", value: diskRes ? `${diskRes.seqWriteMbps} MB/s` : "-" },
              { label: "RND4K Read", value: diskRes ? `${diskRes.rnd4kReadIops.toLocaleString()} IOPS` : "-" },
              { label: "RND4K Write", value: diskRes ? `${diskRes.rnd4kWriteIops.toLocaleString()} IOPS` : "-" },
            ]}
            right={
              <div className="toolbar" style={{ gap: 8 }}>
                <select
                  className="ca-inline-select"
                  value={diskDrive}
                  onChange={(e) => setDiskDrive(e.target.value)}
                  disabled={diskRunning}
                >
                  {drives.map((d) => (
                    <option key={d.mountPoint} value={d.mountPoint}>
                      {d.mountPoint} ({d.name || d.fileSystem})
                    </option>
                  ))}
                </select>
                <Button variant="primary" disabled={diskRunning} onClick={runDisk}>
                  <Play size={15} weight="fill" />
                  {diskRunning ? "Testing Drive..." : "Run Disk Test"}
                </Button>
              </div>
            }
          />

          {diskRes ? (
            <>
              <div className="grid-cards">
                <StatCard label="SEQ1M Read" value={`${diskRes.seqReadMbps} MB/s`} sub={diskRes.unbufferedRead ? "Direct unbuffered I/O" : "OS read"} icon={<HardDrives size={17} weight="duotone" />} well="cpu" />
                <StatCard label="SEQ1M Write" value={`${diskRes.seqWriteMbps} MB/s`} sub="Write-through flushed" icon={<HardDrives size={17} weight="duotone" />} />
                <StatCard label="RND4K Read" value={`${diskRes.rnd4kReadMbps} MB/s`} sub={`${diskRes.rnd4kReadIops.toLocaleString()} IOPS`} icon={<Gauge size={17} weight="duotone" />} />
                <StatCard label="RND4K Write" value={`${diskRes.rnd4kWriteMbps} MB/s`} sub={`${diskRes.rnd4kWriteIops.toLocaleString()} IOPS`} icon={<Trophy size={17} weight="duotone" />} />
              </div>

              <Panel title="Sequential Read Comparison (MB/s)">
                <div className="ca-hw-bars" style={{ marginBottom: 0 }}>
                  {diskCompare.map((r) => (
                    <div key={r.label} className="ca-compare-row">
                      <div className="ca-compare-head">
                        <span style={{ fontWeight: r.mine ? 600 : 400, color: r.mine ? "var(--ca-ink)" : "var(--ca-ink-2)" }}>
                          {r.label}
                        </span>
                        <span className="mono" style={{ fontWeight: 600 }}>
                          {r.value.toLocaleString()} MB/s
                        </span>
                      </div>
                      <Meter value={r.pct} tone={r.mine ? "cpu" : "disk"} compact />
                    </div>
                  ))}
                </div>
              </Panel>
            </>
          ) : (
            <Panel>
              <div className="empty">
                Select a drive and click Run Disk Test to write/read a temporary 256 MiB direct-I/O test file (auto-cleaned afterward).
              </div>
            </Panel>
          )}
        </>
      )}

      {tab === "stress" && (
        <>
          <Callout tone="warn" title="Thermal Stress Test Safety Notice">
            Sustained 100% CPU load increases heat and fan noise. Keep the thermal watchdog enabled ({thermalCutoff}°C cutoff) and click Stop anytime to immediately release all worker threads.
          </Callout>

          <Panel
            title="Multi-Thread CPU Stability Stress Test"
            extra={
              <div className="toolbar" style={{ gap: 8 }}>
                <BrandMark hint={perf?.cpuBrand ?? "CPU"} kind="cpu" size="sm" />
                <Chip tone={stress?.active ? "danger" : "neutral"}>
                  {stress?.active ? `Active · ${stress.elapsedSec}s` : "Idle"}
                </Chip>
              </div>
            }
          >
            <div className="grid-cards">
              <StatCard label="Live CPU Load" value={perf ? `${perf.cpuUsage.toFixed(0)}%` : "-"} sub={`${perf?.cpuCores ?? "-"} total logical threads`} icon={<Cpu size={17} weight="duotone" />} well="cpu" />
              <StatCard label="Stress Workers" value={stress?.active ? stress.threads : stressThreads} sub="Selected active threads" icon={<Flame size={17} weight="duotone" />} />
              <StatCard label="Work Executed" value={stress ? `${stress.totalGops.toFixed(0)} GOPS` : "0 GOPS"} sub="Real native compute ops" icon={<Gauge size={17} weight="duotone" />} />
              <StatCard label="GPU Temp Watch" value={nvidia?.temperature ? `${nvidia.temperature}°C` : "OK"} sub={`Cutoff at ${thermalCutoff}°C`} icon={<ShieldCheck size={17} weight="duotone" />} />
            </div>

            <div className="toolbar" style={{ justifyContent: "space-between" }}>
              <div className="toolbar" style={{ gap: 8 }}>
                <span className="sub" style={{ margin: 0 }}>
                  Worker threads:
                </span>
                {[2, 4, Math.max(4, Math.floor((perf?.cpuCores ?? 8) / 2)), perf?.cpuCores ?? 8]
                  .filter((v, idx, arr) => arr.indexOf(v) === idx)
                  .map((n) => (
                    <Button
                      key={n}
                      className="compact"
                      variant={stressThreads === n ? "primary" : "default"}
                      disabled={Boolean(stress?.active)}
                      onClick={() => setStressThreads(n)}
                    >
                      {n}T
                    </Button>
                  ))}
              </div>
              <div className="toolbar" style={{ gap: 8 }}>
                {!stress?.active ? (
                  <Button
                    variant="danger"
                    onClick={() =>
                      api
                        .startCpuStress(stressThreads)
                        .then((s) => {
                          setStress(s);
                          notify(`Started ${s.threads}-thread CPU stress test`);
                        })
                        .catch((e) => notify(String(e)))
                    }
                  >
                    <Flame size={15} weight="fill" />
                    Start CPU Stress
                  </Button>
                ) : (
                  <Button
                    variant="primary"
                    onClick={() =>
                      api
                        .stopCpuStress()
                        .then((s) => {
                          setStress(s);
                          notify("CPU stress test stopped cleanly");
                        })
                        .catch((e) => notify(String(e)))
                    }
                  >
                    <Stop size={15} weight="fill" />
                    Stop Stress Test
                  </Button>
                )}
              </div>
            </div>
          </Panel>
        </>
      )}
    </div>
  );
}
