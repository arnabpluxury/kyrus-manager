import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "./lib/api";
import { useBusy } from "./lib/busy";
import { formatBytes } from "./lib/format";
import { usePrefs } from "./lib/prefs";
import { useTelemetry } from "./lib/telemetry";
import type { AdminStatus, ControlAction, UpdateInfo, ViewId } from "./types";
import { ActiveJobsRing } from "./components/ActiveJobsRing";
import { Button } from "./components/Button";
import { Chip } from "./components/Chip";
import { Icon, type IconName } from "./components/Icon";
import { PrefsPanel } from "./components/PrefsPanel";
import OverviewView from "./views/Overview";
import StorageView from "./views/Storage";
import CleanupView from "./views/Cleanup";
import TreemapView from "./views/Treemap";
import ProcessesView from "./views/Processes";
import PerformanceView from "./views/Performance";
import GpuView from "./views/Gpu";
import HardwareView from "./views/Hardware";
import SensorsView from "./views/Sensors";
import DxDiagView from "./views/DxDiag";
import BenchmarksView from "./views/Benchmarks";
import HardwareToolsView from "./views/HardwareTools";
import AppsView from "./views/Apps";
import ServicesView from "./views/Services";
import StartupView from "./views/Startup";
import SchedulerView from "./views/Scheduler";
import FirewallView from "./views/Firewall";
import NetworkView from "./views/Network";
import UsersView from "./views/Users";
import ControlView from "./views/Control";
import DiskAnalyzerView from "./views/DiskAnalyzer";
import SystemToolsView from "./views/SystemTools";
import AdminConsoleView from "./views/AdminConsole";
import DiskManagerView from "./views/DiskManager";
import DevicesView from "./views/Devices";
import BloatwareView from "./views/Bloatware";
import "./App.css";

type AppWindow = {
  minimize: () => Promise<void>;
  toggleMaximize: () => Promise<void>;
  close: () => Promise<void>;
};

function getAppWindow(): AppWindow | null {
  try {
    return getCurrentWindow();
  } catch {
    return null;
  }
}

type NavEntry = { id: ViewId; label: string; group: string; icon: IconName; keywords: string };

const NAV: NavEntry[] = [
  { id: "overview", label: "Overview", group: "Home", icon: "overview", keywords: "home dashboard control center summary" },
  { id: "storage", label: "Storage", group: "Storage", icon: "storage", keywords: "disk space folders drives files" },
  { id: "treemap", label: "Disk Treemap", group: "Storage", icon: "treemap", keywords: "visual map blocks size" },
  { id: "diskAnalyzer", label: "Disk Analyzer", group: "Storage", icon: "storage", keywords: "largest files iso videos" },
  { id: "cleanup", label: "Temp & Junk", group: "Storage", icon: "cleanup", keywords: "cache dumps recycle clean" },
  { id: "apps", label: "Applications", group: "Storage", icon: "apps", keywords: "programs uninstall software" },
  { id: "processes", label: "Processes", group: "Task Manager", icon: "processes", keywords: "tasks pid kill suspend priority cpu ram" },
  { id: "performance", label: "Performance", group: "Task Manager", icon: "performance", keywords: "graphs cpu memory disk network live" },
  { id: "gpu", label: "GPU", group: "Task Manager", icon: "gpu", keywords: "graphics nvidia amd intel vram gpuz" },
  { id: "hardware", label: "Hardware & Specs", group: "Task Manager", icon: "hardware", keywords: "cpuz ram spd dimm ssd smart crystaldiskinfo motherboard bios" },
  { id: "sensors", label: "Sensors & Temps", group: "Task Manager", icon: "sensors", keywords: "hwmonitor temperature thermal voltage fan watt hotspot" },
  { id: "benchmarks", label: "Benchmarks & Stress", group: "Task Manager", icon: "benchmarks", keywords: "furmark cinebench geekbench crystaldiskmark aida64 stress test score fps" },
  { id: "dxdiag", label: "DxDiag", group: "Task Manager", icon: "dxdiag", keywords: "directx display audio sound diagnostics wddm" },
  { id: "hardwareTools", label: "Hardware Lab", group: "Task Manager", icon: "hardwareTools", keywords: "monitor hz dead pixel ufo ping jitter ports battery health" },
  { id: "services", label: "Services", group: "Task Manager", icon: "services", keywords: "daemons scm start stop restart" },
  { id: "startup", label: "Startup", group: "Task Manager", icon: "startup", keywords: "boot run registry autostart" },
  { id: "users", label: "Users", group: "Task Manager", icon: "users", keywords: "sessions accounts logon" },
  { id: "scheduler", label: "Task Scheduler", group: "System", icon: "scheduler", keywords: "cron scheduled tasks jobs" },
  { id: "firewall", label: "Firewall", group: "System", icon: "firewall", keywords: "defender rules profiles security" },
  { id: "network", label: "Network", group: "System", icon: "network", keywords: "adapters ipconfig dns wifi ethernet" },
  { id: "adminConsole", label: "Admin Console", group: "System", icon: "control", keywords: "winx power events about system" },
  { id: "diskManager", label: "Disk Management", group: "System", icon: "drive", keywords: "partitions volumes gpt mbr online offline" },
  { id: "devices", label: "Device Manager", group: "System", icon: "display", keywords: "pnp drivers hardware enable disable" },
  { id: "bloatware", label: "Bloatware Free", group: "System", icon: "cleanup", keywords: "appx oem defender telemetry remove" },
  { id: "systemTools", label: "System Tools", group: "System", icon: "control", keywords: "env variables power plans errors" },
  { id: "control", label: "Control Center", group: "System", icon: "control", keywords: "settings panel mmc launchers" },
];

