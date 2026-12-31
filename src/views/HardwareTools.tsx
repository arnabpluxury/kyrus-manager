import { useCallback, useEffect, useRef, useState } from "react";
import {
  BatteryCharging,
  Broadcast,
  Eye,
  Monitor,
  Network,
  Play,
  PlugsConnected,
  Stop,
} from "@phosphor-icons/react";
import { api } from "../lib/api";
import type { BatteryHealth, ListeningPort, PingResult } from "../types";
import { Button } from "../components/Button";
import { Callout } from "../components/Callout";
import { Chip } from "../components/Chip";
import { Meter } from "../components/Meter";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };
type ToolTab = "display" | "network" | "power";

const PIXEL_COLORS = [
  { name: "Pure Black", hex: "#000000" },
  { name: "Pure White", hex: "#FFFFFF" },
  { name: "Red Subpixel", hex: "#FF0000" },
  { name: "Green Subpixel", hex: "#00FF00" },
  { name: "Blue Subpixel", hex: "#0000FF" },
  { name: "50% Gray (Uniformity)", hex: "#808080" },
];

const PING_TARGETS = [
  { host: "1.1.1.1", label: "Cloudflare DNS", port: 443 },
  { host: "8.8.8.8", label: "Google DNS", port: 443 },
  { host: "github.com", label: "GitHub", port: 443 },
];

