import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import { formatBytes } from "../lib/format";
import type { GpuInfo, HardwareSuite, NvidiaGpu, ViewId } from "../types";
import { BrandMark } from "../components/BrandMark";
import { Button } from "../components/Button";
import { Callout } from "../components/Callout";
import { Chip } from "../components/Chip";
import { HardwareBanner } from "../components/HardwareBanner";
import { Meter } from "../components/Meter";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void; onNavigate?: (v: ViewId) => void };

export default function GpuView({ notify, onNavigate }: Props) {
  const [gpus, setGpus] = useState<GpuInfo[]>(() => getCached("gpus") ?? []);
  const [nvidia, setNvidia] = useState<{ available: boolean; gpus: NvidiaGpu[] } | null>(
    () => getCached("nvidiaSnap") ?? null,
  );
  const [suite, setSuite] = useState<HardwareSuite | null>(() => getCached("hardware-suite") ?? null);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const load = useCallback(async () => {
    const t0 = performance.now();
    try {
      const [gRes, nRes, sRes] = await Promise.all([
        timedFetch("gpus", () => api.gpus()),
        timedFetch("nvidiaSnap", () => api.nvidia()),
        timedFetch("hardware-suite", () => api.hardwareSuite(false)).catch(() => null),
      ]);
      setGpus(gRes.data);
      setNvidia(nRes.data);
      if (sRes) setSuite(sRes.data);
      setLatencyMs(Math.max(0.1, performance.now() - t0));
    } catch (e) {
      notify(String(e));
    }
  }, [notify]);

  useEffect(() => {
    void load();
    const id = window.setInterval(() => {
      api.nvidia().then(setNvidia).catch(() => undefined);
    }, 1800);
    return () => window.clearInterval(id);
  }, [load]);

  const primaryGpu =
    gpus.find((g) => g.vendor === "NVIDIA" || g.vendor === "AMD") ?? gpus[0];
  const liveNv = nvidia?.gpus[0];
  const gpuz = suite?.gpuz;
  const hotTemp = liveNv?.temperature ? Number(liveNv.temperature) : null;

  return (
    <div className="view">
      <ViewHead
        title="GPU & Graphics"
        subtitle="GPU-Z-class adapter inspection with 64-bit VRAM detection, live clocks, power, fan duty, and temperatures."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Button onClick={load}>Refresh</Button>
        {onNavigate && (
          <Button onClick={() => onNavigate("dxdiag")}>DxDiag</Button>
        )}
        <Button
          variant="primary"
          onClick={() => api.runControl("nvidia-control").then(notify).catch((e) => notify(String(e)))}
        >
          NVIDIA Control Panel
        </Button>
      </ViewHead>

      {primaryGpu && (
        <HardwareBanner
          kind="gpu"
          brandHint={`${primaryGpu.vendor} ${primaryGpu.name}`}
          brandLabel={`${primaryGpu.vendor} Graphics · GPU-Z`}
          title={primaryGpu.name}
          subtitle={`Driver ${primaryGpu.driverVersion ?? "-"} · ${primaryGpu.driverDate ?? "Active"} · ${primaryGpu.videoProcessor ?? primaryGpu.vendor}`}
          metrics={[
            {
              label: "VRAM",
              value: primaryGpu.adapterRamBytes != null ? formatBytes(primaryGpu.adapterRamBytes) : "-",
            },
            { label: "Temp", value: liveNv?.temperature ? `${liveNv.temperature}°C` : "-" },
            { label: "Clock", value: liveNv?.clocksGraphics ? `${liveNv.clocksGraphics} MHz` : "-" },
            {
              label: "Power",
              value: liveNv?.powerDraw ? `${liveNv.powerDraw} / ${liveNv.powerLimit ?? "-"} W` : "-",
            },
          ]}
        />
      )}

      {hotTemp != null && hotTemp >= 82 && (
        <Callout tone="danger" title={`GPU temperature is elevated (${hotTemp.toFixed(0)}°C)`}>
          Check case airflow, fan curve, and active 3D workloads.
        </Callout>
      )}

      <div className="grid-cards cols-2">
        {gpus.map((g, idx) => (
          <StatCard
            key={`${g.name}-${idx}`}
            label={g.vendor}
            value={<span className="ca-wrap-title">{g.name}</span>}
            icon={<BrandMark hint={`${g.vendor} ${g.name}`} kind="gpu" size="sm" />}
            sub={
              <>
                Driver {g.driverVersion ?? "-"} · VRAM{" "}
                {g.adapterRamBytes != null ? formatBytes(g.adapterRamBytes) : "-"}
                <br />
                Status {g.status ?? "OK"}
                {g.driverDate ? ` · Date ${g.driverDate}` : ""}
              </>
            }
          />
        ))}
        {!gpus.length && <div className="empty">No GPUs reported.</div>}
      </div>

      {gpuz && (
        <div className="split">
          <Panel
            title="GPU-Z Silicon & Hardware Specifications"
            extra={<Chip tone="safe">{gpuz.gpuCode !== "-" ? `${gpuz.gpuCode} · ${gpuz.processNm}` : gpuz.vendor}</Chip>}
          >
            <div className="ca-spec-grid">
              <div className="ca-spec-cell">
                <span className="ca-spec-k">GPU Die / Process</span>
                <span className="ca-spec-v mono">{gpuz.gpuCode} · {gpuz.processNm}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Die Size / Transistors</span>
                <span className="ca-spec-v mono">{gpuz.dieSizeMm2} · {gpuz.transistors}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">VBIOS Version</span>
                <span className="ca-spec-v mono">{gpuz.biosVersion}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Release Date</span>
                <span className="ca-spec-v">{gpuz.releaseDate}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Device ID</span>
                <span className="ca-spec-v mono">{gpuz.deviceId}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Bus Interface</span>
                <span className="ca-spec-v mono">{gpuz.pcieInterface}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">ROPs / TMUs</span>
                <span className="ca-spec-v mono">{gpuz.ropsTmus}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Unified Shaders</span>
                <span className="ca-spec-v mono">{gpuz.shaders}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Pixel / Texture Fillrate</span>
                <span className="ca-spec-v mono">{gpuz.pixelFillrate} / {gpuz.textureFillrate}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Memory Type & Bus</span>
                <span className="ca-spec-v mono">{gpuz.memoryType} · {gpuz.busWidth}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Memory Bandwidth</span>
                <span className="ca-spec-v mono">{gpuz.bandwidthGbps}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">DirectX Support</span>
                <span className="ca-spec-v mono">{gpuz.directxSupport}</span>
              </div>
            </div>
          </Panel>

          <Panel
            title="Clocks, Power Limits & Capabilities"
            extra={<Chip>{gpuz.busLocation !== "-" ? gpuz.busLocation : gpuz.driverDate}</Chip>}
          >
            <div className="ca-spec-grid">
              <div className="ca-spec-cell">
                <span className="ca-spec-k">GPU / Boost Clock</span>
                <span className="ca-spec-v mono">
                  {gpuz.gpuClockMhz ? `${gpuz.gpuClockMhz} MHz` : "-"} / {gpuz.boostClockMhz ? `${gpuz.boostClockMhz} MHz` : "-"}
                </span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Memory Clock</span>
                <span className="ca-spec-v mono">{gpuz.memClockMhz ? `${gpuz.memClockMhz} MHz` : "-"}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Power Limit (Min / Default / Max)</span>
                <span className="ca-spec-v mono">
                  {gpuz.powerMinW != null ? `${gpuz.powerMinW.toFixed(0)}W` : "-"} /{" "}
                  {gpuz.powerLimitW != null ? `${gpuz.powerLimitW.toFixed(0)}W` : "-"} /{" "}
                  {gpuz.powerMaxW != null ? `${gpuz.powerMaxW.toFixed(0)}W` : "-"}
                </span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Temperature Target / ReBAR</span>
                <span className="ca-spec-v mono">
                  {gpuz.tempLimitC != null ? `${gpuz.tempLimitC}°C` : "-"} · {gpuz.resizableBar}
                </span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Mem Controller Load</span>
                <span className="ca-spec-v mono">{gpuz.memCtrlLoadPct != null ? `${gpuz.memCtrlLoadPct}%` : "-"}</span>
              </div>
              <div className="ca-spec-cell">
                <span className="ca-spec-k">Video Engine Load</span>
                <span className="ca-spec-v mono">{gpuz.videoEngineLoadPct != null ? `${gpuz.videoEngineLoadPct}%` : "-"}</span>
              </div>
            </div>

            <div style={{ marginTop: 14 }}>
              <div className="kicker" style={{ marginBottom: 8 }}>Computing & Graphics APIs</div>
              <div className="toolbar" style={{ gap: 6, flexWrap: "wrap" }}>
                {gpuz.capabilities.map((cap) => (
                  <Chip key={cap} tone="safe">{cap}</Chip>
                ))}
              </div>
            </div>

            <div style={{ marginTop: 12 }}>
              <div className="kicker" style={{ marginBottom: 8 }}>Upscaler, Ray Reconstruction & Frame Gen Check</div>
              <div className="toolbar" style={{ gap: 6, flexWrap: "wrap" }}>
                {gpuz.upscalerSupport.map((u) => (
                  <Chip key={u} tone={u.includes("Unsupported") ? "neutral" : "safe"}>{u}</Chip>
                ))}
              </div>
            </div>
          </Panel>
        </div>
      )}

      {nvidia?.available && (
        <Panel title="Live GPU sensors (NVML)">
          <div className="ca-hw-bars">
            {nvidia.gpus.map((g) => {
              const vramUsed = Number(g.memoryUsed) || 0;
              const vramTotal = Number(g.memoryTotal) || 1;
              const vramPct = Math.min(100, (vramUsed / vramTotal) * 100);
              const util = Number(g.utilizationGpu) || 0;
              return (
                <div key={g.index} className="ca-big-bar-card">
                  <div className="ca-big-bar-head">
                    <div style={{ display: "flex", alignItems: "center", gap: 12, minWidth: 0 }}>
                      <BrandMark hint={g.name} kind="gpu" size="md" />
                      <div style={{ minWidth: 0 }}>
                        <div className="ca-big-bar-title">
                          GPU {g.index} · {g.name}
                        </div>
                        <div className="sub mono" style={{ marginTop: 2 }}>
                          Core {g.clocksGraphics ?? "-"} MHz · Power {g.powerDraw ?? "-"} / {g.powerLimit ?? "-"} W · Fan {g.fanSpeed ?? "-"}%
                        </div>
                      </div>
                    </div>
                    <div className="toolbar" style={{ gap: 6 }}>
                      <Chip tone={Number(g.temperature) >= 82 ? "danger" : Number(g.temperature) >= 72 ? "warn" : "safe"}>
                        {g.temperature ?? "-"}°C
                      </Chip>
                      <Chip>{util}% Load</Chip>
                    </div>
                  </div>
                  <div className="grid-cards cols-2" style={{ marginBottom: 0, marginTop: 10 }}>
                    <div>
                      <div className="kicker">Core utilization · {util}%</div>
                      <Meter value={util} tone="cpu" compact />
                    </div>
                    <div>
                      <div className="kicker">
                        VRAM · {g.memoryUsed ?? "-"} / {g.memoryTotal ?? "-"} MiB ({vramPct.toFixed(0)}%)
                      </div>
                      <Meter value={vramPct} tone="memory" compact />
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </Panel>
      )}

      {nvidia && !nvidia.available && (
        <Callout tone="info" title="NVIDIA NVML telemetry unavailable">
          nvidia-smi is not present on this PC. Showing direct Windows Display Class registry adapters.
        </Callout>
      )}
    </div>
  );
}
