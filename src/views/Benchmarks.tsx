import { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Brain,
  Buildings,
  CornersOut,
  Cpu,
  Cube,
  DownloadSimple,
  Fire,
  Flame,
  Gauge,
  HardDrives,
  Lightning,
  Memory,
  Mountains,
  Play,
  ShieldCheck,
  SlidersHorizontal,
  Sparkle,
  Spiral,
  Stop,
  Thermometer,
  Trash,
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
  HardwareSuite,
  LlmBenchResult,
  LocalLlmEndpoint,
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
type BenchTab = "gpu" | "cpu" | "ram" | "disk" | "ai" | "stress";
type GfxPresetId = "auto" | "low" | "medium" | "high" | "ultra" | "rt-overdrive" | "custom";

type GpuSceneDef = {
  id: NativeGpuBenchConfig["scene"];
  title: string;
  tag: string;
  loadNote: string;
  desc: string;
};

const GPU_SCENES: GpuSceneDef[] = [
  {
    id: "vice-neon-city",
    title: "Vice Neon Waterfront",
    tag: "AAA Open-World City",
    loadNote: "Coastal Skyline · Wet Reflections · RT",
    desc: "GTA-inspired coastal twilight boulevard with illuminated skyscrapers, ocean swell, rain-wet reflections, and RT shadows.",
  },
  {
    id: "alpine-sunlit-valley",
    title: "Alpine Sunlit Valley",
    tag: "Daylight Open-World",
    loadNote: "Rayleigh Sky · Volumetric Sun · Lake",
    desc: "Open-world sunlit canyon with atmospheric scattering, volumetric crepuscular rays, and Fresnel lake reflections.",
  },
  {
    id: "rt-chrome-gallery",
    title: "RT Mirror Cathedral",
    tag: "Multi-Bounce Ray Tracing",
    loadNote: "1-3 RT Bounces · Bilateral Denoiser",
    desc: "Real-time multi-bounce ray-traced chrome, gold, and emerald gallery with soft area shadows and checkerboard marble.",
  },
  {
    id: "furmark-donut",
    title: "FurMark Donut",
    tag: "Classic TDP Torture",
    loadNote: "24-80 Fur Shells · Peak Wattage",
    desc: "Volumetric extruded furry torus over an animated plasma vortex engineered to hit peak sustained GPU board power.",
  },
  {
    id: "furmark-knot",
    title: "FurMark 2 Knot",
    tag: "Extreme Overdraw",
    loadNote: "24-80 Fur Shells · Trefoil Knot",
    desc: "High-poly (p=2, q=3) trefoil torus-knot wrapped in dense volumetric fur shells with intense self-occlusion.",
  },
  {
    id: "geometry-storm",
    title: "Geometry Storm",
    tag: "Raster & ROP Load",
    loadNote: "16K-72K Instanced PBR Crystals",
    desc: "Up to 72,000 instanced metallic PBR crystals orbiting dual lights, stressing triangle setup, depth, and ROP units.",
  },
];

const RES_PRESETS = [
  { id: "720p", label: "720p", width: 1280, height: 720 },
  { id: "1080p", label: "1080p FHD", width: 1920, height: 1080 },
  { id: "1440p", label: "1440p QHD", width: 2560, height: 1440 },
  { id: "uwqhd", label: "3440×1440 UW", width: 3440, height: 1440 },
  { id: "4k", label: "4K UHD", width: 3840, height: 2160 },
];

const QUALITY_4 = ["Low", "Medium", "High", "Ultra"] as const;
const RT_LEVELS = ["Off", "RT Reflections", "RT GI + Shadows", "Path 3-Bounce"] as const;
const REFL_LEVELS = ["SSR Fast", "Planar", "Full Ray-Traced"] as const;
const UPSCALER_MODES: { id: NonNullable<NativeGpuBenchConfig["upscalerPreset"]>; label: string }[] = [
  { id: "native", label: "Native 100%" },
  { id: "quality", label: "Quality 67%" },
  { id: "balanced", label: "Balanced 58%" },
  { id: "performance", label: "Perf 50%" },
  { id: "ultra-perf", label: "Ultra Perf 35%" },
];

type SavedBenchHistory = {
  gpuRuns?: (NativeGpuBenchTick & { at: string })[];
  cpu?: CpuBenchResult & { at: string };
  ram?: RamBenchResult & { at: string };
  disk?: DiskBenchResult & { at: string };
  llm?: LlmBenchResult & { at: string };
};

const STORAGE_KEY = "kyrus.bench.history.v3";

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
    case "vice-neon-city":
      return <Buildings size={17} weight="duotone" />;
    case "alpine-sunlit-valley":
      return <Mountains size={17} weight="duotone" />;
    case "rt-chrome-gallery":
      return <Sparkle size={17} weight="duotone" />;
    case "furmark-donut":
      return <Flame size={17} weight="duotone" />;
    case "furmark-knot":
      return <Spiral size={17} weight="duotone" />;
    case "geometry-storm":
      return <Cube size={17} weight="duotone" />;
  }
}

