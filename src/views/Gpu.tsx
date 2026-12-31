import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import { formatBytes } from "../lib/format";
import type { GpuInfo, NvidiaGpu } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { Icon } from "../components/Icon";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function GpuView({ notify }: Props) {
  const [gpus, setGpus] = useState<GpuInfo[]>(() => getCached("gpus") ?? []);
  const [nvidia, setNvidia] = useState<{ available: boolean; gpus: NvidiaGpu[] } | null>(
    () => getCached("nvidiaSnap") ?? null,
  );
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const load = useCallback(async () => {
    const t0 = performance.now();
    try {
      const [gRes, nRes] = await Promise.all([
        timedFetch("gpus", () => api.gpus()),
        timedFetch("nvidiaSnap", () => api.nvidia()),
      ]);
      setGpus(gRes.data);
      setNvidia(nRes.data);
      setLatencyMs(Math.max(0.1, performance.now() - t0));
    } catch (e) {
      notify(String(e));
    }
  }, [notify]);

  useEffect(() => {
    void load();
    const id = window.setInterval(() => {
      api.nvidia().then(setNvidia).catch(() => undefined);
    }, 2000);
    return () => window.clearInterval(id);
  }, [load]);

  return (
    <div className="view">
      <ViewHead
        title="GPU"
        subtitle="Direct Display Class registry detection with 64-bit VRAM reporting and live NVIDIA telemetry."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Button onClick={load}>Refresh</Button>
        <Button
          variant="primary"
          onClick={() => api.runControl("nvidia-control").then(notify).catch((e) => notify(String(e)))}
        >
          NVIDIA Control Panel
        </Button>
        <Button onClick={() => api.runControl("dxdiag-gpu").then(notify).catch((e) => notify(String(e)))}>
          DXDiag
        </Button>
      </ViewHead>

      <div className="grid-cards cols-2">
        {gpus.map((g, idx) => (
          <StatCard
            key={`${g.name}-${idx}`}
            label={g.vendor}
            value={<span style={{ fontSize: 20, lineHeight: 1.25 }}>{g.name}</span>}
            icon={<Icon name="graphics" size={16} />}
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

      {nvidia?.available && (
        <Panel title="NVIDIA live telemetry">
          <div className="grid-cards cols-2" style={{ marginBottom: 0 }}>
            {nvidia.gpus.map((g) => (
              <StatCard
                key={g.index}
                plain
                label={`GPU ${g.index}`}
                value={<span style={{ fontSize: 20 }}>{g.name}</span>}
                meter={Number(g.utilizationGpu) || 0}
                meterTone="cpu"
                sub={
                  <span className="mono">
                    Util {g.utilizationGpu ?? "-"}% · Mem {g.utilizationMem ?? "-"}%
                    <br />
                    VRAM {g.memoryUsed ?? "-"} / {g.memoryTotal ?? "-"} MiB
                    <br />
                    Temp {g.temperature ?? "-"}°C · Power {g.powerDraw ?? "-"} / {g.powerLimit ?? "-"} W
                    <br />
                    Fan {g.fanSpeed ?? "-"}% · Clock {g.clocksGraphics ?? "-"} MHz
                  </span>
                }
              />
            ))}
          </div>
        </Panel>
      )}

      {nvidia && !nvidia.available && (
        <Panel>
          <div className="empty">nvidia-smi is not installed on this machine. Showing registry display adapters.</div>
        </Panel>
      )}
    </div>
  );
}
