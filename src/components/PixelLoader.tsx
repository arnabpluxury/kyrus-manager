import logoMark from "../assets/kyrus-logo.png";
import { formatBytes } from "../lib/format";

export type BusyState = {
  active: boolean;
  title: string;
  phase: string;
  detail: string;
  percent: number;
  current: number;
  total: number;
  bytesSoFar: number;
  indeterminate: boolean;
};

const EMPTY: BusyState = {
  active: false,
  title: "",
  phase: "",
  detail: "",
  percent: 0,
  current: 0,
  total: 0,
  bytesSoFar: 0,
  indeterminate: true,
};

export function idleBusy(): BusyState {
  return { ...EMPTY };
}

/**
 * ClivneDesk v5 Blurry Edge-Wave + Creamy Floating Capsule HUD.
 * Replaces generic AI progress boxes with silky atmospheric edge blur and a borderless floating pill dock.
 */
export function PixelLoader({
  state,
  onMinimize,
}: {
  state: BusyState;
  onMinimize?: () => void;
}) {
  if (!state.active) return null;

  const pct = state.indeterminate ? null : Math.min(100, Math.max(0, state.percent));

  return (
    <div className="clivne-blur-stage" role="status" aria-live="polite" aria-busy="true">
      <div className="clivne-edge-aurora" aria-hidden="true" />
      <div className="clivne-dock-pill">
        <div className="clivne-dock-emblem" aria-hidden="true">
          <img src={logoMark} alt="" draggable={false} />
        </div>

        <div className="clivne-dock-copy">
          <div className="clivne-dock-row">
            <span className="clivne-dock-title">{state.title || "Working"}</span>
            {state.bytesSoFar > 0 && (
              <span className="clivne-dock-stat mono">{formatBytes(state.bytesSoFar)}</span>
            )}
          </div>
          <div className="clivne-dock-detail" title={state.detail}>
            {state.detail || "Running native Win32 engine"}
          </div>
          <div className="clivne-dock-track" aria-hidden="true">
            <div
              className={`clivne-dock-fill${pct == null ? " indeterminate" : ""}`}
              style={pct != null ? { transform: `scaleX(${Math.max(0.03, pct / 100)})` } : undefined}
            />
          </div>
        </div>

        <div className="clivne-dock-pct mono">
          {pct != null ? `${pct.toFixed(0)}%` : "Live"}
        </div>

        {onMinimize && (
          <button
            type="button"
            className="clivne-dock-min"
            onClick={onMinimize}
            title="Minimize to top-bar activity ring"
          >
            Hide
          </button>
        )}
      </div>
    </div>
  );
}
