import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { formatBytes } from "../lib/format";
import { usePrefs } from "../lib/prefs";
import type { UpdateInfo } from "../types";
import { Button } from "./Button";
import { Chip } from "./Chip";

type Props = {
  updateInfo?: UpdateInfo | null;
  onUpdateChecked?: (info: UpdateInfo) => void;
  onInstallUpdate?: (info: UpdateInfo) => void;
  notify?: (msg: string) => void;
};

export function PrefsPanel({ updateInfo, onUpdateChecked, onInstallUpdate, notify }: Props) {
  const prefs = usePrefs();
  const [checking, setChecking] = useState(false);

  useEffect(() => {
    if (!prefs.open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") prefs.setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [prefs]);

  if (!prefs.open) return null;

  const checkNow = async () => {
    if (checking) return;
    setChecking(true);
    try {
      const info = await api.checkForUpdate();
      onUpdateChecked?.(info);
      if (info.hasUpdate) {
        notify?.(`Update v${info.latestVersion} is ready to install`);
      } else {
        notify?.(`You are on the latest version (v${info.currentVersion})`);
      }
    } catch (e) {
      notify?.(`Update check failed: ${String(e)}`);
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="prefs-backdrop" onClick={() => prefs.setOpen(false)} role="presentation">
      <aside
        className="prefs-panel ca-modal-sheet"
        role="dialog"
        aria-label="Preferences"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="prefs-head">
          <h2>Preferences</h2>
          <Button className="compact" onClick={() => prefs.setOpen(false)}>
            Close
          </Button>
        </div>

        <div className="prefs-section">
          <div className="prefs-label">Appearance</div>
          <div className="prefs-row">
            <div>
              <div className="prefs-name">Surface mode</div>
              <div className="prefs-hint">Recessed matte obsidian or creamy pearl-stone</div>
            </div>
            <div className="theme-toggle" role="group" aria-label="Surface mode">
              <button
                type="button"
                className={prefs.theme === "dark" ? "on" : ""}
                onClick={() => prefs.setTheme("dark")}
              >
                Dark
              </button>
              <button
                type="button"
                className={prefs.theme === "light" ? "on" : ""}
                onClick={() => prefs.setTheme("light")}
              >
                Cream
              </button>
            </div>
          </div>

          <label className="prefs-row switch-row">
            <div>
              <div className="prefs-name">Compact rail</div>
              <div className="prefs-hint">Tighter vertical rhythm in the left navigation rail</div>
            </div>
            <input
              type="checkbox"
              checked={prefs.compactNav}
              onChange={(e) => prefs.setCompactNav(e.target.checked)}
            />
          </label>

          <label className="prefs-row switch-row">
            <div>
              <div className="prefs-name">Collapse rail to icons</div>
              <div className="prefs-hint">Switch between 268px wide rail and 76px icon rail</div>
            </div>
            <input
              type="checkbox"
              checked={prefs.sidebarCollapsed}
              onChange={(e) => prefs.setSidebarCollapsed(e.target.checked)}
            />
          </label>

          <label className="prefs-row switch-row">
            <div>
              <div className="prefs-name">Reduce motion</div>
              <div className="prefs-hint">Disable spring transitions and edge-blur animations</div>
            </div>
            <input
              type="checkbox"
              checked={prefs.reduceMotion}
              onChange={(e) => prefs.setReduceMotion(e.target.checked)}
            />
          </label>
        </div>

        <div className="prefs-section" style={{ marginTop: 22 }}>
          <div className="prefs-label">Software updates (GitHub Releases)</div>
          <div className="prefs-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 10 }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
              <div>
                <div className="prefs-name">Kyrus Manager v{updateInfo?.currentVersion ?? "0.3.0"}</div>
                <div className="prefs-hint">
                  {updateInfo
                    ? updateInfo.hasUpdate
                      ? `New release v${updateInfo.latestVersion} available${updateInfo.assetSize ? ` (${formatBytes(updateInfo.assetSize)})` : ""}`
                      : `Up to date with GitHub (v${updateInfo.latestVersion})`
                    : "Checks arnabpluxury/kyrus-manager releases"}
                </div>
              </div>
              {updateInfo?.hasUpdate ? (
                <Chip tone="safe">v{updateInfo.latestVersion}</Chip>
              ) : (
                <Chip>Current</Chip>
              )}
            </div>

            <div className="toolbar" style={{ gap: 8 }}>
              <Button className="compact" onClick={checkNow} disabled={checking}>
                {checking ? "Checking..." : "Check now"}
              </Button>
              {updateInfo?.hasUpdate && updateInfo.assetUrl && updateInfo.assetName && (
                <Button
                  className="compact"
                  variant="primary"
                  onClick={() => onInstallUpdate?.(updateInfo)}
                >
                  Download & install
                </Button>
              )}
            </div>
          </div>
        </div>

        <p className="prefs-foot">
          Changes persist locally on this PC. Updates download directly from GitHub Releases over Windows native TLS.
        </p>
      </aside>
    </div>
  );
}
