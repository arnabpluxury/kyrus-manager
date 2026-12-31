import { useDeferredValue, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, setCached } from "../lib/cache";
import { useBusy } from "../lib/busy";
import type { BloatItem, BloatScanResult } from "../types";
import { Button } from "../components/Button";
import { Callout } from "../components/Callout";
import { Chip } from "../components/Chip";
import { useConfirm } from "../components/ConfirmModal";
import { Field } from "../components/Field";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

const severityTone = (s: string) => {
  if (s === "critical" || s === "high") return "danger" as const;
  if (s === "medium") return "warn" as const;
  return "neutral" as const;
};

export default function BloatwareView({ notify }: Props) {
  const [result, setResult] = useState<BloatScanResult | null>(() => getCached("bloatware"));
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [kind, setKind] = useState("All");
  const [q, setQ] = useState("");
  const deferredQ = useDeferredValue(q);
  const [loading, setLoading] = useState(false);
  const [elapsedMs, setElapsedMs] = useState<number | null>(null);
  const busy = useBusy();
  const { ask, modal } = useConfirm();

  const scan = async () => {
    if (loading) return;
    setLoading(true);
    busy.begin("bloatware", "Bloatware Free scan");
    const t0 = performance.now();
    try {
      const res = await api.scanBloatware();
      const ms = Math.max(0.1, performance.now() - t0);
      setCached("bloatware", res, ms);
      setResult(res);
      setElapsedMs(ms);
      setSelected(new Set(res.items.filter((i) => i.severity === "high" || i.severity === "critical").map((i) => i.id)));
      notify(`Scan done in ${ms.toFixed(0)} ms: ${res.bloatCount} bloat, ${res.threatCount} threats`);
    } catch (e) {
      notify(String(e));
    } finally {
      busy.end("bloatware");
      setLoading(false);
    }
  };

  const items = useMemo(() => {
    let rows = result?.items ?? [];
    if (kind !== "All") rows = rows.filter((i) => i.kind === kind);
    const needle = deferredQ.trim().toLowerCase();
    if (needle) {
      rows = rows.filter((i) =>
        `${i.name} ${i.reason} ${i.publisher} ${i.kind}`.toLowerCase().includes(needle),
      );
    }
    return rows;
  }, [result, kind, deferredQ]);

  const toggle = (id: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const selectVisible = () => setSelected(new Set(items.map((i) => i.id)));

  const removeSelected = async () => {
    const ids = [...selected];
    if (!ids.length) return;
    const ok = await ask({
      title: "Remove selected items",
      message: `Remove ${ids.length} item(s)? AppX and provisioned OEM apps will be uninstalled, services disabled, and Defender threats scanned.`,
      confirmLabel: "Remove",
    });
    if (!ok) return;
    busy.begin("bloatware", "Removing bloat / threats");
    try {
      const rows = await api.removeBloatItems(ids);
      const failed = rows.filter((r) => !r.ok);
      notify(
        failed.length
          ? `Done with ${failed.length} failure(s): ${failed[0].message}`
          : `Removed ${rows.length} item(s)`,
      );
      await scan();
    } catch (e) {
      notify(String(e));
      busy.end("bloatware");
    }
  };

  return (
    <div className="view">
      <ViewHead
        title="Bloatware Free"
        subtitle="Transparent scan for Store clutter, provisioned OEM apps, Defender detections, and telemetry services."
      >
        {elapsedMs != null && <Chip tone="safe">{elapsedMs.toFixed(0)} ms</Chip>}
        <Field label="Filter">
          <select value={kind} onChange={(e) => setKind(e.target.value)}>
            <option>All</option>
            <option value="appx">AppX</option>
            <option value="provisioned">Provisioned</option>
            <option value="threat">Threats</option>
            <option value="service">Services</option>
          </select>
        </Field>
        <Field label="Search">
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Name or reason" />
        </Field>
        <Button variant="primary" onClick={scan} disabled={loading}>
          {loading ? "Scanning..." : "Scan PC"}
        </Button>
        <Button onClick={selectVisible} disabled={!items.length}>
          Select visible
        </Button>
        <Button variant="danger" onClick={removeSelected} disabled={!selected.size}>
          Remediate ({selected.size})
        </Button>
      </ViewHead>

      {result && (
        <div className="grid-cards">
          <StatCard label="Packages scanned" value={result.scannedPackages} />
          <StatCard label="Bloat flagged" value={result.bloatCount} />
          <StatCard label="Threats" value={result.threatCount} />
          <StatCard
            label="Access level"
            value={result.elevated ? "Admin" : "Standard"}
            sub={result.elevated ? "Full removal available" : "Elevate for OEM and services"}
          />
        </div>
      )}

      {result && result.threatCount > 0 && (
        <Callout tone="danger" title={`${result.threatCount} Windows Defender detection(s) require attention`}>
          Review the highlighted threat rows below before remediating. High-severity items are pre-selected for action.
        </Callout>
      )}

      {result && !result.elevated && (
        <Callout
          tone="warn"
          title="Running with Standard privileges"
          action={
            <Button
              className="compact"
              onClick={() =>
                api
                  .relaunchAdmin()
                  .then(() => notify("Elevation requested"))
                  .catch((e) => notify(String(e)))
              }
            >
              Elevate
            </Button>
          }
        >
          Provisioned OEM packages and system telemetry services require Administrator access to remove or disable.
        </Callout>
      )}

      {result?.notes?.length ? (
        <Callout tone="info" title="Audit notes">
          {result.notes.join(" · ")}
        </Callout>
      ) : null}

      <Panel
        title="Findings"
        extra={<Chip tone={result?.threatCount ? "danger" : "neutral"}>{items.length} shown</Chip>}
      >
        <div className="table-wrap" style={{ maxHeight: "calc(100vh - 340px)" }}>
          <table className="data">
            <thead>
              <tr>
                <th></th>
                <th>Name</th>
                <th>Kind</th>
                <th>Severity</th>
                <th>Reason</th>
                <th>Publisher</th>
                <th>Version</th>
              </tr>
            </thead>
            <tbody>
              {items.map((i: BloatItem) => (
                <tr key={i.id} className={selected.has(i.id) ? "selected" : ""}>
                  <td>
                    <input
                      className="check"
                      type="checkbox"
                      checked={selected.has(i.id)}
                      onChange={() => toggle(i.id)}
                      disabled={!i.removable}
                    />
                  </td>
                  <td>
                    <div style={{ fontWeight: 500 }}>{i.name}</div>
                    {i.path ? (
                      <div className="sub path mono" style={{ fontSize: 11.5 }}>
                        {i.path}
                      </div>
                    ) : null}
                  </td>
                  <td>
                    <Chip>{i.kind}</Chip>
                  </td>
                  <td>
                    <Chip tone={severityTone(i.severity)}>{i.severity}</Chip>
                  </td>
                  <td>{i.reason}</td>
                  <td className="path">{i.publisher || "-"}</td>
                  <td className="mono">{i.version || i.details || "-"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {!items.length && (
            <div className="empty">
              {result ? "No items match this filter." : "Click Scan PC to audit installed packages and services."}
            </div>
          )}
        </div>
      </Panel>
      {modal}
    </div>
  );
}