function recommendPresetForHardware(gpuName: string, vramBytes?: number | null): {
  preset: Exclude<GfxPresetId, "auto" | "custom">;
  reason: string;
} {
  const vramGb = (vramBytes ?? 0) / (1024 ** 3);
  const lo = gpuName.toLowerCase();
  const hasRt = lo.includes("rtx") || lo.includes("rx 7") || lo.includes("rx 6") || lo.includes("arc");
  if (vramGb >= 12 && hasRt) {
    return { preset: "rt-overdrive", reason: `${vramGb.toFixed(0)} GB VRAM + RT class GPU detected` };
  }
  if (vramGb >= 8 && hasRt) {
    return { preset: "ultra", reason: `${vramGb.toFixed(0)} GB VRAM + RT cores detected (${gpuName})` };
  }
  if (vramGb >= 6) {
    return { preset: "high", reason: `${vramGb.toFixed(0)} GB VRAM discrete GPU detected` };
  }
  if (vramGb >= 3.5) {
    return { preset: "medium", reason: `${vramGb.toFixed(0)} GB VRAM mainstream GPU detected` };
  }
  return { preset: "low", reason: "Integrated or entry GPU detected" };
}

export default function BenchmarksView({ notify }: Props) {
  const { perf } = useTelemetry();
  const [tab, setTab] = useState<BenchTab>("gpu");
  const [history, setHistory] = useState<SavedBenchHistory>(loadHistory);
  const [drives, setDrives] = useState<DriveInfo[]>(() => getCached("drives") ?? []);
  const [gpus, setGpus] = useState<GpuInfo[]>(() => getCached("gpus") ?? []);
  const [suite, setSuite] = useState<HardwareSuite | null>(() => getCached("hardware-suite") ?? null);
  const [nvidia, setNvidia] = useState<NvidiaGpu | null>(null);

  // Native Unlocked-FPS AAA & FurMark (DX12 / Vulkan) settings
  const [scene, setScene] = useState<NativeGpuBenchConfig["scene"]>("vice-neon-city");
  const [resId, setResId] = useState("1080p");
  const [gfxApi, setGfxApi] = useState<NativeGpuBenchConfig["api"]>("auto");
  const [fullscreen, setFullscreen] = useState(true);
  const [thermalCutoff, setThermalCutoff] = useState(86);

  // Individual GTA-6-style graphics controls (all wired to real WGSL uniforms & render targets)
  const [preset, setPreset] = useState<GfxPresetId>("auto");
  const [textureQuality, setTextureQuality] = useState(2);
  const [meshQuality, setMeshQuality] = useState(2);
  const [rayTracing, setRayTracing] = useState(2);
  const [rayReconstruction, setRayReconstruction] = useState(true);
  const [reflections, setReflections] = useState(2);
  const [volumetrics, setVolumetrics] = useState(2);
  const [upscalerPreset, setUpscalerPreset] = useState<NonNullable<NativeGpuBenchConfig["upscalerPreset"]>>("native");

  const [gpuRunning, setGpuRunning] = useState(false);
  const [gpuTick, setGpuTick] = useState<NativeGpuBenchTick | null>(
    () => loadHistory().gpuRuns?.[0] ?? null,
  );
  const [thermalTripped, setThermalTripped] = useState(false);

  // CPU / RAM / Disk native Rust benchmark state
  const [cpuRunning, setCpuRunning] = useState(false);
  const [cpuRes, setCpuRes] = useState<CpuBenchResult | null>(() => loadHistory().cpu ?? null);
  const [ramRunning, setRamRunning] = useState(false);
  const [ramRes, setRamRes] = useState<RamBenchResult | null>(() => loadHistory().ram ?? null);
  const [diskDrive, setDiskDrive] = useState("C:\\");
  const [diskRunning, setDiskRunning] = useState(false);
  const [diskRes, setDiskRes] = useState<DiskBenchResult | null>(() => loadHistory().disk ?? null);

  // AI / Local LLM & Agent benchmark state (100% opt-in)
  const [llmEndpoints, setLlmEndpoints] = useState<LocalLlmEndpoint[]>([]);
  const [llmProbing, setLlmProbing] = useState(false);
  const [selectedOllamaModel, setSelectedOllamaModel] = useState("");
  const [ggufTier, setGgufTier] = useState<"fast" | "standard">("fast");
  const [autoDeleteModel, setAutoDeleteModel] = useState(true);
  const [llmRunning, setLlmRunning] = useState(false);
  const [llmRes, setLlmRes] = useState<LlmBenchResult | null>(() => loadHistory().llm ?? null);

  // Safe CPU stress test state
  const [stress, setStress] = useState<StressStatus | null>(null);
  const [stressThreads, setStressThreads] = useState<number>(4);

  const primaryGpu = useMemo(
    () => gpus.find((g) => g.vendor === "NVIDIA" || g.vendor === "AMD") ?? gpus[0],
    [gpus],
  );

  const recommended = useMemo(
    () => recommendPresetForHardware(primaryGpu?.name ?? "", primaryGpu?.adapterRamBytes),
    [primaryGpu?.name, primaryGpu?.adapterRamBytes],
  );

  const applyGfxPreset = useCallback(
    (p: Exclude<GfxPresetId, "custom">) => {
      const target = p === "auto" ? recommended.preset : p;
      setPreset(p);
      if (target === "low") {
        setTextureQuality(0);
        setMeshQuality(0);
        setRayTracing(0);
        setRayReconstruction(false);
        setReflections(0);
        setVolumetrics(0);
        setUpscalerPreset("performance");
      } else if (target === "medium") {
        setTextureQuality(1);
        setMeshQuality(1);
        setRayTracing(1);
        setRayReconstruction(false);
        setReflections(1);
        setVolumetrics(1);
        setUpscalerPreset("quality");
      } else if (target === "high") {
        setTextureQuality(2);
        setMeshQuality(2);
        setRayTracing(1);
        setRayReconstruction(true);
        setReflections(1);
        setVolumetrics(2);
        setUpscalerPreset("native");
      } else if (target === "ultra") {
        setTextureQuality(3);
        setMeshQuality(3);
        setRayTracing(2);
        setRayReconstruction(true);
        setReflections(2);
        setVolumetrics(3);
        setUpscalerPreset("native");
      } else if (target === "rt-overdrive") {
        setTextureQuality(3);
        setMeshQuality(3);
        setRayTracing(3);
        setRayReconstruction(true);
        setReflections(2);
        setVolumetrics(3);
        setUpscalerPreset("quality");
      }
    },
    [recommended.preset],
  );

  useEffect(() => {
    api
      .drives()
      .then((d) => {
        setDrives(d);
        if (d[0]) setDiskDrive(d[0].mountPoint);
      })
      .catch(() => undefined);
    api.gpus().then(setGpus).catch(() => undefined);
    api.hardwareSuite(false).then(setSuite).catch(() => undefined);
    api.cpuStressStatus().then(setStress).catch(() => undefined);
  }, []);

  useEffect(() => {
    if (preset === "auto" && primaryGpu) {
      applyGfxPreset("auto");
    }
  }, [primaryGpu, preset, applyGfxPreset]);

  useEffect(() => {
    if (perf?.cpuCores) setStressThreads(perf.cpuCores);
  }, [perf?.cpuCores]);

  const probeLlmRuntimes = useCallback(async () => {
    setLlmProbing(true);
    try {
      const eps = await api.detectLocalLlmRuntimes();
      setLlmEndpoints(eps);
      const ollama = eps.find((e) => e.runtime === "Ollama");
      if (ollama && ollama.models[0] && !selectedOllamaModel) {
        setSelectedOllamaModel(ollama.models[0]);
      }
    } catch {
      /* ignore */
    } finally {
      setLlmProbing(false);
    }
  }, [selectedOllamaModel]);

  useEffect(() => {
    if (tab === "ai" && llmEndpoints.length === 0) {
      void probeLlmRuntimes();
    }
  }, [tab, llmEndpoints.length, probeLlmRuntimes]);

  // Listen to live telemetry streamed from the native unlocked-FPS DX12/Vulkan engine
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
        textureQuality,
        meshQuality,
        rayTracing,
        rayReconstruction,
        volumetrics,
        reflections,
        upscalerPreset,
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

  const runOllamaBench = async () => {
    if (llmRunning || !selectedOllamaModel) return;
    setLlmRunning(true);
    try {
      const res = await api.runOllamaBenchmark(selectedOllamaModel);
      setLlmRes(res);
      const next = { ...history, llm: { ...res, at: new Date().toLocaleTimeString([], { hour12: false }) } };
      setHistory(next);
      saveHistory(next);
      notify(`Ollama Benchmark (${res.modelName}): ${res.decodeTps} tok/s decode · Score ${res.score}`);
    } catch (e) {
      notify(String(e));
    } finally {
      setLlmRunning(false);
    }
  };

  const runGgufBench = async () => {
    if (llmRunning) return;
    setLlmRunning(true);
    try {
      const res = await api.runOptinGgufBenchmark(ggufTier, autoDeleteModel);
      setLlmRes(res);
      const next = { ...history, llm: { ...res, at: new Date().toLocaleTimeString([], { hour12: false }) } };
      setHistory(next);
      saveHistory(next);
      notify(
        `AI Weight Kernel (${res.modelName}): ${res.decodeTps} tok/s · ${res.autoDeleted ? "Temp model deleted" : "Cached in TEMP"}`,
      );
    } catch (e) {
      notify(String(e));
    } finally {
      setLlmRunning(false);
    }
  };

  // 3DMark Time Spy-style harmonic combined score (85% Graphics + 15% CPU) strictly from real measured runs
  const timeSpyCombined = useMemo(() => {
    const g = gpuTick?.score ?? 0;
    const c = cpuRes?.multiCoreScore ?? 0;
    if (g <= 0 || c <= 0) return null;
    return Math.round(1 / (0.85 / g + 0.15 / c));
  }, [gpuTick?.score, cpuRes?.multiCoreScore]);

  // Real measured game-category readiness strictly derived from measured GPU FPS, CPU multi-core, and VRAM
  const gameProfiles = useMemo(() => {
    const fps = gpuTick?.avgFps ?? 0;
    const cpuScore = cpuRes?.multiCoreScore ?? 0;
    const vramGb = (primaryGpu?.adapterRamBytes ?? 0) / (1024 ** 3);
    const hasGpu = fps > 0;
    const hasCpu = cpuScore > 0;
    return [
      {
        title: "Competitive Esports (1080p)",
        focus: "CPU + High-FPS Frame Pacing",
        status: !hasGpu || !hasCpu ? "Run GPU + CPU" : fps >= 140 && cpuScore >= 1600 ? "144+ Hz Ready" : fps >= 80 ? "High FPS Ready" : "Playable (60+ FPS)",
        pct: hasGpu && hasCpu ? Math.min(100, Math.round((Math.min(fps, 240) / 240) * 60 + (Math.min(cpuScore, 4000) / 4000) * 40)) : 0,
        detail: hasGpu && hasCpu ? `Measured ${fps} avg FPS · CPU ${cpuScore.toLocaleString()} pts` : "Requires completed GPU and CPU benchmarks",
      },
      {
        title: "AAA Open-World (GPU-Heavy)",
        focus: "Shaders, VRAM & Reflections",
        status: !hasGpu ? "Run GPU Bench" : fps >= 90 && vramGb >= 8 ? "High / Ultra 1440p" : fps >= 55 && vramGb >= 6 ? "High 1080p (60+ FPS)" : "Medium + Upscaler",
        pct: hasGpu ? Math.min(100, Math.round((Math.min(fps, 160) / 160) * 75 + Math.min(25, vramGb * 2.5))) : 0,
        detail: hasGpu ? `Measured ${fps} FPS at ${gpuTick?.width}×${gpuTick?.height} · ${vramGb > 0 ? `${vramGb.toFixed(0)} GB VRAM` : "VRAM probed"}` : "Run Vice Neon Waterfront or Alpine Valley",
      },
      {
        title: "Simulation & Strategy (CPU-Heavy)",
        focus: "Single-Thread & Multi-Core AI",
        status: !hasCpu ? "Run CPU Bench" : cpuScore >= 5500 ? "Enthusiast Sim Tier" : cpuScore >= 2400 ? "Smooth Large Maps" : "Standard Campaigns",
        pct: hasCpu ? Math.min(100, Math.round((Math.min(cpuScore, 7500) / 7500) * 100)) : 0,
        detail: hasCpu ? `Single ${cpuRes!.singleCoreScore.toLocaleString()} · Multi ${cpuScore.toLocaleString()} (${cpuRes!.mpRatio}x)` : "Run CPU benchmark to measure simulation throughput",
      },
      {
        title: "Real-Time Ray Tracing",
        focus: "Multi-Bounce RT & Denoising",
        status: !hasGpu ? "Run RT Scene" : rayTracing >= 2 && fps >= 60 ? "Smooth RT Native" : fps >= 35 ? "RT + Quality Upscale" : "Use SSR / Reflections",
        pct: hasGpu ? Math.min(100, Math.round((Math.min(fps, 120) / 120) * 100)) : 0,
        detail: hasGpu ? `1% Low ${gpuTick?.onePercentLow} FPS · Frame time ${gpuTick?.frameTimeMs} ms` : "Test RT Mirror Cathedral to measure ray-tracing pace",
      },
    ];
  }, [gpuTick, cpuRes, primaryGpu?.adapterRamBytes, rayTracing]);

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
  const ollamaEndpoint = llmEndpoints.find((e) => e.runtime === "Ollama");

  return (
    <div className="view">
      <ViewHead
        title="Benchmarks & Stress"
        subtitle="Unlocked-FPS native DX12 / Vulkan 3D scenes, full graphics customization, Time Spy combined scoring, and opt-in local LLM benchmarking."
      >
        {timeSpyCombined ? <Chip tone="safe">Combined {timeSpyCombined.toLocaleString()}</Chip> : null}
        {latestGpuScore ? <Chip tone="safe">GPU {latestGpuScore.toLocaleString()}</Chip> : null}
        {cpuRes && <Chip tone="safe">CPU {cpuRes.multiCoreScore.toLocaleString()}</Chip>}
        {llmRes && <Chip tone="safe">AI {llmRes.decodeTps} tok/s</Chip>}
      </ViewHead>

      <div className="ca-subtabs" role="tablist" aria-label="Benchmark modules">
        {(
          [
            ["gpu", "GPU 3D · AAA & FurMark"],
            ["cpu", "CPU · Per-Core & Multi"],
            ["ram", "RAM · Bandwidth & ns"],
            ["disk", "Storage · Direct I/O"],
            ["ai", "AI · Local LLM & Agent"],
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
            brandLabel="Native DirectX 12 / Vulkan Engine · Real GPU Fence FPS · Clivne HUD"
            title={gpuTick?.adapterName || primaryGpu?.name || "Discrete Graphics Processor"}
            subtitle="6 real-time 3D scenes with unlocked hardware-fence FPS, anti-aliased TrueType Clivne OSD overlay, and zero driver VSync modifications."
            metrics={[
              { label: "Recommended", value: recommended.preset.toUpperCase() },
              { label: "Target", value: `${activeRes.width}×${activeRes.height}${fullscreen ? " FS" : ""}` },
              { label: "Ray Tracing", value: RT_LEVELS[rayTracing] },
              {
                label: "GPU Temp",
                value: (gpuTick?.gpuTempC ?? nvidia?.temperature)
                  ? `${Math.round(Number(gpuTick?.gpuTempC ?? nvidia?.temperature))}°C`
                  : "Live",
              },
            ]}
          />

          <Callout tone="info" title="100% Real Hardware FPS · Keys 1-6 Switch Scenes Live · Driver Settings Untouched">
            FPS is measured strictly from real DX12 / Vulkan GPU fence completions (120 ms responsive window) with zero
            interpolated or guessed frames. Inside the 3D window press F11 for Fullscreen, 1-6 to switch all 6 scenes
            live, H to toggle the Clivne HUD, or Esc to finish.
          </Callout>

          <Panel
            title="1. Select Heavy 3D Benchmark Scene"
            extra={<Chip tone="safe">6 Native 3D Scenes</Chip>}
          >
            <div className="grid-cards cols-3" style={{ marginBottom: 0 }}>
              {GPU_SCENES.map((s, idx) => {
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
                      <div className="label">
                        [{idx + 1}] {s.tag}
                      </div>
                      <span className={`icon-well${active ? " cpu" : ""}`}>
                        <SceneIcon id={s.id} />
                      </span>
                    </div>
                    <div className="value" style={{ fontSize: 16, marginTop: 8 }}>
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
            title="2. Hardware Auto-Preset & Full Individual Graphics Settings"
            extra={
              <div className="toolbar" style={{ gap: 6 }}>
                <SlidersHorizontal size={15} />
                <Chip tone="safe">{recommended.reason}</Chip>
              </div>
            }
          >
            <div className="ca-bench-controls">
              <div className="ca-bench-ctrl-row">
                <span className="ca-bench-ctrl-lbl">Quality Preset</span>
                <div className="toolbar" style={{ gap: 6, flexWrap: "wrap" }}>
                  {(
                    [
                      ["auto", `Auto (${recommended.preset.toUpperCase()})`],
                      ["low", "Low / Esports"],
                      ["medium", "Medium"],
                      ["high", "High"],
                      ["ultra", "Ultra"],
                      ["rt-overdrive", "RT Overdrive"],
                    ] as [Exclude<GfxPresetId, "custom">, string][]
                  ).map(([id, label]) => (
                    <Button
                      key={id}
                      className="compact"
                      variant={preset === id ? "primary" : "default"}
                      disabled={gpuRunning}
                      onClick={() => applyGfxPreset(id)}
                    >
                      {label}
                    </Button>
                  ))}
                  {preset === "custom" && <Chip tone="warn">Custom</Chip>}
                </div>
              </div>

              <div className="ca-gfx-grid">
                <div className="ca-gfx-card">
                  <div className="ca-gfx-head">
                    <span className="ca-gfx-title">Texture Quality</span>
                    <span className="mono ca-gfx-val">{QUALITY_4[textureQuality]}</span>
                  </div>
                  <div className="toolbar" style={{ gap: 4 }}>
                    {QUALITY_4.map((lbl, idx) => (
                      <Button
                        key={lbl}
                        className="compact"
                        variant={textureQuality === idx ? "primary" : "default"}
                        disabled={gpuRunning}
                        onClick={() => {
                          setTextureQuality(idx);
                          setPreset("custom");
                        }}
                      >
                        {lbl}
                      </Button>
                    ))}
                  </div>
                </div>

                <div className="ca-gfx-card">
                  <div className="ca-gfx-head">
                    <span className="ca-gfx-title">Mesh & Geometry Quality</span>
                    <span className="mono ca-gfx-val">{QUALITY_4[meshQuality]}</span>
                  </div>
                  <div className="toolbar" style={{ gap: 4 }}>
                    {QUALITY_4.map((lbl, idx) => (
                      <Button
                        key={lbl}
                        className="compact"
                        variant={meshQuality === idx ? "primary" : "default"}
                        disabled={gpuRunning}
                        onClick={() => {
                          setMeshQuality(idx);
                          setPreset("custom");
                        }}
                      >
                        {lbl}
                      </Button>
                    ))}
                  </div>
                </div>

                <div className="ca-gfx-card">
                  <div className="ca-gfx-head">
                    <span className="ca-gfx-title">Real-Time Ray Tracing</span>
                    <span className="mono ca-gfx-val">{RT_LEVELS[rayTracing]}</span>
                  </div>
                  <div className="toolbar" style={{ gap: 4, flexWrap: "wrap" }}>
                    {RT_LEVELS.map((lbl, idx) => (
                      <Button
                        key={lbl}
                        className="compact"
                        variant={rayTracing === idx ? "primary" : "default"}
                        disabled={gpuRunning}
                        onClick={() => {
                          setRayTracing(idx);
                          setPreset("custom");
                        }}
                      >
                        {lbl}
                      </Button>
                    ))}
                  </div>
                </div>

                <div className="ca-gfx-card">
                  <div className="ca-gfx-head">
                    <span className="ca-gfx-title">Ray Reconstruction & Reflections</span>
                    <span className="mono ca-gfx-val">
                      {rayReconstruction ? "RR On" : "RR Off"} · {REFL_LEVELS[reflections]}
                    </span>
                  </div>
                  <div className="toolbar" style={{ gap: 4, flexWrap: "wrap" }}>
                    <Button
                      className="compact"
                      variant={rayReconstruction ? "primary" : "default"}
                      disabled={gpuRunning}
                      onClick={() => {
                        setRayReconstruction((v) => !v);
                        setPreset("custom");
                      }}
                    >
                      Ray Reconst: {rayReconstruction ? "ON" : "OFF"}
                    </Button>
                    {REFL_LEVELS.map((lbl, idx) => (
                      <Button
                        key={lbl}
                        className="compact"
                        variant={reflections === idx ? "primary" : "default"}
                        disabled={gpuRunning}
                        onClick={() => {
                          setReflections(idx);
                          setPreset("custom");
                        }}
                      >
                        {lbl}
                      </Button>
                    ))}
                  </div>
                </div>

                <div className="ca-gfx-card">
                  <div className="ca-gfx-head">
                    <span className="ca-gfx-title">Volumetrics & Shadows</span>
                    <span className="mono ca-gfx-val">{QUALITY_4[volumetrics]}</span>
                  </div>
                  <div className="toolbar" style={{ gap: 4 }}>
                    {QUALITY_4.map((lbl, idx) => (
                      <Button
                        key={lbl}
                        className="compact"
                        variant={volumetrics === idx ? "primary" : "default"}
                        disabled={gpuRunning}
                        onClick={() => {
                          setVolumetrics(idx);
                          setPreset("custom");
                        }}
                      >
                        {lbl}
                      </Button>
                    ))}
                  </div>
                </div>

                <div className="ca-gfx-card">
                  <div className="ca-gfx-head">
                    <span className="ca-gfx-title">Upscaler Render Scale (CAS Resolve)</span>
                    <span className="mono ca-gfx-val">
                      {UPSCALER_MODES.find((u) => u.id === upscalerPreset)?.label}
                    </span>
                  </div>
                  <div className="toolbar" style={{ gap: 4, flexWrap: "wrap" }}>
                    {UPSCALER_MODES.map((u) => (
                      <Button
                        key={u.id}
                        className="compact"
                        variant={upscalerPreset === u.id ? "primary" : "default"}
                        disabled={gpuRunning}
                        onClick={() => {
                          setUpscalerPreset(u.id);
                          setPreset("custom");
                        }}
                      >
                        {u.label}
                      </Button>
                    ))}
                  </div>
                </div>
              </div>

              {suite?.gpuz?.upscalerSupport?.length ? (
                <div className="ca-bench-ctrl-row" style={{ marginTop: 4 }}>
                  <span className="ca-bench-ctrl-lbl">GPU HW Support</span>
                  <div className="toolbar" style={{ gap: 6, flexWrap: "wrap" }}>
                    {suite.gpuz.upscalerSupport.map((tag) => (
                      <Chip key={tag} tone={tag.includes("Unsupported") ? "neutral" : "safe"}>
                        {tag}
                      </Chip>
                    ))}
                  </div>
                </div>
              ) : null}

              <div className="ca-bench-ctrl-row">
                <span className="ca-bench-ctrl-lbl">Display & API</span>
                <div className="toolbar" style={{ gap: 6, flexWrap: "wrap" }}>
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
                  {(
                    [
                      ["auto", "Auto API"],
                      ["dx12", "DX12"],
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
                  <Button
                    className="compact"
                    variant={fullscreen ? "primary" : "default"}
                    disabled={gpuRunning}
                    onClick={() => setFullscreen((f) => !f)}
                  >
                    <CornersOut size={14} weight="bold" />
                    {fullscreen ? "Fullscreen" : "Windowed"}
                  </Button>
                  {[82, 86, 90].map((c) => (
                    <Button
                      key={c}
                      className="compact"
                      variant={thermalCutoff === c ? "primary" : "default"}
                      disabled={gpuRunning}
                      onClick={() => setThermalCutoff(c)}
                    >
                      {c}°C Cutoff
                    </Button>
                  ))}
                </div>
              </div>
            </div>

            <div className="toolbar" style={{ marginTop: 16, gap: 10 }}>
              <Button variant="primary" disabled={gpuRunning} onClick={() => void launchNativeGpu(60)}>
                <Play size={15} weight="fill" />
                {gpuRunning ? "Native 3D Window Running..." : "Run 60s Benchmark"}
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
              label="Graphics / Time Spy Score"
              value={gpuTick ? gpuTick.score.toLocaleString() : "-"}
              sub={
                timeSpyCombined
                  ? `Combined ${timeSpyCombined.toLocaleString()} (85% GPU + 15% CPU)`
                  : gpuTick
                    ? `${gpuTick.api} · ${gpuTick.renderWidth ?? gpuTick.width}×${gpuTick.renderHeight ?? gpuTick.height}`
                    : "Run native 3D bench"
              }
              icon={<Trophy size={17} weight="duotone" />}
              well="cpu"
            />
            <StatCard
              label="Avg / Live FPS"
              value={gpuTick ? `${gpuTick.avgFps}` : "-"}
              sub={gpuTick ? `Live ${gpuTick.fps} · Min ${gpuTick.minFps} · Max ${gpuTick.maxFps}` : "Real GPU fence FPS"}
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
              value={
                gpuTick?.peakTempC != null
                  ? `${Math.round(gpuTick.peakTempC)}°C`
                  : nvidia?.temperature
                    ? `${nvidia.temperature}°C`
                    : "-"
              }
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

          <Panel
            title="Measured Gaming Profile (CPU-Heavy vs GPU-Heavy & Ray Tracing)"
            extra={
              <Chip tone={timeSpyCombined ? "safe" : "neutral"}>
                {timeSpyCombined ? `Combined ${timeSpyCombined.toLocaleString()} pts` : "Derived from real runs only"}
              </Chip>
            }
          >
            <div className="grid-cards cols-2" style={{ marginBottom: 0 }}>
              {gameProfiles.map((gp) => (
                <div key={gp.title} className="ca-big-bar-card">
                  <div className="ca-big-bar-head">
                    <div>
                      <div className="ca-big-bar-title">{gp.title}</div>
                      <div className="sub" style={{ marginTop: 2 }}>
                        {gp.focus} · {gp.detail}
                      </div>
                    </div>
                    <Chip tone={gp.pct >= 70 ? "safe" : gp.pct > 0 ? "warn" : "neutral"}>{gp.status}</Chip>
                  </div>
                  <Meter value={gp.pct} tone={gp.pct >= 70 ? "cpu" : "memory"} compact />
                </div>
              ))}
            </div>
          </Panel>

          <div className="split">
            <Panel title="GPU Score Reference Comparison">
              <div className="ca-hw-bars" style={{ marginBottom: 0 }}>
                {gpuCompare.map((r) => (
                  <div key={r.label} className="ca-compare-row">
                    <div className="ca-compare-head">
                      <span
                        style={{
                          fontWeight: r.mine ? 600 : 400,
                          color: r.mine ? "var(--ca-ink)" : "var(--ca-ink-2)",
                        }}
                      >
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

      {tab === "ai" && (
        <>
          <Callout tone="info" title="100% Opt-In AI Benchmark · Zero Weights Bundled in Installer">
            Kyrus Manager never ships hidden or bundled LLM weights. Benchmark either your existing local Ollama / LM
            Studio models, or explicitly opt in to download a small verified Hugging Face GGUF model into %TEMP% with
            automatic deletion immediately after the run finishes.
          </Callout>

          <div className="split">
            <Panel
              title="Option A · Local Ollama / LM Studio Live Inference"
              extra={
                <Button className="compact" disabled={llmProbing} onClick={() => void probeLlmRuntimes()}>
                  {llmProbing ? "Probing..." : "Detect Runtimes"}
                </Button>
              }
            >
              {ollamaEndpoint && ollamaEndpoint.models.length > 0 ? (
                <div className="ca-bench-controls">
                  <div className="ca-bench-ctrl-row">
                    <span className="ca-bench-ctrl-lbl">Ollama Model</span>
                    <select
                      className="ca-inline-select"
                      value={selectedOllamaModel}
                      onChange={(e) => setSelectedOllamaModel(e.target.value)}
                      disabled={llmRunning}
                    >
                      {ollamaEndpoint.models.map((m) => (
                        <option key={m} value={m}>
                          {m}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="sub" style={{ marginTop: 4 }}>
                    Runs a real prompt generation pass plus a structured JSON agent tool-call turn on your local model.
                  </div>
                  <div className="toolbar" style={{ marginTop: 10 }}>
                    <Button variant="primary" disabled={llmRunning || !selectedOllamaModel} onClick={() => void runOllamaBench()}>
                      <Brain size={15} weight="duotone" />
                      {llmRunning ? "Running Local LLM..." : "Run Live Ollama Agent Bench"}
                    </Button>
                  </div>
                </div>
              ) : (
                <div className="empty" style={{ padding: "22px 12px" }}>
                  No local Ollama (localhost:11434) or LM Studio (localhost:1234) models detected right now. Start
                  Ollama or use Option B on the right.
                </div>
              )}
            </Panel>

            <Panel
              title="Option B · Opt-In Temporary Hugging Face GGUF Weight Kernel"
              extra={<Chip tone={autoDeleteModel ? "safe" : "warn"}>{autoDeleteModel ? "Auto-Delete ON" : "Keep Cached"}</Chip>}
            >
              <div className="ca-bench-controls">
                <div className="ca-bench-ctrl-row">
                  <span className="ca-bench-ctrl-lbl">Verified GGUF</span>
                  <div className="toolbar" style={{ gap: 6 }}>
                    <Button
                      className="compact"
                      variant={ggufTier === "fast" ? "primary" : "default"}
                      disabled={llmRunning}
                      onClick={() => setGgufTier("fast")}
                    >
                      SmolLM2-135M (~105 MB)
                    </Button>
                    <Button
                      className="compact"
                      variant={ggufTier === "standard" ? "primary" : "default"}
                      disabled={llmRunning}
                      onClick={() => setGgufTier("standard")}
                    >
                      Qwen2.5-0.5B (~491 MB)
                    </Button>
                  </div>
                </div>
                <div className="sub mono" style={{ fontSize: 11.5, marginTop: 2 }}>
                  Source: huggingface.co/bartowski/{ggufTier === "fast" ? "SmolLM2-135M-Instruct-GGUF" : "Qwen2.5-0.5B-Instruct-GGUF"}
                </div>
                <label className="ca-checkbox-row">
                  <input
                    type="checkbox"
                    checked={autoDeleteModel}
                    onChange={(e) => setAutoDeleteModel(e.target.checked)}
                    disabled={llmRunning}
                  />
                  <span>Auto-delete temporary GGUF weights from %TEMP% immediately after benchmark completes</span>
                </label>
                <div className="toolbar" style={{ marginTop: 10, gap: 8 }}>
                  <Button variant="primary" disabled={llmRunning} onClick={() => void runGgufBench()}>
                    <DownloadSimple size={15} weight="bold" />
                    {llmRunning ? "Downloading & Measuring..." : "Download & Run AI Benchmark"}
                  </Button>
                  <Button
                    className="compact"
                    disabled={llmRunning}
                    onClick={() =>
                      api
                        .deleteCachedLlmModels()
                        .then(notify)
                        .catch((e) => notify(String(e)))
                    }
                  >
                    <Trash size={14} />
                    Clean Temp Weights
                  </Button>
                </div>
              </div>
            </Panel>
          </div>

          {llmRes ? (
            <div className="grid-cards">
              <StatCard
                label="AI Score"
                value={llmRes.score.toLocaleString()}
                sub={`${llmRes.mode} · ${llmRes.modelName}`}
                icon={<Trophy size={17} weight="duotone" />}
                well="cpu"
              />
              <StatCard
                label="Token Decode Speed"
                value={`${llmRes.decodeTps} tok/s`}
                sub={`Prompt Prefill ${llmRes.promptEvalTps} tok/s · ${llmRes.tokensGenerated} tokens`}
                icon={<Brain size={17} weight="duotone" />}
              />
              <StatCard
                label="TTFT / Agent Turn"
                value={`${llmRes.ttftMs} ms`}
                sub={`Tool-call Agent Turn ${llmRes.agentTurnMs} ms`}
                icon={<Lightning size={17} weight="duotone" />}
              />
              <StatCard
                label="Weight Bandwidth"
                value={`${llmRes.weightBandwidthGbps} GB/s`}
                sub={`${llmRes.modelSizeMb.toFixed(0)} MB · ${llmRes.autoDeleted ? "Temp file auto-deleted" : "Kept in TEMP"}`}
                icon={<Gauge size={17} weight="duotone" />}
              />
            </div>
          ) : (
            <Panel>
              <div className="empty">
                Run either your local Ollama runtime or an opt-in temporary GGUF kernel to measure real LLM token
                throughput and AI agent responsiveness.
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
