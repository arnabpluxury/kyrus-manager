import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Cpu,
  Fire,
  Flame,
  Gauge,
  HardDrives,
  Memory,
  Play,
  ShieldCheck,
  Stop,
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
  NvidiaGpu,
  RamBenchResult,
  StressStatus,
} from "../types";
import { BrandMark } from "../components/BrandMark";
import { Button } from "../components/Button";
import { Callout } from "../components/Callout";
import { Chip } from "../components/Chip";
import {
  GPU_PRESETS,
  GpuBenchCanvas,
  type GpuBenchStats,
  type GpuPreset,
} from "../components/GpuBenchCanvas";
import { HardwareBanner } from "../components/HardwareBanner";
import { Meter } from "../components/Meter";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };
type BenchTab = "gpu" | "cpu" | "ram" | "disk" | "stress";

type SavedBenchHistory = {
  gpu?: { score: number; avgFps: number; preset: string; at: string };
  cpu?: CpuBenchResult & { at: string };
  ram?: RamBenchResult & { at: string };
  disk?: DiskBenchResult & { at: string };
};

const STORAGE_KEY = "kyrus.bench.history.v1";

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

export default function BenchmarksView({ notify }: Props) {
  const { perf } = useTelemetry();
  const [tab, setTab] = useState<BenchTab>("gpu");
  const [history, setHistory] = useState<SavedBenchHistory>(loadHistory);
  const [drives, setDrives] = useState<DriveInfo[]>(() => getCached("drives") ?? []);
  const [gpus, setGpus] = useState<GpuInfo[]>(() => getCached("gpus") ?? []);
  const [nvidia, setNvidia] = useState<NvidiaGpu | null>(null);

  // GPU FurMark-class benchmark state
  const [gpuPreset, setGpuPreset] = useState<GpuPreset>(GPU_PRESETS[1]);
  const [gpuRunning, setGpuRunning] = useState(false);
  const [gpuDuration, setGpuDuration] = useState<number | null>(30);
  const [gpuStats, setGpuStats] = useState<GpuBenchStats | null>(null);
  const [thermalCutoff, setThermalCutoff] = useState(86);
  const [thermalTripped, setThermalTripped] = useState(false);

  // CPU / RAM / Disk real native Rust benchmark state
  const [cpuRunning, setCpuRunning] = useState(false);
  const [cpuRes, setCpuRes] = useState<CpuBenchResult | null>(() => loadHistory().cpu ?? null);
  const [ramRunning, setRamRunning] = useState(false);
  const [ramRes, setRamRes] = useState<RamBenchResult | null>(() => loadHistory().ram ?? null);
  const [diskDrive, setDiskDrive] = useState("C:\\");
  const [diskRunning, setDiskRunning] = useState(false);
  const [diskRes, setDiskRes] = useState<DiskBenchResult | null>(() => loadHistory().disk ?? null);

  // Safe CPU + GPU stress test state
  const [stress, setStress] = useState<StressStatus | null>(null);
  const [stressThreads, setStressThreads] = useState<number>(4);

  useEffect(() => {
    api.drives().then((d) => {
      setDrives(d);
      if (d[0]) setDiskDrive(d[0].mountPoint);
    }).catch(() => undefined);
    api.gpus().then(setGpus).catch(() => undefined);
    api.cpuStressStatus().then(setStress).catch(() => undefined);
  }, []);

  useEffect(() => {
    if (perf?.cpuCores) setStressThreads(perf.cpuCores);
  }, [perf?.cpuCores]);

  // Live NVML + Stress watchdog polling
  useEffect(() => {
    const poll = () => {
      api
        .nvidia()
        .then((n) => {
          const g = n.gpus?.[0] ?? null;
          setNvidia(g);
          const temp = g?.temperature ? Number(g.temperature) : null;
          if (temp != null && temp >= thermalCutoff && (gpuRunning || stress?.active)) {
            setGpuRunning(false);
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
    const id = window.setInterval(poll, 1200);
    return () => window.clearInterval(id);
  }, [gpuRunning, stress?.active, thermalCutoff, notify]);

  // Stop CPU stress safely if user leaves view
  useEffect(() => {
    return () => {
      api.stopCpuStress().catch(() => undefined);
    };
  }, []);

  const primaryGpu = gpus.find((g) => g.vendor === "NVIDIA" || g.vendor === "AMD") ?? gpus[0];

  const handleGpuComplete = useCallback(
    (finalStats: GpuBenchStats) => {
      setGpuRunning(false);
      const next: SavedBenchHistory = {
        ...history,
        gpu: {
          score: finalStats.score,
          avgFps: finalStats.avgFps,
          preset: gpuPreset.label,
          at: new Date().toLocaleTimeString([], { hour12: false }),
        },
      };
      setHistory(next);
      saveHistory(next);
      notify(`GPU Benchmark complete: ${finalStats.score.toLocaleString()} pts (${finalStats.avgFps} FPS avg)`);
    },
    [gpuPreset.label, history, notify],
  );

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

  // Industry reference tier comparison bars (explicitly labeled as Reference Tiers vs Your Measured Score)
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

  return (
    <div className="view">
      <ViewHead
        title="Benchmarks & Stress"
        subtitle="100% real-time native Rust & WebGL2 GPU benchmarks with live thermal safety guard and zero simulated scores."
      >
        {history.gpu && <Chip tone="safe">GPU {history.gpu.score.toLocaleString()}</Chip>}
        {cpuRes && <Chip tone="safe">CPU {cpuRes.multiCoreScore.toLocaleString()}</Chip>}
        {ramRes && <Chip tone="safe">RAM {ramRes.readGbps} GB/s</Chip>}
        {diskRes && <Chip tone="safe">SSD {diskRes.seqReadMbps} MB/s</Chip>}
      </ViewHead>

      <div className="ca-subtabs" role="tablist" aria-label="Benchmark modules">
        {(
          [
            ["gpu", "GPU 3D · FurMark"],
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
            brandHint={`${primaryGpu?.vendor ?? ""} ${primaryGpu?.name ?? gpuStats?.renderer ?? ""}`}
            brandLabel="Real-Time WebGL2 Raymarcher · FurMark Class"
            title={primaryGpu?.name ?? gpuStats?.renderer ?? "Graphics Processor"}
            subtitle="Volumetric 64-step furry torus shader with live FPS, 1% low frame pacing, and NVML thermal protection."
            metrics={[
              { label: "Preset", value: gpuPreset.label },
              { label: "GPU Temp", value: nvidia?.temperature ? `${nvidia.temperature}°C` : "Monitoring" },
              { label: "Power", value: nvidia?.powerDraw ? `${nvidia.powerDraw} W` : "-" },
              { label: "Safety Cutoff", value: `${thermalCutoff}°C` },
            ]}
          />

          <div className="split" style={{ gridTemplateColumns: "minmax(0, 1.35fr) minmax(300px, 0.9fr)" }}>
            <Panel
              title="Live 3D GPU Shader Viewport"
              extra={
                <div className="toolbar" style={{ gap: 6 }}>
                  {GPU_PRESETS.map((p) => (
                    <Button
                      key={p.id}
                      className="compact"
                      variant={gpuPreset.id === p.id ? "primary" : "default"}
                      disabled={gpuRunning}
                      onClick={() => setGpuPreset(p)}
                    >
                      {p.id.toUpperCase()}
                    </Button>
                  ))}
                </div>
              }
            >
              <GpuBenchCanvas
                running={gpuRunning}
                preset={gpuPreset}
                durationSec={gpuDuration}
                onStats={setGpuStats}
                onComplete={handleGpuComplete}
              />

              <div className="toolbar" style={{ marginTop: 14, justifyContent: "space-between" }}>
                <div className="toolbar" style={{ gap: 8 }}>
                  <Button
                    variant="primary"
                    disabled={gpuRunning}
                    onClick={() => {
                      setThermalTripped(false);
                      setGpuDuration(30);
                      setGpuRunning(true);
                    }}
                  >
                    <Play size={15} weight="fill" />
                    Run 30s Benchmark
                  </Button>
                  <Button
                    disabled={gpuRunning}
                    onClick={() => {
                      setThermalTripped(false);
                      setGpuDuration(null);
                      setGpuRunning(true);
                    }}
                  >
                    <Flame size={15} weight="duotone" />
                    Continuous Burn-In
                  </Button>
                  {gpuRunning && (
                    <Button variant="danger" onClick={() => setGpuRunning(false)}>
                      <Stop size={15} weight="fill" />
                      Stop
                    </Button>
                  )}
                </div>
                <Chip tone={gpuRunning ? "safe" : "neutral"}>
                  {gpuRunning
                    ? gpuDuration
                      ? `${gpuStats?.elapsedSec.toFixed(1) ?? "0.0"}s / ${gpuDuration}s`
                      : `Burn-in ${gpuStats?.elapsedSec.toFixed(0) ?? "0"}s`
                    : "Ready"}
                </Chip>
              </div>
            </Panel>

            <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
              <div className="grid-cards cols-2" style={{ marginBottom: 0 }}>
                <StatCard
                  label="GPU Score"
                  value={gpuStats ? gpuStats.score.toLocaleString() : history.gpu ? history.gpu.score.toLocaleString() : "-"}
                  sub={gpuStats ? `${gpuPreset.label} live` : history.gpu ? `Last: ${history.gpu.preset}` : "Run to measure"}
                  icon={<Trophy size={17} weight="duotone" />}
                />
                <StatCard
                  label="Live FPS"
                  value={gpuStats ? `${gpuStats.fps}` : "-"}
                  sub={gpuStats ? `Avg ${gpuStats.avgFps} · 1% Low ${gpuStats.onePercentLow}` : "Waiting for run"}
                  icon={<Gauge size={17} weight="duotone" />}
                  well="cpu"
                />
                <StatCard
                  label="Frame Time"
                  value={gpuStats ? `${gpuStats.frameTimeMs} ms` : "-"}
                  sub={gpuStats ? `${gpuStats.frames.toLocaleString()} frames · Min ${gpuStats.minFps} FPS` : "Real frametime"}
                  icon={<Fire size={17} weight="duotone" />}
                />
                <StatCard
                  label="GPU Temp / Clock"
                  value={nvidia?.temperature ? `${nvidia.temperature}°C` : "-"}
                  sub={nvidia ? `${nvidia.clocksGraphics ?? "-"} MHz · Fan ${nvidia.fanSpeed ?? "-"}%` : "NVML live sensor"}
                  icon={<ShieldCheck size={17} weight="duotone" />}
                />
              </div>

              <Panel title="Thermal Safety Watchdog">
                <div className="toolbar" style={{ justifyContent: "space-between" }}>
                  <span className="sub" style={{ margin: 0 }}>
                    Auto-stop GPU & CPU stress if temperature hits:
                  </span>
                  <div className="toolbar" style={{ gap: 6 }}>
                    {[82, 86, 90].map((c) => (
                      <Button
                        key={c}
                        className="compact"
                        variant={thermalCutoff === c ? "primary" : "default"}
                        onClick={() => setThermalCutoff(c)}
                      >
                        {c}°C
                      </Button>
                    ))}
                  </div>
                </div>
              </Panel>
            </div>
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