export default function HardwareToolsView({ notify }: Props) {
  const [tab, setTab] = useState<ToolTab>("display");

  // Display Hz + Dead Pixel + Ghosting test state
  const [measuredHz, setMeasuredHz] = useState<number>(0);
  const [frameMs, setFrameMs] = useState<number>(0);
  const [pixelIdx, setPixelIdx] = useState<number | null>(null);
  const [ufoSpeed, setUfoSpeed] = useState(480);
  const ufoRef = useRef<HTMLDivElement | null>(null);

  // Network Ping / Jitter & Listening Ports state
  const [pinging, setPinging] = useState(false);
  const [pingRows, setPingRows] = useState<Record<string, { last: PingResult; history: number[] }>>({});
  const [ports, setPorts] = useState<ListeningPort[]>([]);
  const [portsLoading, setPortsLoading] = useState(false);

  // Battery & Power Health state
  const [battery, setBattery] = useState<BatteryHealth | null>(null);

  // Real live monitor Refresh Rate (Hz) measurement via rAF delta
  useEffect(() => {
    if (tab !== "display") return;
    let raf = 0;
    let last = performance.now();
    let count = 0;
    let accMs = 0;
    let ufoX = 0;

    const step = (now: number) => {
      const dt = now - last;
      last = now;
      if (dt > 1 && dt < 200) {
        accMs += dt;
        count += 1;
        if (count >= 30) {
          const avg = accMs / count;
          setFrameMs(Math.round(avg * 100) / 100);
          setMeasuredHz(Math.round((1000 / avg) * 10) / 10);
          accMs = 0;
          count = 0;
        }
        if (ufoRef.current) {
          ufoX = (ufoX + (ufoSpeed * dt) / 1000) % 920;
          ufoRef.current.style.transform = `translate3d(${ufoX.toFixed(1)}px, 0, 0)`;
        }
      }
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [tab, ufoSpeed]);

  // Escape key closes Dead-Pixel fullscreen overlay
  useEffect(() => {
    if (pixelIdx == null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPixelIdx(null);
      else if (e.key === "ArrowRight" || e.key === " ") {
        e.preventDefault();
        setPixelIdx((i) => (i == null ? null : (i + 1) % PIXEL_COLORS.length));
      } else if (e.key === "ArrowLeft") {
        setPixelIdx((i) => (i == null ? null : (i - 1 + PIXEL_COLORS.length) % PIXEL_COLORS.length));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pixelIdx]);

  const pollPings = useCallback(async () => {
    const results = await Promise.all(
      PING_TARGETS.map((t) =>
        api.pingTarget(t.host, t.label, t.port).catch(() => ({
          host: t.host,
          label: t.label,
          ok: false,
          rttMs: null,
          method: "Error",
        })),
      ),
    );
    setPingRows((prev) => {
      const next = { ...prev };
      for (const r of results) {
        const old = next[r.host]?.history ?? [];
        const hist = r.rttMs != null ? [...old.slice(-24), r.rttMs] : old;
        next[r.host] = { last: r, history: hist };
      }
      return next;
    });
  }, []);

  useEffect(() => {
    if (!pinging) return;
    void pollPings();
    const id = window.setInterval(() => void pollPings(), 1800);
    return () => window.clearInterval(id);
  }, [pinging, pollPings]);

  const loadPorts = useCallback(async () => {
    setPortsLoading(true);
    try {
      setPorts(await api.listeningPorts(160));
    } catch (e) {
      notify(String(e));
    } finally {
      setPortsLoading(false);
    }
  }, [notify]);

  const loadBattery = useCallback(async () => {
    try {
      setBattery(await api.batteryHealth());
    } catch (e) {
      notify(String(e));
    }
  }, [notify]);

  useEffect(() => {
    if (tab === "network" && !ports.length) void loadPorts();
    if (tab === "power" && !battery) void loadBattery();
  }, [tab, ports.length, battery, loadPorts, loadBattery]);

  return (
    <div className="view">
      <ViewHead
        title="Hardware Lab"
        subtitle="Built-in Monitor Hz & Dead-Pixel Tester, Live Ping/Jitter & Port Inspector, and Battery Wear Diagnostics."
      />

      <div className="ca-subtabs" role="tablist" aria-label="Hardware lab tools">
        {(
          [
            ["display", "Monitor & Refresh Test"],
            ["network", "Ping, Jitter & Ports"],
            ["power", "Battery & Power Health"],
          ] as [ToolTab, string][]
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className={`ca-subtab${tab === id ? " is-active" : ""}`}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "display" && (
        <>
          <div className="grid-cards">
            <StatCard
              label="Measured Refresh"
              value={measuredHz ? `${measuredHz} Hz` : "Measuring"}
              sub="Real live rAF frame pacing"
              icon={<Monitor size={17} weight="duotone" />}
              well="cpu"
            />
            <StatCard
              label="Frame Interval"
              value={frameMs ? `${frameMs} ms` : "-"}
              sub="Actual compositor cadence"
              icon={<Eye size={17} weight="duotone" />}
            />
            <StatCard
              label="Screen Resolution"
              value={`${window.screen.width} × ${window.screen.height}`}
              sub={`Scale ${window.devicePixelRatio.toFixed(2)}x`}
              icon={<Monitor size={17} weight="duotone" />}
            />
            <StatCard
              label="Color Depth"
              value={`${window.screen.colorDepth}-bit`}
              sub="Display gamut pipeline"
              icon={<Eye size={17} weight="duotone" />}
            />
          </div>

          <Panel
            title="Dead-Pixel & Panel Uniformity Tester"
            subtitle="Click any solid screen color to inspect stuck/dead subpixels or backlight bleed. Press Space/Click to cycle, Esc to exit."
          >
            <div className="toolbar" style={{ gap: 10 }}>
              {PIXEL_COLORS.map((c, idx) => (
                <button
                  key={c.name}
                  type="button"
                  className="ca-pixel-swatch"
                  onClick={() => setPixelIdx(idx)}
                >
                  <span className="ca-pixel-dot" style={{ background: c.hex }} />
                  <span>{c.name}</span>
                </button>
              ))}
            </div>
          </Panel>

          <Panel
            title="Motion Clarity & Ghosting Strip (UFO-Class)"
            subtitle="Track the moving target with your eyes to spot pixel overdrive overshoot or VA dark smearing."
            extra={
              <div className="toolbar" style={{ gap: 6 }}>
                {[320, 480, 720, 960].map((s) => (
                  <Button
                    key={s}
                    className="compact"
                    variant={ufoSpeed === s ? "primary" : "default"}
                    onClick={() => setUfoSpeed(s)}
                  >
                    {s} px/s
                  </Button>
                ))}
              </div>
            }
          >
            <div className="ca-ufo-track">
              <div className="ca-ufo-target" ref={ufoRef}>
                <span className="ca-ufo-bar" />
                <span className="mono">{measuredHz ? `${Math.round(measuredHz)}Hz` : "LIVE"}</span>
                <span className="ca-ufo-bar" />
              </div>
            </div>
          </Panel>
        </>
      )}

      {tab === "network" && (
        <>
          <Panel
            title="Real-Time Multi-Host Latency & Jitter"
            subtitle="Native Rust TCP connect + ICMP RTT measurement without spawning PowerShell."
            extra={
              <div className="toolbar" style={{ gap: 8 }}>
                <Button variant={pinging ? "danger" : "primary"} onClick={() => setPinging((p) => !p)}>
                  {pinging ? <Stop size={14} weight="fill" /> : <Play size={14} weight="fill" />}
                  {pinging ? "Stop Ping" : "Start Live Ping"}
                </Button>
                <Button onClick={() => void pollPings()}>Ping Once</Button>
              </div>
            }
          >
            <div className="grid-cards" style={{ gridTemplateColumns: "repeat(3, minmax(0, 1fr))", marginBottom: 0 }}>
              {PING_TARGETS.map((t) => {
                const entry = pingRows[t.host];
                const hist = entry?.history ?? [];
                const avg = hist.length ? hist.reduce((a, b) => a + b, 0) / hist.length : null;
                const jitter =
                  hist.length >= 2
                    ? hist.slice(1).reduce((a, v, i) => a + Math.abs(v - hist[i]), 0) / (hist.length - 1)
                    : null;
                return (
                  <StatCard
                    key={t.host}
                    plain
                    label={`${t.label} (${t.host})`}
                    value={entry?.last.rttMs != null ? `${entry.last.rttMs} ms` : entry ? "Timeout" : "-"}
                    sub={
                      avg != null
                        ? `Avg ${avg.toFixed(1)} ms · Jitter ${jitter != null ? `${jitter.toFixed(1)} ms` : "-"} · ${entry?.last.method}`
                        : "Click Start Live Ping"
                    }
                    spark={hist}
                    sparkColor="var(--color-network)"
                    icon={<Broadcast size={17} weight="duotone" />}
                  />
                );
              })}
            </div>
          </Panel>

          <Panel
            title="Active Listening & Established Ports (TCPView-Class)"
            extra={
              <div className="toolbar" style={{ gap: 8 }}>
                <Chip>{ports.length} sockets</Chip>
                <Button className="compact" onClick={() => void loadPorts()} disabled={portsLoading}>
                  {portsLoading ? "Refreshing..." : "Refresh"}
                </Button>
              </div>
            }
          >
            <div className="table-wrap" style={{ maxHeight: 380 }}>
              <table className="data">
                <thead>
                  <tr>
                    <th>Proto</th>
                    <th>Port</th>
                    <th>Local Address</th>
                    <th>State</th>
                    <th>PID</th>
                  </tr>
                </thead>
                <tbody>
                  {ports.map((p, idx) => (
                    <tr key={`${p.protocol}-${p.localAddress}-${p.pid}-${idx}`}>
                      <td>
                        <Chip tone={p.protocol === "TCP" ? "safe" : "neutral"}>{p.protocol}</Chip>
                      </td>
                      <td className="mono" style={{ fontWeight: 600 }}>
                        {p.port}
                      </td>
                      <td className="mono path">{p.localAddress}</td>
                      <td>
                        <Chip tone={p.state === "LISTENING" ? "warn" : "safe"}>{p.state}</Chip>
                      </td>
                      <td className="mono">{p.pid}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              {!ports.length && <div className="empty">No active sockets loaded.</div>}
            </div>
          </Panel>
        </>
      )}

      {tab === "power" && (
        <>
          {battery && !battery.present && (
            <Callout tone="info" title={battery.status}>
              This computer is running on direct AC mains without an internal battery pack.
            </Callout>
          )}

          <div className="grid-cards">
            <StatCard
              label="Power Status"
              value={battery ? (battery.acOnline ? "AC Online" : "Battery") : "-"}
              sub={battery?.status ?? "Checking Windows power"}
              icon={<PlugsConnected size={17} weight="duotone" />}
              well="cpu"
            />
            <StatCard
              label="Charge Level"
              value={battery?.chargePercent != null ? `${battery.chargePercent}%` : "N/A"}
              sub={battery?.estimatedRuntimeMin ? `${battery.estimatedRuntimeMin} min remaining` : "Desktop / Full"}
              icon={<BatteryCharging size={17} weight="duotone" />}
            />
            <StatCard
              label="Battery Wear"
              value={battery?.wearPercent != null ? `${battery.wearPercent}%` : "N/A"}
              sub={
                battery?.fullChargeCapacityMwh && battery?.designCapacityMwh
                  ? `${battery.fullChargeCapacityMwh} / ${battery.designCapacityMwh} mWh`
                  : "Design capacity"
              }
              icon={<BatteryCharging size={17} weight="duotone" />}
            />
            <StatCard
              label="Cycle Count"
              value={battery?.cycleCount != null ? battery.cycleCount : "N/A"}
              sub="Reported by ACPI firmware"
              icon={<Network size={17} weight="duotone" />}
            />
          </div>

          {battery?.present && battery.wearPercent != null && (
            <Panel title="Battery Health Remaining">
              <Meter value={Math.max(0, 100 - battery.wearPercent)} tone={battery.wearPercent > 35 ? "disk" : "cpu"} />
              <div className="sub" style={{ marginTop: 10 }}>
                Effective battery capacity remaining: {(100 - battery.wearPercent).toFixed(1)}% of original factory rating.
              </div>
            </Panel>
          )}
        </>
      )}

      {pixelIdx != null && (
        <div
          className="ca-pixel-overlay"
          style={{ background: PIXEL_COLORS[pixelIdx].hex }}
          onClick={() => setPixelIdx((i) => (i == null ? null : (i + 1) % PIXEL_COLORS.length))}
          role="dialog"
          aria-label="Dead pixel test fullscreen overlay"
        >
          <div className="ca-pixel-hud" onClick={(e) => e.stopPropagation()}>
            <span>{PIXEL_COLORS[pixelIdx].name}</span>
            <span>Click screen / Space for next · Esc to exit</span>
            <Button className="compact" onClick={() => setPixelIdx(null)}>
              Exit
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