type PaletteHit =
  | { kind: "view"; key: string; title: string; sub: string; view: ViewId }
  | { kind: "action"; key: string; title: string; sub: string; actionId: string };

function initialView(): ViewId {
  try {
    const q = new URLSearchParams(window.location.search).get("view");
    if (q && NAV.some((n) => n.id === q)) return q as ViewId;
    const stored = sessionStorage.getItem("kyrus.view");
    if (stored && NAV.some((n) => n.id === stored)) return stored as ViewId;
  } catch {
    /* ignore */
  }
  return "overview";
}

export default function App() {
  const [view, setView] = useState<ViewId>(initialView);
  const [admin, setAdmin] = useState<AdminStatus | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [clock, setClock] = useState(() => new Date());
  const [collapsedGroups, setCollapsedGroups] = useState<Set<string>>(() => new Set());
  const [searchQuery, setSearchQuery] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [selectedHit, setSelectedHit] = useState(0);
  const [controlActions, setControlActions] = useState<ControlAction[]>([]);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const searchWrapRef = useRef<HTMLDivElement | null>(null);
  const toastTimer = useRef<number | null>(null);

  const { perf, lastLatencyMs } = useTelemetry();
  const prefs = usePrefs();
  const busy = useBusy();
  const deferredSearch = useDeferredValue(searchQuery);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 3800);
  }, []);

  useEffect(() => {
    api.adminStatus().then(setAdmin).catch(() => undefined);
    api.controlCatalog().then(setControlActions).catch(() => undefined);
    api
      .bootView()
      .then((v) => {
        if (v && NAV.some((n) => n.id === v)) setView(v as ViewId);
      })
      .catch(() => undefined);

    // Silent GitHub Releases auto-update check 2.5s after startup
    const updTimer = window.setTimeout(() => {
      api
        .checkForUpdate()
        .then((info) => {
          setUpdateInfo(info);
          if (info.hasUpdate) {
            notify(`Kyrus Manager v${info.latestVersion} is available on GitHub`);
          }
        })
        .catch(() => undefined);
    }, 2500);
    return () => window.clearTimeout(updTimer);
  }, [notify]);

  const installUpdate = useCallback(
    async (info: UpdateInfo) => {
      if (!info.assetUrl || !info.assetName) {
        notify("No Windows installer asset found on this release");
        return;
      }
      setUpdateModalOpen(false);
      prefs.setOpen(false);
      busy.begin("update", `Downloading v${info.latestVersion}`);
      try {
        const msg = await api.installUpdate(info.assetUrl, info.assetName, info.assetSize);
        notify(msg);
      } catch (e) {
        notify(`Update failed: ${String(e)}`);
        busy.end("update");
      }
    },
    [busy, notify, prefs],
  );

  useEffect(() => {
    try {
      sessionStorage.setItem("kyrus.view", view);
    } catch {
      /* ignore */
    }
  }, [view]);

  useEffect(() => {
    const id = window.setInterval(() => setClock(new Date()), 1000);
    return () => window.clearInterval(id);
  }, []);

  // Global Ctrl+K shortcut for instant command search
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen(true);
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
      } else if (e.key === "Escape" && searchOpen) {
        setSearchOpen(false);
        searchInputRef.current?.blur();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [searchOpen]);

  // Close search dropdown on outside click
  useEffect(() => {
    if (!searchOpen) return;
    const onDown = (e: MouseEvent) => {
      if (searchWrapRef.current && !searchWrapRef.current.contains(e.target as Node)) {
        setSearchOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [searchOpen]);

  const groups = useMemo(() => {
    const map = new Map<string, NavEntry[]>();
    for (const item of NAV) {
      const list = map.get(item.group) ?? [];
      list.push(item);
      map.set(item.group, list);
    }
    return [...map.entries()];
  }, []);

  const paletteHits = useMemo<PaletteHit[]>(() => {
    const q = deferredSearch.trim().toLowerCase();
    const viewHits: PaletteHit[] = NAV.filter(
      (n) => !q || `${n.label} ${n.group} ${n.keywords}`.toLowerCase().includes(q),
    )
      .slice(0, q ? 8 : 6)
      .map((n) => ({
        kind: "view",
        key: `v:${n.id}`,
        title: n.label,
        sub: n.group,
        view: n.id,
      }));

    if (!q) return viewHits;

    const actHits: PaletteHit[] = controlActions
      .filter((a) => `${a.title} ${a.description} ${a.group}`.toLowerCase().includes(q))
      .slice(0, 6)
      .map((a) => ({
        kind: "action",
        key: `a:${a.id}`,
        title: a.title,
        sub: `${a.group} · ${a.description}`,
        actionId: a.id,
      }));

    return [...viewHits, ...actHits];
  }, [deferredSearch, controlActions]);

  useEffect(() => {
    setSelectedHit(0);
  }, [deferredSearch]);

  const activateHit = useCallback(
    (hit: PaletteHit) => {
      setSearchOpen(false);
      setSearchQuery("");
      searchInputRef.current?.blur();
      if (hit.kind === "view") {
        setView(hit.view);
      } else {
        api
          .runControl(hit.actionId)
          .then(notify)
          .catch((e) => notify(String(e)));
      }
    },
    [notify],
  );

  const toggleGroup = (group: string) => {
    setCollapsedGroups((prev) => {
      const next = new Set(prev);
      if (next.has(group)) next.delete(group);
      else next.add(group);
      return next;
    });
  };

  const win = useMemo(() => getAppWindow(), []);
  const memPct = perf && perf.memoryTotal > 0 ? (perf.memoryUsed / perf.memoryTotal) * 100 : 0;
  const clockLabel = clock.toLocaleTimeString([], { hour12: false });

  return (
    <div className="clivne-console">
      <header className="ca-topbar" data-tauri-drag-region>
        <div className="ca-brand">
          <div className="ca-brand-tile">
            <Icon name="brand" size={28} />
          </div>
          <div className="ca-brand-text">
            <span className="ca-brand-name">Kyrus Manager</span>
            <span className="ca-brand-sub">System Console</span>
          </div>
          {admin && (
            <Chip tone={admin.elevated ? "safe" : "warn"}>
              {admin.elevated ? "Admin" : "Standard"}
            </Chip>
          )}
        </div>

        <div className="ca-topbar-center">
          <div className="ca-search-wrap" ref={searchWrapRef}>
            <div className="ca-search-pill">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
                <circle cx="11" cy="11" r="7" stroke="currentColor" strokeWidth="2" />
                <path d="M20 20L16.2 16.2" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
              </svg>
              <input
                ref={searchInputRef}
                type="text"
                value={searchQuery}
                aria-label="Quick jump to any module or Windows tool"
                placeholder="Jump to storage, CPU-Z, sensors, DxDiag, or tools"
                onFocus={() => setSearchOpen(true)}
                onChange={(e) => {
                  setSearchQuery(e.target.value);
                  setSearchOpen(true);
                }}
                onKeyDown={(e) => {
                  if (e.key === "ArrowDown") {
                    e.preventDefault();
                    setSelectedHit((i) => Math.min(paletteHits.length - 1, i + 1));
                  } else if (e.key === "ArrowUp") {
                    e.preventDefault();
                    setSelectedHit((i) => Math.max(0, i - 1));
                  } else if (e.key === "Enter" && paletteHits[selectedHit]) {
                    e.preventDefault();
                    activateHit(paletteHits[selectedHit]);
                  }
                }}
              />
              <span className="ca-kbd">Ctrl K</span>
            </div>

            {searchOpen && (
              <div className="ca-palette-drop ca-modal-sheet" role="listbox" aria-label="Quick jump results">
                {paletteHits.map((hit, idx) => (
                  <button
                    key={hit.key}
                    type="button"
                    role="option"
                    aria-selected={idx === selectedHit}
                    className={`ca-palette-item${idx === selectedHit ? " is-selected" : ""}`}
                    onMouseEnter={() => setSelectedHit(idx)}
                    onClick={() => activateHit(hit)}
                  >
                    <div className="ca-palette-left">
                      <div>
                        <div className="ca-rail-row-title">{hit.title}</div>
                        <div className="ca-rail-row-sub">{hit.sub}</div>
                      </div>
                    </div>
                    <span className="ca-palette-kind">{hit.kind === "view" ? "View" : "Run"}</span>
                  </button>
                ))}
                {paletteHits.length === 0 && (
                  <div className="empty" style={{ padding: "18px 12px" }}>
                    No matching views or tools
                  </div>
                )}
              </div>
            )}
          </div>
          <ActiveJobsRing notify={notify} />
        </div>

        <div className="ca-topbar-actions">
          {updateInfo?.hasUpdate && (
            <button
              type="button"
              className="ca-update-pill"
              onClick={() => setUpdateModalOpen(true)}
              title={`Install Kyrus Manager v${updateInfo.latestVersion}`}
            >
              <Icon name="update" size={16} />
              <span>v{updateInfo.latestVersion}</span>
            </button>
          )}
          {perf && (
            <button
              type="button"
              className="ca-telemetry-pill"
              onClick={() => setView("performance")}
              title="Open Performance view"
            >
              <span>
                CPU <strong>{perf.cpuUsage.toFixed(0)}%</strong>
              </span>
              <span>
                RAM <strong>{memPct.toFixed(0)}%</strong>
              </span>
            </button>
          )}
          <Button className="compact" onClick={() => prefs.toggleTheme()}>
            {prefs.theme === "dark" ? "Cream" : "Dark"}
          </Button>
          <Button className="compact" onClick={() => prefs.setOpen(true)}>
            Preferences
          </Button>
          {!admin?.elevated && (
            <Button
              className="compact"
              variant="primary"
              onClick={() =>
                api
                  .relaunchAdmin()
                  .then(() => notify("Elevation requested"))
                  .catch((e) => notify(String(e)))
              }
            >
              Elevate
            </Button>
          )}
          <div className="win-btns">
            <button type="button" onClick={() => void win?.minimize()} aria-label="Minimize" title="Minimize">
              <Icon name="winMinus" size={16} />
            </button>
            <button
              type="button"
              onClick={() => void win?.toggleMaximize()}
              aria-label="Maximize"
              title="Maximize"
            >
              <Icon name="winMaximize" size={16} />
            </button>
            <button
              type="button"
              className="close"
              onClick={() => void win?.close()}
              aria-label="Close"
              title="Close"
            >
              <Icon name="winClose" size={16} />
            </button>
          </div>
        </div>
      </header>

      <div className={`ca-shell${prefs.sidebarCollapsed ? " is-collapsed" : ""}`}>
        <button
          type="button"
          className="ca-rail-toggle"
          onClick={() => prefs.toggleSidebar()}
          aria-label={prefs.sidebarCollapsed ? "Expand navigation rail" : "Collapse navigation rail"}
          aria-expanded={!prefs.sidebarCollapsed}
          title={prefs.sidebarCollapsed ? "Expand rail" : "Collapse rail"}
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path
              d="M15 6L9 12L15 18"
              stroke="currentColor"
              strokeWidth="2"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
        </button>

        <aside className="ca-rail" aria-label="Primary navigation">
          <nav className="nav-scroll">
            {groups.map(([group, items]) => {
              const isGroupClosed = !prefs.sidebarCollapsed && collapsedGroups.has(group);
              return (
                <div key={group} className="nav-group">
                  <button
                    type="button"
                    className="nav-group-btn"
                    onClick={() => toggleGroup(group)}
                    aria-expanded={!isGroupClosed}
                  >
                    <span>{group}</span>
                    <span>{isGroupClosed ? "+" : "-"}</span>
                  </button>
                  {!isGroupClosed &&
                    items.map((item) => {
                      const active = view === item.id;
                      return (
                        <button
                          key={item.id}
                          type="button"
                          className={`ca-nav-item${active ? " is-active" : ""}`}
                          onClick={() => setView(item.id)}
                          title={prefs.sidebarCollapsed ? item.label : undefined}
                          aria-current={active ? "page" : undefined}
                        >
                          <span className="ca-ico-bubble">
                            <Icon name={item.icon} size={18} />
                          </span>
                          <span className="ca-nav-label">{item.label}</span>
                        </button>
                      );
                    })}
                </div>
              );
            })}
          </nav>

          <div className="ca-rail-footer">
            <div className="machine-device">
              <span className="ca-ico-bubble" style={{ width: 30, height: 30 }}>
                <Icon name="display" size={16} />
              </span>
              <div className="ca-rail-footer-meta" style={{ minWidth: 0 }}>
                <div className="machine-name">{admin?.computerName || perf?.hostname || "Local PC"}</div>
                <div className="machine-sub">
                  {perf ? `${perf.osName}${perf.osVersion ? ` ${perf.osVersion}` : ""}` : "Connecting telemetry"}
                </div>
              </div>
            </div>
            <div className="machine-ver ca-rail-footer-meta">
              <span>v{updateInfo?.currentVersion ?? "0.6.0"}</span>
              <span>{lastLatencyMs != null ? `${lastLatencyMs.toFixed(1)} ms` : "live"}</span>
            </div>
          </div>
        </aside>

        <div className="workspace">
          <main className="content">
            {view === "overview" && <OverviewView onNavigate={setView} notify={notify} />}
            {view === "storage" && <StorageView notify={notify} />}
            {view === "treemap" && <TreemapView notify={notify} />}
            {view === "diskAnalyzer" && <DiskAnalyzerView notify={notify} />}
            {view === "cleanup" && <CleanupView notify={notify} />}
            {view === "processes" && <ProcessesView notify={notify} />}
            {view === "performance" && <PerformanceView onNavigate={setView} />}
            {view === "gpu" && <GpuView notify={notify} onNavigate={setView} />}
            {view === "hardware" && <HardwareView notify={notify} />}
            {view === "sensors" && <SensorsView notify={notify} />}
            {view === "benchmarks" && <BenchmarksView notify={notify} />}
            {view === "dxdiag" && <DxDiagView notify={notify} />}
            {view === "hardwareTools" && <HardwareToolsView notify={notify} />}
            {view === "apps" && <AppsView notify={notify} />}
            {view === "services" && <ServicesView notify={notify} />}
            {view === "startup" && <StartupView notify={notify} />}
            {view === "scheduler" && <SchedulerView notify={notify} />}
            {view === "firewall" && <FirewallView notify={notify} />}
            {view === "network" && <NetworkView notify={notify} />}
            {view === "users" && <UsersView notify={notify} />}
            {view === "adminConsole" && <AdminConsoleView notify={notify} onNavigate={setView} />}
            {view === "diskManager" && <DiskManagerView notify={notify} />}
            {view === "devices" && <DevicesView notify={notify} />}
            {view === "bloatware" && <BloatwareView notify={notify} />}
            {view === "systemTools" && <SystemToolsView notify={notify} />}
            {view === "control" && <ControlView notify={notify} />}
          </main>

          <footer className="statusbar">
            <Icon name="shield" size={16} />
            <span>{admin?.elevated ? "Administrator access" : "Standard access"}</span>
            <span>Native Win32 engine</span>
            {lastLatencyMs != null && <span className="mono">{lastLatencyMs.toFixed(1)} ms tick</span>}
            <span className="status-clock">{clockLabel}</span>
          </footer>
        </div>
      </div>

      <PrefsPanel
        updateInfo={updateInfo}
        onUpdateChecked={setUpdateInfo}
        onInstallUpdate={installUpdate}
        notify={notify}
      />
      {updateModalOpen && updateInfo && (
        <div className="modal-back" role="presentation" onMouseDown={() => setUpdateModalOpen(false)}>
          <div
            className="modal ca-modal-sheet"
            role="dialog"
            aria-modal="true"
            aria-labelledby="update-title"
            onMouseDown={(e) => e.stopPropagation()}
          >
            <h2 id="update-title">Update available: v{updateInfo.latestVersion}</h2>
            <p>
              Installed: v{updateInfo.currentVersion} · GitHub Release: {updateInfo.releaseName}
              {updateInfo.assetSize ? ` · ${formatBytes(updateInfo.assetSize)}` : ""}
            </p>
            {updateInfo.notes && <div className="ca-release-notes">{updateInfo.notes}</div>}
            <div className="modal-actions">
              <Button onClick={() => setUpdateModalOpen(false)}>Later</Button>
              <Button variant="primary" onClick={() => void installUpdate(updateInfo)}>
                Download & install
              </Button>
            </div>
          </div>
        </div>
      )}
      {toast && (
        <div className="toast" role="status" aria-live="polite">
          {toast}
        </div>
      )}
    </div>
  );
}
