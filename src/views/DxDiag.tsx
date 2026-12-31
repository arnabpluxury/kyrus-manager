import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import { formatBytes } from "../lib/format";
import type { HardwareSuite } from "../types";
import { BrandMark } from "../components/BrandMark";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { HardwareBanner } from "../components/HardwareBanner";
import { Panel } from "../components/Panel";
import { StatCard } from "../components/StatCard";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function DxDiagView({ notify }: Props) {
  const [suite, setSuite] = useState<HardwareSuite | null>(() => getCached("hardware-suite"));
  const [loading, setLoading] = useState(false);

  const load = useCallback(
    async (force = false) => {
      setLoading(true);
      try {
        const { data } = await timedFetch("hardware-suite", () => api.hardwareSuite(force));
        setSuite(data);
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

  const primaryGpu =
    suite?.displays.find((d) => /nvidia|amd|radeon/i.test(d.vendor)) ?? suite?.displays[0];

  return (
    <div className="view">
      <ViewHead
        title="DxDiag"
        subtitle="DirectX Diagnostic replacement showing System, Display adapters, WDDM drivers, and Audio devices."
      >
        <Button onClick={() => void load(true)} disabled={loading}>
          {loading ? "Refreshing..." : "Refresh"}
        </Button>
        <Button onClick={() => api.runControl("dxdiag").then(notify).catch((e) => notify(String(e)))}>
          Launch classic dxdiag.exe
        </Button>
      </ViewHead>

      {suite && primaryGpu && (
        <HardwareBanner
          kind="gpu"
          brandHint={`${primaryGpu.vendor} ${primaryGpu.name}`}
          brandLabel={`${suite.directxVersion} · Display Pipeline`}
          title={primaryGpu.name}
          subtitle={`${primaryGpu.resolution}${primaryGpu.refreshHz ? ` @ ${primaryGpu.refreshHz} Hz` : ""} · Driver ${primaryGpu.driverVersion}`}
          metrics={[
            { label: "DirectX", value: suite.directxVersion },
            { label: "VRAM", value: primaryGpu.vramBytes ? formatBytes(primaryGpu.vramBytes) : "-" },
            { label: "Displays", value: String(suite.displays.length) },
            { label: "Audio", value: String(suite.soundDevices.length) },
          ]}
        />
      )}

      {suite && (
        <>
          <Panel title="System summary">
            <div className="grid-cards" style={{ marginBottom: 0 }}>
              <StatCard plain label="Operating system" value={suite.osCaption || "Windows"} sub={`Build ${suite.osBuild}`} />
              <StatCard plain label="DirectX version" value={suite.directxVersion} sub={`BIOS ${suite.mainboard.biosVersion}`} />
              <StatCard plain label="Memory" value={formatBytes(suite.totalRamBytes)} sub={`Page file ${suite.pagefileMb} MB`} />
              <StatCard plain label="Processor" value={`${suite.cpu.physicalCores}C / ${suite.cpu.logicalThreads}T`} sub={suite.cpu.name} />
            </div>
          </Panel>

          <Panel title="Display devices" extra={<Chip>{suite.displays.length} adapters</Chip>}>
            <div className="table-wrap">
              <table className="data">
                <thead>
                  <tr>
                    <th>Adapter</th>
                    <th>Vendor</th>
                    <th>VRAM</th>
                    <th>Current mode</th>
                    <th>Driver</th>
                    <th>Date</th>
                    <th>Status</th>
                  </tr>
                </thead>
                <tbody>
                  {suite.displays.map((d, i) => (
                    <tr key={`${d.name}-${i}`}>
                      <td>
                        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                          <BrandMark hint={`${d.vendor} ${d.name}`} kind="gpu" size="sm" />
                          <span style={{ fontWeight: 500 }}>{d.name}</span>
                        </div>
                      </td>
                      <td>
                        <Chip>{d.vendor}</Chip>
                      </td>
                      <td className="mono">{d.vramBytes ? formatBytes(d.vramBytes) : "-"}</td>
                      <td className="mono">
                        {d.resolution}
                        {d.refreshHz ? ` · ${d.refreshHz} Hz` : ""}
                      </td>
                      <td className="mono">{d.driverVersion || "-"}</td>
                      <td className="mono">{d.driverDate || "-"}</td>
                      <td>
                        <Chip tone={d.status.toLowerCase() === "ok" ? "safe" : "warn"}>{d.status}</Chip>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Panel>

          <Panel title="Sound & audio devices" extra={<Chip>{suite.soundDevices.length} devices</Chip>}>
            <div className="table-wrap">
              <table className="data">
                <thead>
                  <tr>
                    <th>Device</th>
                    <th>Manufacturer</th>
                    <th>Status</th>
                  </tr>
                </thead>
                <tbody>
                  {suite.soundDevices.map((s, i) => (
                    <tr key={`${s.name}-${i}`}>
                      <td>
                        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                          <BrandMark hint={`${s.manufacturer} ${s.name}`} kind="audio" size="sm" />
                          <span style={{ fontWeight: 500 }}>{s.name}</span>
                        </div>
                      </td>
                      <td>{s.manufacturer || "-"}</td>
                      <td>
                        <Chip tone={s.status.toLowerCase() === "ok" ? "safe" : "warn"}>{s.status}</Chip>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              {!suite.soundDevices.length && <div className="empty">No audio devices reported.</div>}
            </div>
          </Panel>
        </>
      )}
    </div>
  );
}
