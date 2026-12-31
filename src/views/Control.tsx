import { useDeferredValue, useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, setCached } from "../lib/cache";
import type { ControlAction } from "../types";
import { BrandMark } from "../components/BrandMark";
import { Button } from "../components/Button";
import { Field } from "../components/Field";
import { Icon, type IconName } from "../components/Icon";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

function iconForGroup(group: string): IconName {
  switch (group) {
    case "Win+X":
      return "control";
    case "Settings":
      return "services";
    case "Hardware":
      return "hardware";
    case "Security":
      return "shield";
    case "Diagnostics":
      return "sensors";
    case "Network":
      return "network";
    case "Storage":
      return "storage";
    case "Power":
      return "power";
    case "GPU":
      return "gpu";
    default:
      return "hardwareTools";
  }
}

const GROUP_ORDER = [
  "Win+X",
  "Settings",
  "Hardware",
  "Security",
  "Diagnostics",
  "Network",
  "Storage",
  "Power",
  "Legacy",
  "GPU",
];

export default function ControlView({ notify }: Props) {
  const [actions, setActions] = useState<ControlAction[]>(() => getCached("control-catalog") ?? []);
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [group, setGroup] = useState("All");

  useEffect(() => {
    api
      .controlCatalog()
      .then((rows) => {
        setCached("control-catalog", rows);
        setActions(rows);
      })
      .catch((e) => notify(String(e)));
  }, [notify]);

  const availableGroups = useMemo(() => {
    const names = new Set(actions.map((a) => a.group));
    return ["All", ...GROUP_ORDER.filter((g) => names.has(g)), ...[...names].filter((g) => !GROUP_ORDER.includes(g))];
  }, [actions]);

  const groups = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    const map = new Map<string, ControlAction[]>();
    for (const action of actions) {
      if (group !== "All" && action.group !== group) continue;
      if (q && !`${action.title} ${action.description} ${action.group}`.toLowerCase().includes(q)) continue;
      const list = map.get(action.group) ?? [];
      list.push(action);
      map.set(action.group, list);
    }
    const ordered = GROUP_ORDER.filter((g) => map.has(g)).map((g) => [g, map.get(g)!] as const);
    for (const [g, items] of map) {
      if (!GROUP_ORDER.includes(g)) ordered.push([g, items]);
    }
    return ordered;
  }, [actions, deferredQuery, group]);

  const run = async (id: string) => {
    try {
      notify(await api.runControl(id));
    } catch (e) {
      notify(String(e));
    }
  };

  return (
    <div className="view">
      <ViewHead
        title="Control Center"
        subtitle={`${actions.length} native Windows launchers across ${Math.max(0, availableGroups.length - 1)} categories.`}
      >
        <Field label="Search">
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Settings, MMC snap-ins, diagnostics"
          />
        </Field>
        <Field label="Group">
          <select value={group} onChange={(e) => setGroup(e.target.value)}>
            {availableGroups.map((g) => (
              <option key={g} value={g}>
                {g}
              </option>
            ))}
          </select>
        </Field>
      </ViewHead>

      {groups.map(([groupName, items]) => (
        <section key={groupName} className="group-block">
          <div className="group-label">
            {groupName} · {items.length}
          </div>
          <div className="tile-grid">
            {items.map((a) => (
              <button key={a.id} type="button" className="stat-card" onClick={() => run(a.id)}>
                <div className="stat-top">
                  <div className="label">{a.group}</div>
                  {a.id.includes("nvidia") ? (
                    <BrandMark hint="NVIDIA" kind="gpu" size="sm" />
                  ) : (
                    <span className="icon-well">
                      <Icon name={iconForGroup(a.group)} size={16} />
                    </span>
                  )}
                </div>
                <div className="value" style={{ fontSize: 16.5, marginTop: 8 }}>
                  {a.title}
                </div>
                <div className="sub tile-desc">{a.description.replace(/—/g, ":")}</div>
              </button>
            ))}
          </div>
        </section>
      ))}
      {!groups.length && <div className="empty">No matching tools.</div>}
      {groups.length > 0 && (
        <div className="toolbar spaced">
          <Button className="compact" onClick={() => api.controlCatalog().then(setActions)}>
            Refresh catalog
          </Button>
        </div>
      )}
    </div>
  );
}
