import { useCallback, useDeferredValue, useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import type { ScheduledTask } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { useConfirm } from "../components/ConfirmModal";
import { Field } from "../components/Field";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function SchedulerView({ notify }: Props) {
  const [tasks, setTasks] = useState<ScheduledTask[]>(() => getCached("scheduler") ?? []);
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [loading, setLoading] = useState(false);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const { ask, modal } = useConfirm();

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const { data, elapsedMs } = await timedFetch("scheduler", () => api.scheduledTasks(500));
      setTasks(data);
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
    if (!q) return tasks;
    return tasks.filter((t) => `${t.name} ${t.author} ${t.taskToRun} ${t.status}`.toLowerCase().includes(q));
  }, [tasks, deferredQuery]);

  const runAction = (work: () => Promise<string>) => {
    work()
      .then((m) => {
        notify(m);
        void load();
      })
      .catch((e) => notify(String(e)));
  };

  const disable = async (name: string) => {
    const ok = await ask({
      title: "Disable task",
      message: `Disable "${name}"? It will not run until enabled again.`,
      confirmLabel: "Disable",
    });
    if (!ok) return;
    runAction(() => api.setScheduledTask(name, false));
  };

  const end = async (name: string) => {
    const ok = await ask({
      title: "End task",
      message: `End the running instance of "${name}"?`,
      confirmLabel: "End",
    });
    if (!ok) return;
    runAction(() => api.endScheduledTask(name));
  };

  return (
    <div className="view">
      <ViewHead
        title="Task Scheduler"
        subtitle="Parallel XML task reader with instant search and direct run, end, enable, and disable controls."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Field label="Search">
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Task name or command" />
        </Field>
        <Button onClick={load} disabled={loading}>
          {loading ? "Syncing..." : "Refresh"}
        </Button>
        <Button onClick={() => api.runControl("task-scheduler").then(notify).catch((e) => notify(String(e)))}>
          Open console
        </Button>
      </ViewHead>

      <Panel title="Scheduled tasks" extra={<Chip>{filtered.length} tasks</Chip>}>
        <div className="table-wrap" style={{ maxHeight: "calc(100vh - 250px)" }}>
          <table className="data">
            <thead>
              <tr>
                <th>Task</th>
                <th>Status</th>
                <th>Trigger</th>
                <th>Actions</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((t) => (
                <tr key={t.name}>
                  <td>
                    <div style={{ fontWeight: 500 }}>{t.name}</div>
                    <div className="mono path" style={{ color: "var(--ca-ink-muted)", fontSize: 11.5 }}>
                      {t.taskToRun}
                    </div>
                  </td>
                  <td>
                    <Chip tone={/ready|running/i.test(t.status) ? "safe" : "default"}>{t.status}</Chip>
                  </td>
                  <td>{t.scheduleType}</td>
                  <td>
                    <div className="toolbar" style={{ gap: 5 }}>
                      <Button className="compact" onClick={() => runAction(() => api.runScheduledTask(t.name))}>
                        Run
                      </Button>
                      <Button className="compact" onClick={() => end(t.name)}>
                        End
                      </Button>
                      <Button className="compact" onClick={() => runAction(() => api.setScheduledTask(t.name, true))}>
                        Enable
                      </Button>
                      <Button className="compact" variant="danger" onClick={() => disable(t.name)}>
                        Disable
                      </Button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {!filtered.length && !loading && <div className="empty">No scheduled tasks matched.</div>}
        </div>
      </Panel>
      {modal}
    </div>
  );
}
