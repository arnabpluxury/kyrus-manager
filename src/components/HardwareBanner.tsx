import type { ReactNode } from "react";
import { resolveHardwareBrand } from "../lib/brands";

export type HardwareKind = "cpu" | "gpu" | "ram" | "ssd" | "mobo";

type Props = {
  kind: HardwareKind;
  brandHint?: string;
  brandLabel: string;
  title: string;
  subtitle?: string;
  metrics?: { label: string; value: string }[];
  right?: ReactNode;
};

/**
 * Official dark-engineered brand logo banner (NO photographs).
 * Dynamically resolves the installed vendor + sub-product logo (e.g., GeForce RTX vs GTX,
 * Intel Core i7 vs Core Ultra vs Arc, AMD Ryzen vs Radeon RX, ASUS ROG vs MSI vs Gigabyte,
 * Samsung / WD_BLACK / Crucial / G.SKILL / Corsair / Kingston) on a sleek matte architectural backdrop.
 */
export function HardwareBanner({
  kind,
  brandHint,
  brandLabel,
  title,
  subtitle,
  metrics,
  right,
}: Props) {
  const resolved = resolveHardwareBrand(brandHint || title, kind);

  return (
    <section
      className="ca-hw-banner"
      style={{ ["--brand-accent" as string]: resolved.accentHex }}
    >
      <div className="ca-hw-banner-stage" aria-hidden="true">
        <div className="ca-hw-banner-glow" />
        <div className="ca-hw-banner-grid" />
        {resolved.secondaryLogo && (
          <img
            src={resolved.secondaryLogo}
            alt=""
            className={`ca-hw-banner-watermark mode-${resolved.secondaryMode ?? "mono"}`}
            draggable={false}
          />
        )}
      </div>

      <div className="ca-hw-banner-inner">
        <div className="ca-hw-banner-copy">
          <div className="ca-hw-brand-row">
            <span className="ca-hw-brand-tag">{brandLabel}</span>
            {resolved.subProduct && (
              <span className="ca-hw-subprod-pill">{resolved.subProduct}</span>
            )}
          </div>
          <h2 className="ca-hw-banner-title">{title}</h2>
          {subtitle ? <div className="ca-hw-banner-sub">{subtitle}</div> : null}
          {metrics && metrics.length > 0 && (
            <div className="ca-hw-banner-metrics">
              {metrics.map((m) => (
                <div key={m.label} className="ca-hw-metric-pill">
                  <span className="ca-hw-metric-lbl">{m.label}</span>
                  <span className="ca-hw-metric-val mono">{m.value}</span>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="ca-hw-banner-brandbox">
          {resolved.logo ? (
            <img
              src={resolved.logo}
              alt={resolved.brand}
              className={`ca-hw-banner-logo mode-${resolved.logoMode}`}
              draggable={false}
            />
          ) : (
            <span className="ca-hw-banner-wordmark">
              {resolved.wordmarkFallback ?? resolved.brand}
            </span>
          )}
          {resolved.tierTag && (
            <span className="ca-hw-banner-tier">{resolved.tierTag}</span>
          )}
          {right ? <div className="ca-hw-banner-right">{right}</div> : null}
        </div>
      </div>
    </section>
  );
}
