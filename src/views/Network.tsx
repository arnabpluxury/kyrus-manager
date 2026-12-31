import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import { formatBytes } from "../lib/format";
import type { NetworkAdapter } from "../types";
import { BrandMark } from "../components/BrandMark";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { useConfirm } from "../components/ConfirmModal";
import { Icon } from "../components/Icon";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function NetworkView({ notify }: Props) {
  const [adapters, setAdapters] = useState<NetworkAdapter[]>(() => getCached("net-adapters") ?? []);
  const [ip, setIp] = useState<{ adapter: string; details: string }[]>(() => getCached("ipconfig") ?? []);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const { ask, modal } = useConfirm();

  const load = useCallback(async () => {
    const t0 = performance.now();
    try {
      const [aRes, ipRes] = await Promise.all([
        timedFetch("net-adapters", () => api.networkAdapters()),
        timedFetch("ipconfig", () => api.ipconfig()),
      ]);
      setAdapters(aRes.data);
      setIp(ipRes.data);
      setLatencyMs(Math.max(0.1, performance.now() - t0));
    } catch (e) {
      notify(String(e));
    }
  }, [notify]);

  useEffect(() => {
    void load();
    const id = window.setInterval(() => {
      api.networkAdapters().then(setAdapters).catch(() => undefined);
    }, 1500);
    return () => window.clearInterval(id);
  }, [load]);

  const renew = async () => {
    const ok = await ask({
      title: "Release and renew",
      message: "Release the current IP address and request a new one? Connections may drop briefly.",
      confirmLabel: "Release / Renew",
    });
    if (!ok) return;
    api.runControl("release-renew").then(notify).catch((e) => notify(String(e)));
  };

  return (
    <div className="view">
      <ViewHead title="Network" subtitle="Live network adapters, traffic counters, ipconfig details, and DNS controls.">
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Button onClick={load}>Refresh</Button>
        <Button onClick={() => api.runControl("flush-dns").then(notify).catch((e) => notify(String(e)))}>
          Flush DNS
        </Button>
        <Button variant="danger" onClick={renew}>
          Release / Renew
        </Button>
        <Button onClick={() => api.runControl("winx-ncpa").then(notify).catch((e) => notify(String(e)))}>
          Connections
        </Button>
      </ViewHead>

      <div className="grid-cards" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(290px, 1fr))" }}>
        {adapters.map((a) => (
          <div key={a.name} className="stat-card">
            <div className="stat-top">
              <div className="label">Adapter</div>
              <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <BrandMark hint={a.name} kind="network" size="sm" />
                <span className="icon-well">
                  <Icon name="networkNodes" size={16} />
                </span>
              </div>
            </div>
            <div className="value" style={{ fontSize: 18, marginTop: 8 }}>
              {a.name}
            </div>
            <div className="sub mono">
              Rx {formatBytes(a.receivedBytes)} · Tx {formatBytes(a.transmittedBytes)}
              <br />
              Packets {a.packetsReceived} / {a.packetsTransmitted} · Errors {a.errorsOnReceived}/
              {a.errorsOnTransmitted}
            </div>
            <div className="toolbar" style={{ marginTop: 14 }}>
              <Button
                className="compact"
                onClick={async () => {
                  const ok = await ask({
                    title: "Enable adapter",
                    message: `Enable network adapter "${a.name}"?`,
                    confirmLabel: "Enable",
                  });
                  if (!ok) return;
                  api.setAdapterEnabled(a.name, true).then(notify).then(load).catch((e) => notify(String(e)));
                }}
              >
                Enable
              </Button>
              <Button
                className="compact"
                variant="danger"
                onClick={async () => {
                  const ok = await ask({
                    title: "Disable adapter",
                    message: `Disable "${a.name}"? You may lose connectivity.`,
                    confirmLabel: "Disable",
                  });
                  if (!ok) return;
                  api.setAdapterEnabled(a.name, false).then(notify).then(load).catch((e) => notify(String(e)));
                }}
              >
                Disable
              </Button>
            </div>
          </div>
        ))}
      </div>

      <Panel title="IP configuration" extra={<Chip>{ip.length} interfaces</Chip>}>
        <div className="table-wrap" style={{ maxHeight: "calc(100vh - 420px)" }}>
          <table className="data">
            <thead>
              <tr>
                <th>Section</th>
                <th>Details</th>
              </tr>
            </thead>
            <tbody>
              {ip.map((e) => (
                <tr key={e.adapter}>
                  <td style={{ fontWeight: 500 }}>{e.adapter}</td>
                  <td>
                    <pre className="ip-pre">{e.details}</pre>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Panel>
      {modal}
    </div>
  );
}
