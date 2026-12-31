import type { ReactNode } from "react";
import { CheckCircle, Info, ShieldWarning, Warning } from "@phosphor-icons/react";

type Props = {
  tone?: "warn" | "danger" | "info" | "ok";
  title: string;
  children: ReactNode;
  action?: ReactNode;
};

/**
 * Attention-catching, borderless tactile Callout card for important system warnings,
 * elevation notices, thermal alerts, and safety notes without jarring neon clutter.
 */
export function Callout({ tone = "warn", title, children, action }: Props) {
  const IconComp =
    tone === "danger"
      ? ShieldWarning
      : tone === "ok"
        ? CheckCircle
        : tone === "info"
          ? Info
          : Warning;

  return (
    <div className={`ca-callout is-${tone}`} role={tone === "danger" || tone === "warn" ? "alert" : "status"}>
      <span className="ca-callout-medallion" aria-hidden="true">
        <IconComp size={20} weight="duotone" />
      </span>
      <div className="ca-callout-body">
        <div className="ca-callout-title">{title}</div>
        <div className="ca-callout-text">{children}</div>
      </div>
      {action ? <div className="ca-callout-action">{action}</div> : null}
    </div>
  );
}
