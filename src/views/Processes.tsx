import { useDeferredValue, useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, setCached } from "../lib/cache";
import { useExeIcons } from "../lib/exeIcons";
import { formatBytes } from "../lib/format";
import type { ProcessInfo } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { useConfirm } from "../components/ConfirmModal";
import { Field } from "../components/Field";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function ProcessesView({ notify }: Props) {
  const [list, setList] = useState<ProcessInfo[]>(() => getCached("processes") ?? []);
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [sort, setSort] = useState<"cpu" | "mem" | "name">("cpu");
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const { ask, modal } = useConfirm();

  useEffect(() => {
    let alive = true;
    const tick = () => {
      const t0 = performance.now();
      api
        .processes()
        .then((rows) => {
          if (!alive) return;
          setCached("processes", rows);
          setList(rows);
          setLatencyMs(Math.max(0.1, performance.now() - t0));
        })
        .catch((e) => {
          if (alive) notify(String(e));
        });
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [notify]);

  const filtered = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    let rows = list;
    if (q) {
      rows = rows.filter(
        (p) =>
          p.name.toLowerCase().includes(q) ||
          String(p.pid).includes(q) ||
          (p.path ?? "").toLowerCase().includes(q),
      );
    }
    rows = [...rows].sort((a, b) => {
      if (sort === "name") return a.name.localeCompare(b.name);
      if (sort === "mem") return b.memoryBytes - a.memoryBytes;
      return b.cpuUsage - a.cpuUsage || b.memoryBytes - a.memoryBytes;
    });
    return rows;
  }, [list, deferredQuery, sort]);

  const visibleRows = useMemo(() => filtered.slice(0, 400), [filtered]);
  const exeIcons = useExeIcons(useMemo(() => visibleRows.slice(0, 120).map((p) => p.path), [visibleRows]));

  const toggle = (pid: number) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(pid)) next.delete(pid);
      else next.add(pid);
      return next;
    });
  };

  const endTasks = async () => {
    const pids = [...selected];
    if (!pids.length) return;
    const ok = await ask({
      title: "End tasks",
      message: `End ${pids.length} process(es)? Unsaved work in those apps will be lost.`,
      confirmLabel: "End task",
    });
    if (!ok) return;
    const t0 = performance.now();
    try {
      const results = await api.killProcesses(pids);
      const failed = results.filter(([, r]) => r && "Err" in r);
      const killedSet = new Set(results.filter(([, r]) => !r || !("Err" in r)).map(([pid]) => pid));
      setList((prev) => prev.filter((p) => !killedSet.has(p.pid)));
      setSelected(new Set());
      const ms = (performance.now() - t0).toFixed(1);
      notify(
        failed.length
          ? `Terminated ${killedSet.size}/${pids.length} in ${ms} ms (${failed.length} protected)`
          : `Terminated ${killedSet.size} process(es) in ${ms} ms`,
      );
    } catch (e) {
      notify(String(e));
    }
  };

  const endTrees = async () => {
    const pids = [...selected];
    if (!pids.length) return;
    const ok = await ask({
      title: "End process tree",
      message: `End ${pids.length} process tree(s) including child processes?`,
      confirmLabel: "End tree",
    });
    if (!ok) return;
    const t0 = performance.now();
    await Promise.all(
      pids.map((pid) =>
        api.killProcessTree(pid).catch((e) => {
          notify(`${pid}: ${String(e)}`);
        }),
      ),
    );
    setSelected(new Set());
    notify(`Process tree ended in ${(performance.now() - t0).toFixed(1)} ms`);
  };

  const suspendSelected = async (resume = false) => {
    const pids = [...selected];
    if (!pids.length) return;
    const t0 = performance.now();
    await Promise.all(
      pids.map((pid) =>
        (resume ? api.resumeProcess(pid) : api.suspendProcess(pid)).catch((e) => {
          notify(`${pid}: ${String(e)}`);
        }),
      ),
    );
    notify(`${resume ? "Resumed" : "Suspended"} ${pids.length} process(es) in ${(performance.now() - t0).toFixed(1)} ms`);
  };

  return (
    <div className="view">
      <ViewHead
        title="Processes"
        subtitle="Live Win32 process manager with sub-millisecond terminate, suspend/resume, tree kill, and priority control."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Field label="Search">
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Name, PID, or path" />
        </Field>
        <Field label="Sort">
          <select value={sort} onChange={(e) => setSort(e.target.value as typeof sort)}>
            <option value="cpu">CPU</option>
            <option value="mem">Memory</option>
            <option value="name">Name</option>
          </select>
        </Field>
        <Button className="compact" onClick={() => suspendSelected(false)} disabled={!selected.size}>
          Suspend
        </Button>
        <Button className="compact" onClick={() => suspendSelected(true)} disabled={!selected.size}>
          Resume
        </Button>
        <Button className="compact" variant="danger" onClick={endTasks} disabled={!selected.size}>
          End task
        </Button>
        <Button className="compact" variant="danger" onClick={endTrees} disabled={!selected.size}>
          End tree
        </Button>
      </ViewHead>

      <Panel title="Active processes" extra={<Chip>{filtered.length} running</Chip>}>
        <div className="table-wrap" style={{ maxHeight: "calc(100vh - 250px)" }}>
          <table className="data">
            <thead>
              <tr>
                <th></th>
                <th>Name</th>
                <th>PID</th>
                <th>CPU</th>
                <th>Memory</th>
                <th>Disk R/W</th>
                <th>Status</th>
                <th>Path</th>
                <th>Priority</th>
              </tr>
            </thead>
            <tbody>
              {visibleRows.map((p) => {
                const iconUrl = p.path ? exeIcons[p.path] : undefined;
                return (
                <tr key={p.pid} className={selected.has(p.pid) ? "selected" : ""}>
                  <td>
                    <input
                      className="check"
                      type="checkbox"
                      checked={selected.has(p.pid)}
                      onChange={() => toggle(p.pid)}
                    />
                  </td>
                  <td style={{ fontWeight: 500 }}>
                    <div className="ca-proc-name-cell">
                      {iconUrl ? (
                        <img className="ca-proc-icon" src={iconUrl} alt="" />
                      ) : (
                        <span className="ca-proc-icon fallback">{p.name.slice(0, 1).toUpperCase()}</span>
                      )}
                      <span>{p.name}</span>
                    </div>
                  </td>
                  <td className="mono">{p.pid}</td>
                  <td className="mono" style={{ color: p.cpuUsage >= 15 ? "var(--ca-warn)" : undefined }}>
                    {p.cpuUsage.toFixed(1)}%
                  </td>
                  <td className="mono">{formatBytes(p.memoryBytes)}</td>
                  <td className="mono">
                    {formatBytes(p.diskReadBytes)} / {formatBytes(p.diskWriteBytes)}
                  </td>
                  <td>{p.status}</td>
                  <td className="path mono">
                    {p.path ? (
                      <button
                        type="button"
                        className="linkish"
                        title="Reveal in Explorer"
                        onClick={() =>
                          api.revealInExplorer(p.path!).then(notify).catch((e) => notify(String(e)))
                        }
                      >
                        {p.path}
                      </button>
                    ) : (
                      "-"
                    )}
                  </td>
                  <td>
                    <select
                      className="priority-select"
                      defaultValue="normal"
                      onChange={(e) =>
                        api
                          .setPriority(p.pid, e.target.value)
                          .then(() => notify(`Priority updated for ${p.name}`))
                          .catch((err) => notify(String(err)))
                      }
                    >
                      <option value="idle">Low</option>
                      <option value="below_normal">Below</option>
                      <option value="normal">Normal</option>
                      <option value="above_normal">Above</option>
                      <option value="high">High</option>
                      <option value="realtime">Realtime</option>
                    </select>
                  </td>
                </tr>
                );
              })}
            </tbody>
          </table>
          {!filtered.length && <div className="empty">No processes match this search.</div>}
        </div>
      </Panel>
      {modal}
    </div>
  );
}
