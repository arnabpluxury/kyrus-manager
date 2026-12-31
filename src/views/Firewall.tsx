import { useCallback, useDeferredValue, useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import type { FirewallProfile, FirewallRule } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { useConfirm } from "../components/ConfirmModal";
import { Field } from "../components/Field";
import { Icon } from "../components/Icon";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function FirewallView({ notify }: Props) {
  const [profiles, setProfiles] = useState<FirewallProfile[]>(() => getCached("fw-profiles") ?? []);
  const [rules, setRules] = useState<FirewallRule[]>(() => getCached("fw-rules") ?? []);
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const { ask, modal } = useConfirm();

  const load = useCallback(async () => {
    const t0 = performance.now();
    try {
      const [pRes, rRes] = await Promise.all([
        timedFetch("fw-profiles", () => api.firewallProfiles()),
        timedFetch("fw-rules", () => api.firewallRules(400)),
      ]);
      setProfiles(pRes.data);
      setRules(rRes.data);
      setLatencyMs(Math.max(0.1, performance.now() - t0));
    } catch (e) {
      notify(String(e));
    }
  }, [notify]);

  useEffect(() => {
    void load();
  }, [load]);

  const filtered = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    if (!q) return rules;
    return rules.filter((r) => `${r.name} ${r.direction} ${r.action} ${r.profiles}`.toLowerCase().includes(q));
  }, [rules, deferredQuery]);

  const setState = async (profile: FirewallProfile, enable: boolean) => {
    if (!enable) {
      const ok = await ask({
        title: "Turn firewall off",
        message: `Disable the ${profile.name} firewall profile?`,
        confirmLabel: "Turn off",
      });
      if (!ok) return;
    }
    try {
      const msg = await api.firewallSetState(profile.name.split(/\s+/)[0] || "all", enable);
      notify(msg);
      await load();
    } catch (e) {
      notify(String(e));
    }
  };

  return (
    <div className="view">
      <ViewHead
        title="Firewall"
        subtitle="Direct registry inspection of Domain, Private, and Public profiles plus active firewall rules."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Button onClick={load}>Refresh</Button>
        <Button onClick={() => api.runControl("wf-advanced").then(notify).catch((e) => notify(String(e)))}>
          Advanced Firewall
        </Button>
      </ViewHead>

      <div className="grid-cards" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(260px, 1fr))" }}>
        {profiles.map((p) => {
          const active = /on|true|1|enable/i.test(p.state);
          return (
            <div key={p.name} className="stat-card">
              <div className="stat-top">
                <div className="label">{p.name}</div>
                <span className="icon-well">
                  <Icon name="shield" size={16} />
                </span>
              </div>
              <div className="value-row">
                <div className="value" style={{ fontSize: 22 }}>
                  {p.state}
                </div>
                <Chip tone={active ? "safe" : "danger"}>{active ? "Protected" : "Off"}</Chip>
              </div>
              <div className="sub">
                In: {p.inbound} · Out: {p.outbound}
              </div>
              <div className="toolbar" style={{ marginTop: 14 }}>
                <Button className="compact" variant="primary" onClick={() => setState(p, true)}>
                  Turn on
                </Button>
                <Button className="compact" variant="danger" onClick={() => setState(p, false)}>
                  Turn off
                </Button>
              </div>
            </div>
          );
        })}
      </div>

      <Panel
        title="Firewall rules"
        extra={
          <div className="toolbar">
            <Chip>{filtered.length} rules</Chip>
            <Field label="Search">
              <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Name, direction, action" />
            </Field>
          </div>
        }
      >
        <div className="table-wrap" style={{ maxHeight: "calc(100vh - 440px)" }}>
          <table className="data">
            <thead>
              <tr>
                <th>Name</th>
                <th>Enabled</th>
                <th>Direction</th>
                <th>Profiles</th>
                <th>Action</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((r, i) => (
                <tr key={`${r.name}-${i}`}>
                  <td className="path" style={{ fontWeight: 500 }}>
                    {r.name}
                  </td>
                  <td>{r.enabled}</td>
                  <td>{r.direction}</td>
                  <td>{r.profiles}</td>
                  <td>
                    <Chip tone={/allow/i.test(r.action) ? "safe" : "caution"}>{r.action}</Chip>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {!filtered.length && <div className="empty">No firewall rules matched.</div>}
        </div>
      </Panel>
      {modal}
    </div>
  );
}
