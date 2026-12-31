import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import { useExeIcons } from "../lib/exeIcons";
import { formatBytes, formatPercent, formatRate, formatUptime } from "../lib/format";
import { useTelemetry, windowSamples } from "../lib/telemetry";
import type { DriveInfo, FirewallProfile, GpuInfo, NvidiaGpu, PowerPlan, ViewId } from "../types";
import { AreaChart } from "../components/AreaChart";
import { BrandMark } from "../components/BrandMark";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { Icon } from "../components/Icon";
import { Meter } from "../components/Meter";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = {
  onNavigate: (v: ViewId) => void;
  notify: (m: string) => void;
};

export default function OverviewView({ onNavigate, notify }: Props) {
  const { perf, topProcesses, history, paused } = useTelemetry();
  const [drives, setDrives] = useState<DriveInfo[]>(() => getCached("drives") ?? []);
  const [gpus, setGpus] = useState<GpuInfo[]>(() => getCached("gpus") ?? []);
  const [nvidia, setNvidia] = useState<NvidiaGpu[]>(() => getCached("nvidia") ?? []);
  const [firewall, setFirewall] = useState<FirewallProfile[]>(() => getCached("fw-profiles") ?? []);
  const [plans, setPlans] = useState<PowerPlan[]>(() => getCached("power-plans") ?? []);
  const [fetchMs, setFetchMs] = useState<number | null>(null);

  const loadExtras = useCallback(() => {
    const t0 = performance.now();
    Promise.all([
      timedFetch("drives", () => api.drives())
        .then((r) => setDrives(r.data))
        .catch((e) => notify(String(e))),
      timedFetch("gpus", () => api.gpus())
        .then((r) => setGpus(r.data))
        .catch(() => undefined),
      timedFetch("fw-profiles", () => api.firewallProfiles())
        .then((r) => setFirewall(r.data))
        .catch(() => undefined),
      timedFetch("power-plans", () => api.powerPlans())
        .then((r) => setPlans(r.data))
        .catch(() => undefined),
      api
        .nvidia()
        .then((n) => {
          const list = n.gpus ?? [];
          setNvidia(list);
        })
        .catch(() => undefined),
    ]).finally(() => {
      setFetchMs(Math.max(0.1, performance.now() - t0));
    });
  }, [notify]);

  useEffect(() => {
    loadExtras();
  }, [loadExtras]);

  const topSlice = useMemo(() => topProcesses.slice(0, 6), [topProcesses]);
  const procIcons = useExeIcons(useMemo(() => topSlice.map((p) => p.path), [topSlice]));

  const samples = windowSamples(history, 60, paused);
  const memPct = perf && perf.memoryTotal > 0 ? (perf.memoryUsed / perf.memoryTotal) * 100 : 0;
  const systemDrive = drives.find((d) => d.mountPoint.toUpperCase().startsWith("C")) ?? drives[0];
  const gpuName = nvidia[0]?.name || gpus[0]?.name || "No GPU reported";
  const gpuTemp = nvidia[0]?.temperature;
  const activePlan = plans.find((p) => p.active)?.name ?? "Balanced";
  const isOn = (state: string) => /on|true|1|enable/i.test(state);
  const fwOk = firewall.length > 0 && firewall.every((p) => isOn(p.state));
  const fwLabel =
    firewall.length === 0
      ? "Checking profiles"
      : fwOk
        ? "All 3 profiles active"
        : `${firewall.filter((p) => isOn(p.state)).length}/${firewall.length} profiles active`;

  const driveTone = (pct: number, index: number): "cpu" | "memory" | "disk" => {
    if (pct >= 85) return "disk";
    if (index === 0) return "cpu";
    if (index === 1) return "memory";
    return "disk";
  };

  return (
    <div className="view">
      <ViewHead
        title="Overview"
        subtitle={
          perf
            ? `${perf.hostname} · ${perf.osName} · ${perf.cpuBrand}`
            : "Connecting to native Windows telemetry"
        }
      >
        {fetchMs != null && <Chip>{fetchMs.toFixed(0)} ms sync</Chip>}
        <Button onClick={() => onNavigate("benchmarks")}>
          <Icon name="benchmarks" size={16} />
          Benchmarks
        </Button>
        <Button onClick={() => onNavigate("processes")}>
          <Icon name="processes" size={16} />
          Processes
        </Button>
        <Button variant="primary" onClick={() => onNavigate("storage")}>
          <Icon name="storage" size={16} />
          Analyze storage
        </Button>
      </ViewHead>

      <div className="grid-cards">
        <StatCard
          label="CPU"
          value={perf ? formatPercent(perf.cpuUsage) : "-"}
          sub={
            perf
              ? `${perf.cpuCores} threads${perf.frequencyMhz ? ` · ${(perf.frequencyMhz / 1000).toFixed(2)} GHz` : ""}`
              : "Sampling"
          }
          spark={samples.map((s) => s.cpu)}
          sparkColor="var(--color-cpu)"
          icon={<Icon name="cpu" size={16} />}
          well="cpu"
          onClick={() => onNavigate("performance")}
        />
        <StatCard
          label="Memory"
          value={perf ? formatPercent(memPct) : "-"}
          sub={perf ? `${formatBytes(perf.memoryUsed)} of ${formatBytes(perf.memoryTotal)}` : "Sampling"}
          spark={samples.map((s) => s.memory)}
          sparkColor="var(--color-memory)"
          icon={<Icon name="memory" size={16} />}
          onClick={() => onNavigate("performance")}
        />
        <StatCard
          label="Processes"
          value={perf?.processCount ?? "-"}
          sub={perf ? `Uptime ${formatUptime(perf.uptimeSeconds)}` : "Sampling"}
          spark={samples.map((s) => s.cpu)}
          sparkColor="var(--color-disk)"
          icon={<Icon name="processesMark" size={16} />}
          onClick={() => onNavigate("processes")}
        />
        <StatCard
          label="Network"
          value={perf ? formatRate(perf.networkRxBytesPerSec + perf.networkTxBytesPerSec) : "-"}
          sub={
            perf
              ? `Down ${formatRate(perf.networkRxBytesPerSec)} · Up ${formatRate(perf.networkTxBytesPerSec)}`
              : "Sampling"
          }
          spark={samples.map((s) => s.netRx)}
          sparkColor="var(--color-network)"
          icon={<Icon name="networkPulse" size={16} />}
          onClick={() => onNavigate("network")}
        />
      </div>

      <div className="ca-workbench">
        <div className="ca-workbench-main">
          <Panel
            title="CPU and memory load over the last 60 seconds"
            subtitle="Pushed in real time from the background Rust telemetry thread"
            extra={
              <div className="legend-chips">
                <Chip tone="safe">CPU {perf ? `${perf.cpuUsage.toFixed(0)}%` : "-"}</Chip>
                <Chip>RAM {perf ? `${memPct.toFixed(0)}%` : "-"}</Chip>
              </div>
            }
          >
            {samples.length ? (
              <AreaChart
                height={152}
                yMax={100}
                series={[
                  { label: "CPU", color: "var(--color-cpu)", values: samples.map((s) => s.cpu) },
                  { label: "Memory", color: "var(--color-memory)", values: samples.map((s) => s.memory) },
                ]}
                formatTick={(n) => `${n.toFixed(0)}%`}
              />
            ) : (
              <div className="empty">Collecting live telemetry samples</div>
            )}
          </Panel>

          <Panel
            title="Connected drives"
            subtitle="Volume capacity from GetDiskFreeSpaceExW · Click any drive to inspect"
            extra={
              <Button className="compact" onClick={loadExtras}>
                Refresh
              </Button>
            }
          >
            <div className="drive-row">
              {drives.map((d, i) => (
                <button
                  key={d.mountPoint}
                  type="button"
                  className="drive-card"
                  onClick={() => onNavigate("storage")}
                >
                  <div className="drive-title">
                    <Icon name="drive" size={16} />
                    <span>{d.name || d.mountPoint}</span>
                  </div>
                  <div className="sub" style={{ marginTop: 0 }}>
                    {d.driveType} · {d.fileSystem} · {d.usedPercent.toFixed(0)}% used
                  </div>
                  <Meter value={d.usedPercent} tone={driveTone(d.usedPercent, i)} />
                  <div className="mono" style={{ fontSize: 12, color: "var(--ca-ink-2)" }}>
                    {formatBytes(d.freeBytes)} free of {formatBytes(d.totalBytes)}
                  </div>
                </button>
              ))}
              {drives.length === 0 && <div className="empty">No drives detected</div>}
            </div>
          </Panel>
        </div>

        <aside className="ca-context-rail" aria-label="System summary">
          <section className="ca-rail-card">
            <div className="ca-rail-head">
              <span className="ca-rail-title">System status</span>
              <button type="button" className="ca-link" onClick={() => onNavigate("adminConsole")}>
                Admin console
              </button>
            </div>
            <div className="ca-rail-list">
              <button type="button" className="ca-rail-row" onClick={() => onNavigate("gpu")}>
                <div className="ca-rail-row-left">
                  <span className="icon-well">
                    <Icon name="gpu" size={16} />
                  </span>
                  <div style={{ minWidth: 0 }}>
                    <div className="ca-rail-row-title">Graphics</div>
                    <div className="ca-rail-row-sub">
                      {gpuName}
                      {gpuTemp != null ? ` · ${gpuTemp}°C` : ""}
                    </div>
                  </div>
                </div>
                <BrandMark hint={gpuName} kind="gpu" size="sm" />
              </button>

              <button type="button" className="ca-rail-row" onClick={() => onNavigate("firewall")}>
                <div className="ca-rail-row-left">
                  <span className="icon-well">
                    <Icon name="firewall" size={16} />
                  </span>
                  <div style={{ minWidth: 0 }}>
                    <div className="ca-rail-row-title">Firewall</div>
                    <div className="ca-rail-row-sub">{fwLabel}</div>
                  </div>
                </div>
                <Chip tone={fwOk ? "safe" : "warn"}>{fwOk ? "On" : "Check"}</Chip>
              </button>

              <button type="button" className="ca-rail-row" onClick={() => onNavigate("storage")}>
                <div className="ca-rail-row-left">
                  <span className="icon-well">
                    <Icon name="drive" size={16} />
                  </span>
                  <div style={{ minWidth: 0 }}>
                    <div className="ca-rail-row-title">Primary volume</div>
                    <div className="ca-rail-row-sub">
                      {systemDrive
                        ? `${formatBytes(systemDrive.freeBytes)} free on ${systemDrive.mountPoint.replace(/\\$/, "")}`
                        : "Checking drives"}
                    </div>
                  </div>
                </div>
              </button>

              <button type="button" className="ca-rail-row" onClick={() => onNavigate("systemTools")}>
                <div className="ca-rail-row-left">
                  <span className="icon-well">
                    <Icon name="control" size={16} />
                  </span>
                  <div style={{ minWidth: 0 }}>
                    <div className="ca-rail-row-title">Power plan</div>
                    <div className="ca-rail-row-sub">{activePlan}</div>
                  </div>
                </div>
              </button>
            </div>
          </section>

          <section className="ca-rail-card">
            <div className="ca-rail-head">
              <span className="ca-rail-title">Top live processes</span>
              <button type="button" className="ca-link" onClick={() => onNavigate("processes")}>
                View all
              </button>
            </div>
            <div className="ca-rail-list">
              {topSlice.map((p) => {
                const iconUrl = p.path ? procIcons[p.path] : undefined;
                return (
                <button
                  key={p.pid}
                  type="button"
                  className="ca-rail-row"
                  onClick={() => onNavigate("processes")}
                >
                  <div className="ca-rail-row-left">
                    {iconUrl ? (
                      <img className="ca-proc-icon" src={iconUrl} alt="" />
                    ) : (
                      <span className="ca-proc-icon fallback">{p.name.slice(0, 1).toUpperCase()}</span>
                    )}
                    <div style={{ minWidth: 0 }}>
                      <div className="ca-rail-row-title">{p.name}</div>
                      <div className="ca-rail-row-sub mono">
                        PID {p.pid} · {formatBytes(p.memoryBytes)}
                      </div>
                    </div>
                  </div>
                  <span className="mono" style={{ color: p.cpuUsage >= 20 ? "var(--ca-warn)" : "var(--ca-ok)" }}>
                    {p.cpuUsage.toFixed(1)}%
                  </span>
                </button>
                );
              })}
              {topProcesses.length === 0 && (
                <div className="empty" style={{ padding: "18px 8px" }}>
                  Waiting for process telemetry
                </div>
              )}
            </div>
          </section>
        </aside>
      </div>
    </div>
  );
}
