import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import { formatBytes } from "../lib/format";
import type { HardwareSuite } from "../types";
import { BrandMark } from "../components/BrandMark";
import { Button } from "../components/Button";
import { Callout } from "../components/Callout";
import { Chip } from "../components/Chip";
import { HardwareBanner } from "../components/HardwareBanner";
import { Meter } from "../components/Meter";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };
type TabId = "cpu" | "ram" | "ssd" | "mobo";

export default function HardwareView({ notify }: Props) {
  const [suite, setSuite] = useState<HardwareSuite | null>(() => getCached("hardware-suite"));
  const [tab, setTab] = useState<TabId>("cpu");
  const [loading, setLoading] = useState(false);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const load = useCallback(
    async (force = false) => {
      setLoading(true);
      try {
        const { data, elapsedMs } = await timedFetch("hardware-suite", () => api.hardwareSuite(force));
        setSuite(data);
        setLatencyMs(elapsedMs);
      } catch (e) {
        notify(String(e));
      } finally {
        setLoading(false);
      }
    },
    [notify],
  );

  useEffect(() => {
    void load(false);
  }, [load]);

  const diskAlerts = (suite?.disks ?? []).filter(
    (d) =>
      !d.healthStatus.toLowerCase().includes("healthy") ||
      (d.temperatureC != null && d.temperatureC >= 60) ||
      (d.wearPercent != null && d.wearPercent >= 80),
  );

  return (
    <div className="view">
      <ViewHead
        title="Hardware & Specs"
        subtitle="Built-in CPU-Z, RAM SPD, CrystalDiskInfo SMART health, and Mainboard diagnostics."
      >
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(0)} ms</Chip>}
        <Button onClick={() => void load(true)} disabled={loading}>
          {loading ? "Probing..." : "Refresh specs"}
        </Button>
      </ViewHead>

      <div className="ca-subtabs" role="tablist" aria-label="Hardware sections">
        {(
          [
            ["cpu", "CPU-Z · Processor"],
            ["ram", "RAM & SPD Sticks"],
            ["ssd", "SSD & SMART Health"],
            ["mobo", "Motherboard & BIOS"],
          ] as [TabId, string][]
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

      {diskAlerts.length > 0 && (
        <Callout
          tone="danger"
          title={`${diskAlerts.length} drive health or thermal warning(s) detected`}
          action={
            <Button className="compact" variant="danger" onClick={() => setTab("ssd")}>
              Inspect SMART
            </Button>
          }
        >
          {diskAlerts.map((d) => `${d.model} (${d.healthStatus}${d.temperatureC ? `, ${d.temperatureC}°C` : ""})`).join(" · ")}
        </Callout>
      )}

      {!suite && <Panel><div className="empty">Querying hardware inventory from SMBIOS, CIM, and Storage SMART</div></Panel>}

      {suite && tab === "cpu" && (
        <>
          <HardwareBanner
            kind="cpu"
            brandHint={`${suite.cpu.vendor} ${suite.cpu.name}`}
            brandLabel={`${suite.cpu.vendor} Processor`}
            title={suite.cpu.name}
            subtitle={suite.cpu.caption || `${suite.cpu.architecture} · Socket ${suite.cpu.socket}`}
            metrics={[
              { label: "Cores / Threads", value: `${suite.cpu.physicalCores}C / ${suite.cpu.logicalThreads}T` },
              { label: "Base Clock", value: `${(suite.cpu.baseClockMhz / 1000).toFixed(2)} GHz` },
              { label: "L3 Cache", value: suite.cpu.l3CacheKb > 0 ? `${(suite.cpu.l3CacheKb / 1024).toFixed(0)} MB` : "-" },
              { label: "Socket", value: suite.cpu.socket },
            ]}
          />

          <div className="grid-cards">
            <StatCard label="Physical cores" value={suite.cpu.physicalCores} sub={`${suite.cpu.logicalThreads} logical threads`} />
            <StatCard
              label="Current clock"
              value={`${(suite.cpu.currentClockMhz / 1000).toFixed(2)} GHz`}
              sub={`Max rated ${(suite.cpu.baseClockMhz / 1000).toFixed(2)} GHz`}
            />
            <StatCard
              label="Cache hierarchy"
              value={suite.cpu.l3CacheKb > 0 ? `${(suite.cpu.l3CacheKb / 1024).toFixed(0)} MB L3` : "-"}
              sub={suite.cpu.l2CacheKb > 0 ? `${(suite.cpu.l2CacheKb / 1024).toFixed(1)} MB L2` : "L2 cache"}
            />
            <StatCard
              label="Virtualization"
              value={suite.cpu.virtualization ? "Enabled" : "Off"}
              sub={suite.cpu.voltageV ? `Core ${suite.cpu.voltageV.toFixed(2)} V` : suite.cpu.architecture}
            />
          </div>

          <Panel title="Supported instruction sets (CPUID)">
            <div className="toolbar" style={{ gap: 8 }}>
              {suite.cpu.instructions.map((flag) => (
                <Chip key={flag} tone="safe">
                  {flag}
                </Chip>
              ))}
              {!suite.cpu.instructions.length && <span className="sub">No x86 feature flags reported</span>}
            </div>
          </Panel>
        </>
      )}

      {suite && tab === "ram" && (
        <>
          <HardwareBanner
            kind="ram"
            brandHint={`${suite.ramSticks[0]?.manufacturer ?? ""} ${suite.ramSticks[0]?.partNumber ?? ""} DDR RAM`}
            brandLabel="System Memory · SPD"
            title={`${formatBytes(suite.totalRamBytes)} ${suite.ramSticks[0]?.memoryType ?? "DDR"} Memory`}
            subtitle={`${suite.ramSticks.length} of ${suite.ramSlotsTotal || suite.ramSticks.length} DIMM slots populated`}
            metrics={[
              { label: "Total Installed", value: formatBytes(suite.totalRamBytes) },
              {
                label: "Speed",
                value: suite.ramSticks[0]?.configuredMhz
                  ? `${suite.ramSticks[0].configuredMhz} MT/s`
                  : "-",
              },
              { label: "Type", value: suite.ramSticks[0]?.memoryType ?? "-" },
              { label: "Slots Used", value: `${suite.ramSticks.length}/${suite.ramSlotsTotal || suite.ramSticks.length}` },
            ]}
          />

          <div className="ca-hw-bars">
            {suite.ramSticks.map((stick, idx) => {
              const share = suite.totalRamBytes > 0 ? (stick.capacityBytes / suite.totalRamBytes) * 100 : 100;
              return (
                <div key={`${stick.slot}-${idx}`} className="ca-big-bar-card">
                  <div className="ca-big-bar-head">
                    <div style={{ display: "flex", alignItems: "center", gap: 12, minWidth: 0 }}>
                      <BrandMark hint={`${stick.manufacturer} ${stick.partNumber}`} kind="ram" size="md" />
                      <div style={{ minWidth: 0 }}>
                        <div className="ca-big-bar-title">
                          {stick.slot || `DIMM ${idx + 1}`} · {formatBytes(stick.capacityBytes)} {stick.memoryType}
                        </div>
                        <div className="sub mono" style={{ marginTop: 2 }}>
                          {stick.manufacturer} · Part {stick.partNumber} · {stick.formFactor}
                          {stick.voltageMv ? ` · ${(stick.voltageMv / 1000).toFixed(2)} V` : ""}
                        </div>
                      </div>
                    </div>
                    <div className="toolbar" style={{ gap: 6 }}>
                      <Chip tone="safe">{stick.configuredMhz || stick.speedMhz} MHz</Chip>
                      <Chip>{stick.bank || `Slot ${idx + 1}`}</Chip>
                    </div>
                  </div>
                  <Meter value={share} tone="memory" />
                </div>
              );
            })}
            {!suite.ramSticks.length && (
              <Panel>
                <div className="empty">No individual SMBIOS RAM modules reported by firmware.</div>
              </Panel>
            )}
          </div>
        </>
      )}

      {suite && tab === "ssd" && (
        <>
          <HardwareBanner
            kind="ssd"
            brandHint={suite.disks[0]?.model ?? "NVMe SSD"}
            brandLabel="CrystalDiskInfo · SMART Health"
            title={`${suite.disks.length} Physical Storage Drive${suite.disks.length === 1 ? "" : "s"}`}
            subtitle="Live SMART temperatures, SSD wear level, power-on hours, and media error counters"
            metrics={[
              {
                label: "Total Capacity",
                value: formatBytes(suite.disks.reduce((a, d) => a + d.sizeBytes, 0)),
              },
              {
                label: "Healthy Drives",
                value: `${suite.disks.filter((d) => d.healthStatus.toLowerCase().includes("healthy")).length}/${suite.disks.length}`,
              },
            ]}
          />

          <div className="ca-hw-bars">
            {suite.disks.map((d, idx) => {
              const life = d.wearPercent != null ? Math.max(0, 100 - d.wearPercent) : 100;
              const healthy = d.healthStatus.toLowerCase().includes("healthy");
              return (
                <div key={`${d.model}-${idx}`} className="ca-big-bar-card">
                  <div className="ca-big-bar-head">
                    <div style={{ display: "flex", alignItems: "center", gap: 12, minWidth: 0 }}>
                      <BrandMark hint={d.model} kind="ssd" size="md" />
                      <div style={{ minWidth: 0 }}>
                        <div className="ca-big-bar-title">
                          {d.model} · {formatBytes(d.sizeBytes)}
                        </div>
                        <div className="sub mono" style={{ marginTop: 2 }}>
                          {d.busType} · {d.mediaType} · FW {d.firmware || "-"} · SN {d.serial || "-"}
                        </div>
                      </div>
                    </div>
                    <div className="toolbar" style={{ gap: 6 }}>
                      <Chip tone={healthy ? "safe" : "danger"}>{d.healthStatus}</Chip>
                      {d.temperatureC != null && (
                        <Chip tone={d.temperatureC >= 60 ? "danger" : d.temperatureC >= 50 ? "warn" : "safe"}>
                          {d.temperatureC}°C
                        </Chip>
                      )}
                      {d.wearPercent != null && <Chip tone={life < 25 ? "danger" : "safe"}>{life}% life</Chip>}
                    </div>
                  </div>
                  <Meter value={life} tone={life < 25 ? "disk" : "cpu"} />
                  <div className="ca-smart-grid mono">
                    <span>Power-on hours: {d.powerOnHours != null ? `${d.powerOnHours.toLocaleString()} h` : "-"}</span>
                    <span>Peak temp: {d.temperatureMaxC != null ? `${d.temperatureMaxC}°C` : "-"}</span>
                    <span>Read errors: {d.readErrors ?? 0}</span>
                    <span>Write errors: {d.writeErrors ?? 0}</span>
                  </div>
                </div>
              );
            })}
            {!suite.disks.length && (
              <Panel>
                <div className="empty">No physical disks reported. Elevate as Administrator for full SMART telemetry.</div>
              </Panel>
            )}
          </div>
        </>
      )}

      {suite && tab === "mobo" && (
        <>
          <HardwareBanner
            kind="mobo"
            brandHint={`${suite.mainboard.manufacturer} ${suite.mainboard.product}`}
            brandLabel="Mainboard & Firmware"
            title={`${suite.mainboard.manufacturer} ${suite.mainboard.product}`.trim() || "System Mainboard"}
            subtitle={`BIOS ${suite.mainboard.biosVersion} · Released ${suite.mainboard.biosDate || "-"}`}
            metrics={[
              { label: "BIOS Vendor", value: suite.mainboard.biosVendor || "-" },
              { label: "SMBIOS", value: suite.mainboard.smbiosVersion || "-" },
              { label: "Version", value: suite.mainboard.version || "-" },
            ]}
          />

          <div className="grid-cards cols-2">
            <StatCard label="Manufacturer" value={suite.mainboard.manufacturer || "-"} sub={`Model ${suite.mainboard.product || "-"}`} />
            <StatCard label="BIOS version" value={suite.mainboard.biosVersion || "-"} sub={`Vendor ${suite.mainboard.biosVendor || "-"}`} />
            <StatCard label="BIOS release date" value={suite.mainboard.biosDate || "-"} sub={`SMBIOS ${suite.mainboard.smbiosVersion || "-"}`} />
            <StatCard label="Board serial" value={suite.mainboard.serial || "-"} sub={`Revision ${suite.mainboard.version || "-"}`} />
          </div>
        </>
      )}
    </div>
  );
}
