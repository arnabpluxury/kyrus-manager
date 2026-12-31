import { useEffect, useRef, useState } from "react";
import {
  AppWindow,
  ArrowCounterClockwise,
  Broom,
  CheckCircle,
  CloudArrowDown,
  HardDrives,
  Pause,
  Play,
  Stop,
  Trash,
  X,
} from "@phosphor-icons/react";
import { formatBytes } from "../lib/format";
import { useJobs } from "../lib/jobs";
import type { JobInfo } from "../types";
import { Button } from "./Button";
import { Chip } from "./Chip";

function JobGlyph({ kind, size = 16 }: { kind: string; size?: number }) {
  switch (kind) {
    case "delete":
      return <Trash size={size} weight="duotone" />;
    case "uninstall":
      return <AppWindow size={size} weight="duotone" />;
    case "storage":
      return <HardDrives size={size} weight="duotone" />;
    case "cleanup":
    case "bloatware":
      return <Broom size={size} weight="duotone" />;
    case "update":
      return <CloudArrowDown size={size} weight="duotone" />;
    default:
      return <CheckCircle size={size} weight="duotone" />;
  }
}

export function ActiveJobsRing({ notify }: { notify: (m: string) => void }) {
  const { jobs, activeJobs, revertibleCount, pause, resume, cancel, revert, dismiss } = useJobs();
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const primary: JobInfo | undefined = activeJobs[0] ?? jobs[0];
  const hasRunning = activeJobs.length > 0;
  const pct = primary
    ? primary.indeterminate
      ? 68
      : Math.max(4, Math.min(100, primary.percent))
    : 0;

  const radius = 16;
  const circumference = 2 * Math.PI * radius;
  const offset = circumference - (pct / 100) * circumference;

  const ringColor =
    primary?.status === "paused"
      ? "var(--ca-warn)"
      : hasRunning
        ? "var(--ca-ok)"
        : revertibleCount > 0
          ? "var(--ca-link)"
          : "var(--ca-ink-muted)";

  return (
    <div className="ca-jobs-wrap" ref={wrapRef}>
      <button
        type="button"
        className={`ca-jobs-ring-btn${hasRunning ? " is-active" : ""}${open ? " is-open" : ""}`}
        onClick={() => setOpen((v) => !v)}
        aria-label="Active background tasks and undo history"
        aria-expanded={open}
        title={
          primary
            ? `${primary.title} (${primary.status})`
            : "Background tasks, uninstalls, and undo history"
        }
      >
        <svg className={`ca-ring-svg${primary?.indeterminate && hasRunning ? " is-spin" : ""}`} width="38" height="38" viewBox="0 0 38 38" aria-hidden="true">
          <circle
            cx="19"
            cy="19"
            r={radius}
            fill="none"
            stroke="var(--ca-divider-strong)"
            strokeWidth="2.5"
          />
          {(hasRunning || revertibleCount > 0) && (
            <circle
              cx="19"
              cy="19"
              r={radius}
              fill="none"
              stroke={ringColor}
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeDasharray={circumference}
              strokeDashoffset={offset}
              transform="rotate(-90 19 19)"
            />
          )}
        </svg>
        <span className="ca-ring-glyph" style={{ color: hasRunning ? ringColor : "var(--ca-ink-2)" }}>
          <JobGlyph kind={primary?.kind ?? "idle"} size={16} />
        </span>
        {(activeJobs.length > 0 || revertibleCount > 0) && (
          <span className="ca-ring-badge mono">
            {activeJobs.length > 0 ? activeJobs.length : revertibleCount}
          </span>
        )}
      </button>

      {open && (
        <div className="ca-jobs-popover ca-modal-sheet" role="dialog" aria-label="Background operations">
          <div className="ca-jobs-pop-head">
            <div>
              <div className="ca-jobs-pop-title">Background operations</div>
              <div className="ca-jobs-pop-sub">
                {activeJobs.length > 0
                  ? `${activeJobs.length} active · switch views freely`
                  : jobs.length > 0
                    ? `${jobs.length} recent operation(s)`
                    : "No operations running"}
              </div>
            </div>
            <Chip tone={hasRunning ? "safe" : "neutral"}>
              {hasRunning ? "Active" : "Idle"}
            </Chip>
          </div>

          <div className="ca-jobs-list">
            {jobs.map((j) => (
              <div key={j.id} className="ca-job-item">
                <div className="ca-job-top">
                  <span className="ca-job-ico">
                    <JobGlyph kind={j.kind} size={17} />
                  </span>
                  <div className="ca-job-meta">
                    <div className="ca-job-title">{j.title}</div>
                    <div className="ca-job-detail" title={j.detail}>
                      {j.detail}
                    </div>
                  </div>
                  <Chip
                    tone={
                      j.status === "running" || j.status === "completed"
                        ? "safe"
                        : j.status === "paused"
                          ? "warn"
                          : j.status === "failed" || j.status === "cancelled"
                            ? "danger"
                            : "neutral"
                    }
                  >
                    {j.status === "running"
                      ? j.indeterminate
                        ? "Live"
                        : `${j.percent.toFixed(0)}%`
                      : j.status}
                  </Chip>
                </div>

                {(j.status === "running" || j.status === "paused") && (
                  <div className="ca-job-track" aria-hidden="true">
                    <div
                      className={`ca-job-fill${j.indeterminate ? " indeterminate" : ""}`}
                      style={
                        !j.indeterminate
                          ? { transform: `scaleX(${Math.max(0.03, j.percent / 100)})` }
                          : undefined
                      }
                    />
                  </div>
                )}

                <div className="ca-job-foot">
                  <span className="mono" style={{ fontSize: 11.5, color: "var(--ca-ink-muted)" }}>
                    {j.bytes > 0 ? `${formatBytes(j.bytes)} · ` : ""}
                    {j.elapsedMs > 0 ? `${(j.elapsedMs / 1000).toFixed(1)}s` : "now"}
                  </span>

                  <div className="ca-job-actions">
                    {j.status === "running" && j.canPause && (
                      <Button
                        className="compact"
                        onClick={() => pause(j.id).then(notify).catch((e) => notify(String(e)))}
                      >
                        <Pause size={13} weight="fill" />
                        Pause
                      </Button>
                    )}
                    {j.status === "paused" && (
                      <Button
                        className="compact"
                        variant="primary"
                        onClick={() => resume(j.id).then(notify).catch((e) => notify(String(e)))}
                      >
                        <Play size={13} weight="fill" />
                        Resume
                      </Button>
                    )}
                    {(j.status === "running" || j.status === "paused") && j.canCancel && (
                      <Button
                        className="compact"
                        variant="danger"
                        onClick={() => cancel(j.id).then(notify).catch((e) => notify(String(e)))}
                      >
                        <Stop size={13} weight="fill" />
                        Stop
                      </Button>
                    )}
                    {j.canRevert && (
                      <Button
                        className="compact"
                        variant="primary"
                        onClick={() => revert(j.id).then(notify).catch((e) => notify(String(e)))}
                      >
                        <ArrowCounterClockwise size={13} weight="bold" />
                        Revert
                      </Button>
                    )}
                    {j.status !== "running" && j.status !== "paused" && (
                      <button
                        type="button"
                        className="ca-job-dismiss"
                        onClick={() => void dismiss(j.id)}
                        aria-label="Dismiss operation"
                        title="Dismiss"
                      >
                        <X size={14} weight="bold" />
                      </button>
                    )}
                  </div>
                </div>
              </div>
            ))}

            {jobs.length === 0 && (
              <div className="empty" style={{ padding: "24px 12px" }}>
                Deletes, uninstalls, scans, and downloads appear here with Pause, Stop, and Undo controls.
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
