import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import type { SensorReading, SensorSnapshot } from "../types";
import { Button } from "../components/Button";
import { Callout } from "../components/Callout";
import { Chip } from "../components/Chip";
import { Meter } from "../components/Meter";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

function sensorTone(r: SensorReading): "safe" | "warn" | "danger" | "neutral" {
  if (r.critAbove != null && r.current >= r.critAbove) return "danger";
  if (r.warnAbove != null && r.current >= r.warnAbove) return "warn";
  if (r.kind === "temp") return "safe";
  return "neutral";
}

function sensorBarPct(r: SensorReading): number {
  if (r.kind === "load" || r.kind === "fan") return Math.min(100, Math.max(0, r.current));
  if (r.kind === "temp") return Math.min(100, Math.max(0, (r.current / 100) * 100));
  if (r.critAbove && r.critAbove > 0) return Math.min(100, (r.current / r.critAbove) * 100);
  if (r.max > 0) return Math.min(100, (r.current / r.max) * 100);
  return 0;
}

export default function SensorsView({ notify }: Props) {
  const [snap, setSnap] = useState<SensorSnapshot | null>(() => getCached("sensors"));
  const [paused, setPaused] = useState(false);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const load = useCallback(async () => {
    try {
      const { data, elapsedMs } = await timedFetch("sensors", () => api.sensorsSnapshot());
      setSnap(data);
      setLatencyMs(elapsedMs);
    } catch (e) {
      notify(String(e));
    }
  }, [notify]);

  useEffect(() => {
    void load();
    if (paused) return;
    const id = window.setInterval(() => void load(), 2200);
    return () => window.clearInterval(id);
  }, [load, paused]);

  const groups = useMemo(() => {
    const map = new Map<string, SensorReading[]>();
    for (const r of snap?.readings ?? []) {
      const list = map.get(r.group) ?? [];
      list.push(r);
      map.set(r.group, list);
    }
    return [...map.entries()];
  }, [snap]);

  const hotSensors = (snap?.readings ?? []).filter(
    (r) => (r.critAbove != null && r.current >= r.critAbove) || (r.warnAbove != null && r.current >= r.warnAbove),
  );

  return (
    <div className="view">
      <ViewHead
        title="Sensors & Temps"
        subtitle="HWMonitor-class live temperatures, clocks, power draw, fan duty, and voltages with session Min / Max."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(0)} ms</Chip>}
        <Button onClick={() => setPaused((p) => !p)}>{paused ? "Resume polling" : "Pause"}</Button>
        <Button variant="primary" onClick={() => void load()}>
          Poll now
        </Button>
      </ViewHead>

      {hotSensors.length > 0 && (
        <Callout tone="danger" title={`Thermal or load threshold reached on ${hotSensors.length} sensor(s)`}>
          {hotSensors.map((s) => `${s.name}: ${s.current.toFixed(1)} ${s.unit}`).join(" · ")}
        </Callout>
      )}

      {snap && (
        <Callout tone="info" title={`Active telemetry sources: ${snap.sources.join(" · ")}`}>
          {snap.note}
        </Callout>
      )}

      {groups.map(([group, rows]) => (
        <Panel key={group} title={group} extra={<Chip>{rows.length} sensors</Chip>}>
          <div className="table-wrap">
            <table className="data">
              <thead>
                <tr>
                  <th>Sensor</th>
                  <th>Current</th>
                  <th>Min</th>
                  <th>Max</th>
                  <th>Level</th>
                  <th>State</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => {
                  const tone = sensorTone(r);
                  const fmt = (v: number) =>
                    r.unit === "°C" || r.unit === "W" || r.unit === "V"
                      ? `${v.toFixed(1)} ${r.unit}`
                      : `${v.toFixed(0)} ${r.unit}`;
                  return (
                    <tr key={r.id}>
                      <td style={{ fontWeight: 500 }}>{r.name}</td>
                      <td className="mono" style={{ fontWeight: 600 }}>
                        {fmt(r.current)}
                      </td>
                      <td className="mono" style={{ color: "var(--ca-ink-2)" }}>
                        {fmt(r.min)}
                      </td>
                      <td className="mono" style={{ color: "var(--ca-ink-2)" }}>
                        {fmt(r.max)}
                      </td>
                      <td style={{ minWidth: 140 }}>
                        <Meter
                          value={sensorBarPct(r)}
                          tone={tone === "danger" ? "disk" : tone === "warn" ? "disk" : "cpu"}
                          compact
                        />
                      </td>
                      <td>
                        <Chip tone={tone}>
                          {tone === "danger" ? "High" : tone === "warn" ? "Warm" : "Normal"}
                        </Chip>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </Panel>
      ))}

      {!groups.length && (
        <Panel>
          <div className="empty">Reading live system thermal and electrical sensors</div>
        </Panel>
      )}
    </div>
  );
}
