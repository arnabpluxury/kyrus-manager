import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import { formatBytes } from "../lib/format";
import type { EventLogEntry, PowerPlan, SystemAbout, ViewId } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { Field } from "../components/Field";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void; onNavigate: (v: ViewId) => void };

const WINX = [
  { id: "winx-power", title: "Power Options", desc: "Plans, sleep, lid and display", view: null as ViewId | null, jump: "power" as const },
  { id: "winx-events", title: "Event Viewer", desc: "System, Application, Security logs", view: null, jump: "events" as const },
  { id: "winx-system", title: "System", desc: "Hardware, OS build, and BIOS identity", view: null, jump: "system" as const },
  { id: "winx-devices", title: "Device Manager", desc: "PnP enable and disable in-app", view: "devices" as ViewId, jump: null },
  { id: "winx-ncpa", title: "Network Connections", desc: "Adapters, counters, and toggles", view: "network" as ViewId, jump: null },
  { id: "winx-disk", title: "Disk Management", desc: "Physical disks, partitions, volumes", view: "diskManager" as ViewId, jump: null },
  { id: "winx-compmgmt", title: "Computer Management", desc: "Services, tasks, disks, devices", view: null, jump: "hub" as const },
];

export default function AdminConsoleView({ notify, onNavigate }: Props) {
  const [about, setAbout] = useState<SystemAbout | null>(() => getCached("system-about"));
  const [plans, setPlans] = useState<PowerPlan[]>(() => getCached("power-plans") ?? []);
  const [events, setEvents] = useState<EventLogEntry[]>(() => getCached("events:System:Warning") ?? []);
  const [log, setLog] = useState("System");
  const [level, setLevel] = useState("Warning");
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const load = useCallback(async () => {
    const t0 = performance.now();
    try {
      const [aRes, pRes, eRes] = await Promise.all([
        timedFetch("system-about", () => api.systemAbout()),
        timedFetch("power-plans", () => api.powerPlans()),
        timedFetch(`events:${log}:${level}`, () => api.eventLog(log, 80, level)),
      ]);
      setAbout(aRes.data);
      setPlans(pRes.data);
      setEvents(eRes.data);
      setLatencyMs(Math.max(0.1, performance.now() - t0));
    } catch (e) {
      notify(String(e));
    }
  }, [log, level, notify]);

  useEffect(() => {
    void load();
  }, [load]);

  return (
    <div className="view">
      <ViewHead
        title="Admin Console"
        subtitle="Win+X administrative hub with direct registry system specs, power plans, and live Event Viewer."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Button onClick={load}>Refresh</Button>
        <Button variant="primary" onClick={() => onNavigate("bloatware")}>
          Bloatware Free
        </Button>
      </ViewHead>

      <div className="tile-grid" style={{ marginBottom: 18 }}>
        {WINX.map((item) => (
          <button
            key={item.id}
            type="button"
            className="stat-card"
            onClick={() => {
              if (item.view) onNavigate(item.view);
              else if (item.jump === "hub") {
                onNavigate("services");
                notify("Opened Services hub. Use the rail for Scheduler, Disk Management, Devices, and Users.");
              } else {
                document.getElementById(`winx-${item.jump}`)?.scrollIntoView({ behavior: "smooth" });
              }
            }}
          >
            <div className="label">Win+X</div>
            <div className="value" style={{ fontSize: 16.5, marginTop: 6 }}>
              {item.title}
            </div>
            <div className="sub tile-desc">{item.desc}</div>
          </button>
        ))}
      </div>

      <div id="winx-system" className="split">
        <Panel title="System identity" extra={about ? <Chip tone="safe">Build {about.osBuild}</Chip> : null}>
          {about ? (
            <div className="grid-cards cols-2" style={{ marginBottom: 0 }}>
              <StatCard plain label="PC name" value={<span style={{ fontSize: 16 }}>{about.computerName}</span>} />
              <StatCard plain label="User" value={<span style={{ fontSize: 16 }}>{about.userName}</span>} />
              <StatCard plain label="OS" value={<span style={{ fontSize: 15 }}>{about.osName}</span>} sub={about.osVersion} />
              <StatCard plain label="Memory" value={<span style={{ fontSize: 16 }}>{formatBytes(about.totalMemoryBytes)}</span>} />
              <StatCard plain label="Processor" value={<span style={{ fontSize: 14 }}>{about.processor}</span>} />
              <StatCard plain label="Hardware" value={<span style={{ fontSize: 14 }}>{`${about.manufacturer} ${about.model}`.trim() || "-"}</span>} />
              <StatCard plain label="BIOS" value={<span style={{ fontSize: 14 }}>{about.biosVersion || "-"}</span>} sub={about.systemType} />
              <StatCard plain label="Last boot" value={<span style={{ fontSize: 14 }} className="mono">{about.lastBoot}</span>} sub={about.installDate ? `Installed ${about.installDate}` : ""} />
            </div>
          ) : (
            <div className="empty">Reading system identity</div>
          )}
          <div className="toolbar" style={{ marginTop: 14 }}>
            <Button className="compact" onClick={() => api.runControl("winx-system").then(notify).catch((e) => notify(String(e)))}>
              Open Windows About
            </Button>
            <Button className="compact" onClick={() => api.runControl("msinfo").then(notify).catch((e) => notify(String(e)))}>
              System Information
            </Button>
          </div>
        </Panel>

        <div id="winx-power">
          <Panel
            title="Power plans"
            extra={
              plans.some((p) => p.active) ? (
                <Chip tone="safe">{plans.find((p) => p.active)?.name}</Chip>
              ) : null
            }
          >
            <div className="tile-grid" style={{ gridTemplateColumns: "1fr" }}>
              {plans.map((p) => (
                <div
                  key={p.guid}
                  className="stat-card raised"
                  style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12 }}
                >
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontSize: 14.5, fontWeight: 600 }}>{p.name}</div>
                    <div className="sub mono" style={{ fontSize: 11.5 }}>
                      {p.guid}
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
              ))}
            </div>
            <div className="toolbar" style={{ marginTop: 12 }}>
              <Button className="compact" onClick={() => api.runControl("winx-power").then(notify).catch((e) => notify(String(e)))}>
                Classic Power Options
              </Button>
            </div>
          </Panel>
        </div>
      </div>

      <div id="winx-events">
        <Panel
          title="Event Viewer"
          extra={
            <div className="toolbar">
              <Field label="Log">
                <select value={log} onChange={(e) => setLog(e.target.value)}>
                  <option>System</option>
                  <option>Application</option>
                  <option>Security</option>
                  <option>Setup</option>
                </select>
              </Field>
              <Field label="Level">
                <select value={level} onChange={(e) => setLevel(e.target.value)}>
                  <option value="All">All</option>
                  <option value="Warning">Warning+</option>
                  <option value="Error">Error+</option>
                </select>
              </Field>
            </div>
          }
        >
          <div className="table-wrap" style={{ maxHeight: 360 }}>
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
                      <Chip tone={e.level.includes("Error") || e.level.includes("Critical") ? "danger" : "warn"}>
                        {e.level}
                      </Chip>
                    </td>
                    <td>{e.source}</td>
                    <td className="mono">{e.eventId}</td>
                    <td className="path">{e.message}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {!events.length && <div className="empty">No events for this filter.</div>}
          </div>
        </Panel>
      </div>
    </div>
  );
}
