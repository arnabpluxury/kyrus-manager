import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import type { StartupItem } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { useConfirm } from "../components/ConfirmModal";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function StartupView({ notify }: Props) {
  const [items, setItems] = useState<StartupItem[]>(() => getCached("startup") ?? []);
  const [loading, setLoading] = useState(false);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const { ask, modal } = useConfirm();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const { data, elapsedMs } = await timedFetch("startup", () => api.startup());
      setItems(data);
      setLatencyMs(elapsedMs);
    } catch (e) {
      notify(String(e));
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    void load();
  }, [load]);

  const disable = async (item: StartupItem) => {
    const ok = await ask({
      title: "Disable startup item",
      message: `Remove startup entry "${item.name}" from ${item.location}?`,
      confirmLabel: "Disable",
    });
    if (!ok) return;
    try {
      await api.disableStartup(item.name, item.location);
      notify(`Removed ${item.name}`);
      await load();
    } catch (e) {
      notify(String(e));
    }
  };

  return (
    <div className="view">
      <ViewHead title="Startup" subtitle="Registry Run and RunOnce entries launched automatically when Windows signs in.">
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Button onClick={load} disabled={loading}>
          {loading ? "Syncing..." : "Refresh"}
        </Button>
      </ViewHead>

      <Panel title="Startup entries" extra={<Chip>{items.length} entries</Chip>}>
        <div className="table-wrap">
          <table className="data">
            <thead>
              <tr>
                <th>Name</th>
                <th>Location</th>
                <th>Command</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {items.map((i) => (
                <tr key={`${i.location}:${i.name}`}>
                  <td style={{ fontWeight: 500 }}>{i.name}</td>
                  <td>
                    <Chip>{i.location}</Chip>
                  </td>
                  <td className="mono path">{i.command}</td>
                  <td>
                    <Button className="compact" variant="danger" onClick={() => disable(i)}>
                      Disable
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {!items.length && !loading && <div className="empty">No startup entries found.</div>}
        </div>
      </Panel>
      {modal}
    </div>
  );
}
