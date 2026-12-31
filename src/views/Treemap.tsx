import { useEffect, useMemo, useState } from "react";
import { api } from "../lib/api";
import { getCached, setCached } from "../lib/cache";
import { useBusy } from "../lib/busy";
import { formatBytes } from "../lib/format";
import type { DriveInfo, TreemapNode } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { Field } from "../components/Field";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };
type Rect = { x: number; y: number; w: number; h: number; node: TreemapNode };

function squarify(nodes: TreemapNode[], x: number, y: number, w: number, h: number): Rect[] {
  const total = nodes.reduce((s, n) => s + Math.max(n.sizeBytes, 1), 0) || 1;
  const rects: Rect[] = [];
  let cx = x;
  let cy = y;
  let rw = w;
  let rh = h;
  const items = [...nodes].sort((a, b) => b.sizeBytes - a.sizeBytes);

  for (const node of items) {
    const ratio = Math.max(node.sizeBytes, 1) / total;
    if (rw >= rh) {
      const ww = Math.max(8, rw * ratio);
      rects.push({ x: cx, y: cy, w: ww, h: rh, node });
      cx += ww;
      rw -= ww;
    } else {
      const hh = Math.max(8, rh * ratio);
      rects.push({ x: cx, y: cy, w: rw, h: hh, node });
      cy += hh;
      rh -= hh;
    }
  }
  return rects;
}

const COLORS = ["#34d399", "#6ea8fe", "#e5a93b", "#94a3b8", "#2dd4bf", "#60a5fa", "#fbbf24", "#a1a1aa"];

export default function TreemapView({ notify }: Props) {
  const [drives, setDrives] = useState<DriveInfo[]>(() => getCached("drives") ?? []);
  const [root, setRoot] = useState("C:\\");
  const [tree, setTree] = useState<TreemapNode | null>(() => getCached("treemap:C:\\"));
  const [stack, setStack] = useState<string[]>(["C:\\"]);
  const [loading, setLoading] = useState(false);
  const [elapsedMs, setElapsedMs] = useState<number | null>(null);
  const busy = useBusy();

  useEffect(() => {
    api.drives().then((d) => {
      setCached("drives", d);
      setDrives(d);
      if (d[0]) {
        setRoot(d[0].mountPoint);
        setStack([d[0].mountPoint]);
      }
    });
  }, []);

  const load = async (path: string) => {
    if (loading) return;
    setLoading(true);
    const hit = getCached<TreemapNode>(`treemap:${path}`);
    if (hit) setTree(hit);
    busy.begin("treemap", "Building treemap");
    const t0 = performance.now();
    try {
      const node = await api.treemap(path, 28, 2);
      setCached(`treemap:${path}`, node);
      setTree(node);
      setRoot(path);
      setElapsedMs(Math.max(0.1, performance.now() - t0));
    } catch (e) {
      notify(String(e));
    } finally {
      busy.end("treemap");
      setLoading(false);
    }
  };

  useEffect(() => {
    if (root && !tree) void load(root);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const rects = useMemo(() => {
    if (!tree?.children?.length) return [] as Rect[];
    return squarify(tree.children, 0, 0, 1000, 560);
  }, [tree]);

  const drill = (node: TreemapNode) => {
    if (!node.isDir) return;
    setStack((s) => [...s, node.path]);
    void load(node.path);
  };

  const up = () => {
    if (stack.length <= 1) return;
    const next = stack.slice(0, -1);
    setStack(next);
    void load(next[next.length - 1]);
  };

  return (
    <div className="view">
      <ViewHead
        title="Disk Treemap"
        subtitle="Proportional space map backed by the shared folder cache. Double-click any folder block to drill in."
      >
        {elapsedMs != null && <Chip tone="safe">{elapsedMs.toFixed(0)} ms</Chip>}
        <Field label="Drive">
          <select
            value={drives.find((d) => root.startsWith(d.mountPoint))?.mountPoint ?? root}
            onChange={(e) => {
              setStack([e.target.value]);
              void load(e.target.value);
            }}
          >
            {drives.map((d) => (
              <option key={d.mountPoint} value={d.mountPoint}>
                {d.name}
              </option>
            ))}
          </select>
        </Field>
        <Button onClick={up} disabled={stack.length <= 1}>
          Up
        </Button>
        <Button variant="primary" disabled={loading} onClick={() => load(root)}>
          {loading ? "Mapping..." : "Refresh"}
        </Button>
      </ViewHead>

      <Panel title={root} extra={tree ? <Chip>{formatBytes(tree.sizeBytes)}</Chip> : null}>
        <svg className="treemap" viewBox="0 0 1000 560" role="img" aria-label="Disk treemap visualization">
          {rects.map((r, i) => (
            <g
              key={r.node.path}
              onDoubleClick={() => drill(r.node)}
              style={{ cursor: r.node.isDir ? "pointer" : "default" }}
            >
              <rect
                x={r.x + 2}
                y={r.y + 2}
                width={Math.max(0, r.w - 4)}
                height={Math.max(0, r.h - 4)}
                rx={10}
                fill={COLORS[i % COLORS.length]}
                fillOpacity={0.22}
                stroke={COLORS[i % COLORS.length]}
                strokeOpacity={0.55}
                strokeWidth={1}
              />
              {r.w > 72 && r.h > 40 && (
                <>
                  <text x={r.x + 14} y={r.y + 26} fill="var(--ca-ink)" fontSize="13" fontWeight="600">
                    {r.node.name.slice(0, Math.floor((r.w - 20) / 8))}
                  </text>
                  <text x={r.x + 14} y={r.y + 44} fill="var(--ca-ink-2)" fontSize="11.5" fontFamily="var(--mono)">
                    {formatBytes(r.node.sizeBytes)}
                  </text>
                </>
              )}
            </g>
          ))}
        </svg>
        {!rects.length && !loading && <div className="empty">No treemap data yet.</div>}
      </Panel>
    </div>
  );
}
