import { useCallback, useDeferredValue, useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import { extractExePath, useExeIcons } from "../lib/exeIcons";
import type { ServiceInfo } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { useConfirm } from "../components/ConfirmModal";
import { Field } from "../components/Field";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function ServicesView({ notify }: Props) {
  const [list, setList] = useState<ServiceInfo[]>(() => getCached("services") ?? []);
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [statusFilter, setStatusFilter] = useState("All");
  const [loading, setLoading] = useState(false);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const { ask, modal } = useConfirm();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const { data, elapsedMs } = await timedFetch("services", () => api.services());
      setList(data);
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

  const filtered = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    return list.filter((s) => {
      if (statusFilter !== "All" && s.status !== statusFilter) return false;
      if (!q) return true;
      return (
        s.name.toLowerCase().includes(q) ||
        s.displayName.toLowerCase().includes(q) ||
        (s.description ?? "").toLowerCase().includes(q) ||
        (s.binaryPath ?? "").toLowerCase().includes(q)
      );
    });
  }, [list, deferredQuery, statusFilter]);

  const fallbackPaths = useMemo(
    () =>
      filtered
        .slice(0, 120)
        .map((s) => (!s.iconBase64 ? extractExePath(s.binaryPath) : null)),
    [filtered],
  );
  const exeIcons = useExeIcons(fallbackPaths);

  const act = async (
    name: string,
    action: "start" | "stop" | "restart" | "pause" | "continue" | "auto" | "manual" | "disabled",
    label: string,
  ) => {
    if (action === "stop" || action === "disabled" || action === "restart") {
      const ok = await ask({
        title: label,
        message: `${label} "${name}"? Dependent apps or features may be affected.`,
        confirmLabel: label,
      });
      if (!ok) return;
    }
    const t0 = performance.now();
    try {
      const msg = await api.controlService(name, action);
      notify(`${msg} (${(performance.now() - t0).toFixed(1)} ms)`);
      await load();
    } catch (e) {
      notify(String(e));
    }
  };

  return (
    <div className="view">
      <ViewHead
        title="Services"
        subtitle="Native Win32 Service Control Manager console with direct start, stop, restart, pause, and startup type controls."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Field label="Search">
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Name, path, description" />
        </Field>
        <Field label="Status">
          <select value={statusFilter} onChange={(e) => setStatusFilter(e.target.value)}>
            <option>All</option>
            <option>Running</option>
            <option>Stopped</option>
            <option>Paused</option>
          </select>
        </Field>
        <Button onClick={load} disabled={loading}>
          {loading ? "Syncing..." : "Refresh"}
        </Button>
        <Button onClick={() => api.runControl("services-msc").then(notify).catch((e) => notify(String(e)))}>
          Classic MMC
        </Button>
      </ViewHead>

      <Panel title="Windows services" extra={<Chip>{filtered.length} shown</Chip>}>
        <div className="table-wrap" style={{ maxHeight: "calc(100vh - 250px)" }}>
          <table className="data">
            <thead>
              <tr>
                <th>Service</th>
                <th>Status</th>
                <th>Startup</th>
                <th>PID</th>
                <th>Actions</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((s) => {
                const ep = !s.iconBase64 ? extractExePath(s.binaryPath) : null;
                const iconSrc = s.iconBase64 || (ep ? exeIcons[ep] : undefined);
                return (
                <tr key={s.name}>
                  <td>
                    <div className="app-row">
                      {iconSrc ? (
                        <img className="app-icon" src={iconSrc} alt="" />
                      ) : (
                        <div className="app-icon fallback">{(s.displayName || s.name).slice(0, 1)}</div>
                      )}
                      <div>
                        <div style={{ fontWeight: 500 }}>{s.displayName || s.name}</div>
                        <div className="mono path" style={{ color: "var(--ca-ink-muted)", fontSize: 11.5 }}>
                          {s.name}
                          {s.binaryPath ? ` · ${s.binaryPath}` : ""}
                        </div>
                        {s.description ? (
                          <div className="sub path" style={{ fontSize: 11.5, maxWidth: 420, marginTop: 2 }}>
                            {s.description}
                          </div>
                        ) : null}
                      </div>
                    </div>
                  </td>
                  <td>
                    <Chip tone={s.status === "Running" ? "safe" : s.status === "Paused" ? "warn" : "default"}>
                      {s.status}
                    </Chip>
                  </td>
                  <td>
                    <Chip>{s.startType}</Chip>
                  </td>
                  <td className="mono">{s.pid ?? "-"}</td>
                  <td>
                    <div className="toolbar" style={{ gap: 5 }}>
                      <Button className="compact" onClick={() => act(s.name, "start", "Start")}>
                        Start
                      </Button>
                      <Button className="compact" variant="danger" onClick={() => act(s.name, "stop", "Stop")}>
                        Stop
                      </Button>
                      <Button className="compact" onClick={() => act(s.name, "restart", "Restart")}>
                        Restart
                      </Button>
                      <Button className="compact" onClick={() => act(s.name, "auto", "Automatic")}>
                        Auto
                      </Button>
                      <Button className="compact" onClick={() => act(s.name, "manual", "Manual")}>
                        Manual
                      </Button>
                      <Button className="compact" variant="danger" onClick={() => act(s.name, "disabled", "Disable")}>
                        Disable
                      </Button>
                    </div>
                  </td>
                </tr>
                );
              })}
            </tbody>
          </table>
          {!filtered.length && !loading && <div className="empty">No services matched this filter.</div>}
        </div>
      </Panel>
      {modal}
    </div>
  );
}
