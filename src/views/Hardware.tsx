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
            brandLabel={`${suite.cpu.vendor} Processor · CPU-Z Silicon`}
            title={suite.cpu.name}
            subtitle={
              suite.cpuSilicon
                ? `${suite.cpuSilicon.codename} · ${suite.cpuSilicon.processNm} · Socket ${suite.cpu.socket} · Microcode ${suite.cpuSilicon.microcode}`
                : suite.cpu.caption || `${suite.cpu.architecture} · Socket ${suite.cpu.socket}`
            }
            metrics={[
              { label: "Cores / Threads", value: `${suite.cpu.physicalCores}C / ${suite.cpu.logicalThreads}T` },
              { label: "Code Name", value: suite.cpuSilicon?.codename ?? suite.cpu.architecture },
              {
                label: "Process / TDP",
                value: suite.cpuSilicon
                  ? `${suite.cpuSilicon.processNm}${suite.cpuSilicon.maxTdpW ? ` · ${suite.cpuSilicon.maxTdpW}W` : ""}`
                  : "-",
              },
              { label: "Multiplier", value: suite.cpuSilicon?.multiplier ?? `${(suite.cpu.baseClockMhz / 1000).toFixed(2)} GHz` },
            ]}
          />

          <div className="grid-cards">
            <StatCard
              label="Core Speed & Multiplier"
              value={`${(suite.cpu.currentClockMhz / 1000).toFixed(2)} GHz`}
              sub={
                suite.cpuSilicon
                  ? `${suite.cpuSilicon.multiplier} · Bus ${suite.cpuSilicon.busSpeedMhz.toFixed(1)} MHz`
                  : `Max rated ${(suite.cpu.baseClockMhz / 1000).toFixed(2)} GHz`
              }
            />
            <StatCard
              label="Silicon & Process"
              value={suite.cpuSilicon ? `${suite.cpuSilicon.codename}` : suite.cpu.architecture}
              sub={
                suite.cpuSilicon
                  ? `${suite.cpuSilicon.processNm}${suite.cpuSilicon.maxTdpW ? ` · Max TDP ${suite.cpuSilicon.maxTdpW} W` : ""}`
                  : suite.cpu.socket
              }
            />
            <StatCard
              label="CPUID Stepping"
              value={
                suite.cpuSilicon
                  ? `Fam ${suite.cpuSilicon.family} · Mod ${suite.cpuSilicon.extModel.toString(16).toUpperCase()}h`
                  : `${suite.cpu.physicalCores}C / ${suite.cpu.logicalThreads}T`
              }
              sub={
                suite.cpuSilicon
                  ? `Step ${suite.cpuSilicon.stepping} · Microcode ${suite.cpuSilicon.microcode}`
                  : suite.cpu.caption
              }
            />
            <StatCard
              label="Voltage & Virtualization"
              value={suite.cpu.voltageV ? `${suite.cpu.voltageV.toFixed(3)} V` : suite.cpu.virtualization ? "VT-x / SVM On" : "Standard"}
              sub={`Virtualization ${suite.cpu.virtualization ? "Enabled" : "Disabled"} · ${suite.cpu.socket}`}
            />
          </div>

          <div className="split">
            <Panel title="Processor Identity (CPU-Z)" extra={<Chip>{suite.cpu.vendor}</Chip>}>
              <div className="ca-spec-grid">
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Specification</span>
                  <span className="ca-spec-v mono">{suite.cpu.name}</span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Code Name</span>
                  <span className="ca-spec-v">{suite.cpuSilicon?.codename ?? "-"}</span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Package / Socket</span>
                  <span className="ca-spec-v">{suite.cpu.socket}</span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Technology</span>
                  <span className="ca-spec-v">{suite.cpuSilicon?.processNm ?? "-"}</span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Max TDP</span>
                  <span className="ca-spec-v mono">{suite.cpuSilicon?.maxTdpW ? `${suite.cpuSilicon.maxTdpW}.0 W` : "-"}</span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">CPU Microcode</span>
                  <span className="ca-spec-v mono">{suite.cpuSilicon?.microcode ?? "-"}</span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Family / Ext. Family</span>
                  <span className="ca-spec-v mono">
                    {suite.cpuSilicon ? `${suite.cpuSilicon.family} / ${suite.cpuSilicon.extFamily}` : "-"}
                  </span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Model / Ext. Model / Step</span>
                  <span className="ca-spec-v mono">
                    {suite.cpuSilicon
                      ? `${suite.cpuSilicon.model.toString(16).toUpperCase()} / ${suite.cpuSilicon.extModel.toString(16).toUpperCase()} / ${suite.cpuSilicon.stepping}`
                      : "-"}
                  </span>
                </div>
              </div>
            </Panel>

            <Panel title="Cache Hierarchy (CPUID Leaf 0x04)" extra={<Chip tone="safe">Live Hardware</Chip>}>
              <div className="ca-spec-grid cols-1">
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">L1 Data Cache</span>
                  <span className="ca-spec-v mono">{suite.cpuSilicon?.l1DataDesc ?? "-"}</span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">L1 Instruction Cache</span>
                  <span className="ca-spec-v mono">{suite.cpuSilicon?.l1InstDesc ?? "-"}</span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Level 2 Cache</span>
                  <span className="ca-spec-v mono">
                    {suite.cpuSilicon?.l2Desc ?? (suite.cpu.l2CacheKb > 0 ? `${suite.cpu.l2CacheKb} KB` : "-")}
                  </span>
                </div>
                <div className="ca-spec-cell">
                  <span className="ca-spec-k">Level 3 Cache</span>
                  <span className="ca-spec-v mono">
                    {suite.cpuSilicon?.l3Desc ?? (suite.cpu.l3CacheKb > 0 ? `${(suite.cpu.l3CacheKb / 1024).toFixed(0)} MB` : "-")}
                  </span>
                </div>
              </div>
            </Panel>
          </div>

          <Panel
            title="Supported Instruction Sets (CPUID)"
            extra={
              <Chip tone="safe">
                {(suite.cpuSilicon?.allInstructions?.length ?? suite.cpu.instructions.length)} flags
              </Chip>
            }
          >
            <div className="toolbar" style={{ gap: 7, flexWrap: "wrap" }}>
              {(suite.cpuSilicon?.allInstructions?.length ? suite.cpuSilicon.allInstructions : suite.cpu.instructions).map(
                (flag) => (
                  <Chip key={flag} tone="safe">
                    {flag}
                  </Chip>
                ),
              )}
              {!suite.cpu.instructions.length && !suite.cpuSilicon?.allInstructions?.length && (
                <span className="sub">No x86 feature flags reported</span>
              )}
            </div>
          </Panel>
        </>
      )}

      {suite && tab === "ram" && (
        <>
          <HardwareBanner
            kind="ram"
            brandHint={`${suite.ramSticks[0]?.manufacturer ?? ""} ${suite.ramSticks[0]?.partNumber ?? ""} DDR RAM`}
            brandLabel="System Memory · CPU-Z SPD"
            title={`${formatBytes(suite.totalRamBytes)} ${suite.ramSticks[0]?.memoryType ?? "DDR"} Memory`}
            subtitle={`${suite.ramChannelMode || "Auto Channel"} · ${suite.ramSticks.length} of ${suite.ramSlotsTotal || suite.ramSticks.length} DIMM slots populated`}
            metrics={[
              { label: "Total Installed", value: formatBytes(suite.totalRamBytes) },
              { label: "Channel Mode", value: suite.ramChannelMode || "-" },
              {
                label: "DRAM / Effective",
                value: suite.ramSticks[0]?.configuredMhz
                  ? `${Math.round(suite.ramSticks[0].configuredMhz / 2)} MHz · ${suite.ramSticks[0].configuredMhz} MT/s`
                  : "-",
              },
              { label: "Slots Used", value: `${suite.ramSticks.length}/${suite.ramSlotsTotal || suite.ramSticks.length}` },
            ]}
          />

          <div className="ca-hw-bars">
            {suite.ramSticks.map((stick, idx) => {
              const share = suite.totalRamBytes > 0 ? (stick.capacityBytes / suite.totalRamBytes) * 100 : 100;
              const bwClass = stick.configuredMhz
                ? `${stick.memoryType.replace("DDR", "PC")}-${Math.round(stick.configuredMhz * 8)}`
                : "";
              return (
                <div key={`${stick.slot}-${idx}`} className="ca-big-bar-card">
                  <div className="ca-big-bar-head">
                    <div style={{ display: "flex", alignItems: "center", gap: 12, minWidth: 0 }}>
                      <BrandMark hint={`${stick.manufacturer} ${stick.partNumber}`} kind="ram" size="md" />
                      <div style={{ minWidth: 0 }}>
                        <div className="ca-big-bar-title">
                          {stick.slot || `DIMM ${idx + 1}`} · {formatBytes(stick.capacityBytes)} {stick.memoryType} ({stick.formFactor})
                        </div>
                        <div className="sub mono" style={{ marginTop: 2 }}>
                          {stick.manufacturer} · Part {stick.partNumber}
                          {stick.serialNumber && stick.serialNumber !== "-" ? ` · SN ${stick.serialNumber}` : ""}
                          {bwClass ? ` · ${bwClass}` : ""}
                          {stick.voltageMv ? ` · ${(stick.voltageMv / 1000).toFixed(2)} V` : ""}
                        </div>
                      </div>
                    </div>
                    <div className="toolbar" style={{ gap: 6 }}>
                      <Chip tone="safe">{stick.configuredMhz || stick.speedMhz} MT/s</Chip>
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
            <StatCard label="BIOS date & Microcode" value={suite.mainboard.biosDate || "-"} sub={`CPU Microcode ${suite.cpuSilicon?.microcode ?? "-"} · SMBIOS ${suite.mainboard.smbiosVersion || "-"}`} />
            <StatCard label="PCIe Graphic Interface" value={suite.gpuz?.pcieInterface || "-"} sub={`Board SN ${suite.mainboard.serial || "-"} · Rev ${suite.mainboard.version || "-"}`} />
          </div>
        </>
      )}
    </div>
  );
}
