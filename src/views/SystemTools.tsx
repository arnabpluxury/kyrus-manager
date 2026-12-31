import { useCallback, useDeferredValue, useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import type { EnvVar, EventEntry, PowerPlan } from "../types";
import { BatteryCharging, Code, Lightning, SlidersHorizontal, WarningCircle } from "@phosphor-icons/react";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { Field } from "../components/Field";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function SystemToolsView({ notify }: Props) {
  const [env, setEnv] = useState<EnvVar[]>(() => getCached("env-vars") ?? []);
  const [plans, setPlans] = useState<PowerPlan[]>(() => getCached("power-plans") ?? []);
  const [events, setEvents] = useState<EventEntry[]>(() => getCached("recent-errors") ?? []);
  const [q, setQ] = useState("");
  const deferredQ = useDeferredValue(q);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const load = useCallback(async () => {
    const t0 = performance.now();
    try {
      const [eRes, pRes, evRes] = await Promise.all([
        timedFetch("env-vars", () => api.envVars()),
        timedFetch("power-plans", () => api.powerPlans()),
        timedFetch("recent-errors", () => api.recentErrors(100)),
      ]);
      setEnv(eRes.data);
      setPlans(pRes.data);
      setEvents(evRes.data);
      setLatencyMs(Math.max(0.1, performance.now() - t0));
    } catch (e) {
      notify(String(e));
    }
  }, [notify]);

  useEffect(() => {
    void load();
  }, [load]);

  const filtered = useMemo(() => {
    const needle = deferredQ.trim().toLowerCase();
    if (!needle) return env;
    return env.filter((e) => `${e.name} ${e.value}`.toLowerCase().includes(needle));
  }, [env, deferredQ]);

  return (
    <div className="view">
      <ViewHead
        title="System Tools"
        subtitle="Environment variables, registry power plans, and recent System event warnings."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Button onClick={load}>Refresh</Button>
        <Button onClick={() => api.runControl("event-viewer").then(notify).catch((e) => notify(String(e)))}>
          Event Viewer
        </Button>
        <Button onClick={() => api.runControl("powercfg").then(notify).catch((e) => notify(String(e)))}>
          Power Options
        </Button>
      </ViewHead>

      <div className="grid-cards">
        <StatCard
          label="Active Power Plan"
          value={<span className="ca-wrap-title">{plans.find((p) => p.active)?.name ?? "Balanced"}</span>}
          sub={`${plans.length} Windows schemes detected`}
          icon={<Lightning size={17} weight="duotone" />}
          well="cpu"
        />
        <StatCard
          label="System Warnings"
          value={events.length}
          sub="Recent System event log entries"
          icon={<WarningCircle size={17} weight="duotone" />}
        />
        <StatCard
          label="Environment Vars"
          value={env.length}
          sub="Active process & system variables"
          icon={<Code size={17} weight="duotone" />}
        />
        <StatCard
          label="Power Profiles"
          value={plans.length}
          sub="Instant registry GUID switching"
          icon={<SlidersHorizontal size={17} weight="duotone" />}
        />
      </div>

      <div className="split">
        <Panel title="Power plans">
          <div className="tile-grid" style={{ gridTemplateColumns: "1fr" }}>
            {plans.map((p) => {
              const isHigh = /high|ultimate|performance/i.test(p.name);
              const isSaver = /saver|eco/i.test(p.name);
              return (
                <div
                  key={p.guid}
                  className="stat-card raised"
                  style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12 }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 12, minWidth: 0 }}>
                    <span className={`icon-well${p.active ? " cpu" : ""}`}>
                      {isHigh ? (
                        <Lightning size={17} weight="duotone" />
                      ) : isSaver ? (
                        <BatteryCharging size={17} weight="duotone" />
                      ) : (
                        <SlidersHorizontal size={17} weight="duotone" />
                      )}
                    </span>
                    <div style={{ minWidth: 0 }}>
                      <div style={{ fontSize: 14.5, fontWeight: 600 }}>{p.name}</div>
                      <div className="sub mono" style={{ fontSize: 11.5 }}>
                        {p.guid}
                      </div>
                    </div>
                  </div>
                  {p.active ? (
                    <Chip tone="safe">Active</Chip>
                  ) : (
                    <Button
                      className="compact"
                      variant="primary"
                      onClick={() =>
                        api
                          .setPowerPlan(p.guid)
                          .then((m) => {
                            notify(m);
                            void load();
                          })
                          .catch((e) => notify(String(e)))
                      }
                    >
                      Activate
                    </Button>
                  )}
                </div>
              );
            })}
            {!plans.length && <div className="empty">No power plans returned.</div>}
          </div>
        </Panel>

        <Panel title="Recent System warnings" extra={<Chip tone="warn">{events.length}</Chip>}>
          <div className="table-wrap" style={{ maxHeight: 320 }}>
            <table className="data">
              <thead>
                <tr>
                  <th>Time</th>
                  <th>Level</th>
                  <th>Source</th>
                  <th>ID</th>
                  <th>Message</th>
                </tr>
              </thead>
              <tbody>
                {events.map((e, i) => (
                  <tr key={`${e.time}-${e.eventId}-${i}`}>
                    <td className="mono">{e.time}</td>
                    <td>
                      <Chip tone={/error|critical/i.test(e.level) ? "danger" : "warn"}>{e.level}</Chip>
                    </td>
                    <td>{e.source}</td>
                    <td className="mono">{e.eventId}</td>
                    <td className="path">{e.message}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {!events.length && <div className="empty">No recent errors or warnings found.</div>}
          </div>
        </Panel>
      </div>

      <Panel
        title="Environment variables"
        extra={
          <Field label="Search">
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="PATH, TEMP..." />
          </Field>
        }
      >
        <div className="table-wrap" style={{ maxHeight: 360 }}>
          <table className="data">
            <thead>
              <tr>
                <th>Name</th>
                <th>Value</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((e) => (
                <tr key={e.name}>
                  <td className="mono" style={{ fontWeight: 500 }}>
                    {e.name}
                  </td>
                  <td className="mono path">{e.value}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Panel>
    </div>
  );
}
