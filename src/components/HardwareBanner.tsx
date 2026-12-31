import type { ReactNode } from "react";
import bannerNvidia from "../assets/banners/banner-nvidia.webp";
import bannerAmdGpu from "../assets/banners/banner-amd-gpu.webp";
import bannerIntelGpu from "../assets/banners/banner-intel-gpu.webp";
import bannerIntelCpu from "../assets/banners/banner-intel-cpu.webp";
import bannerAmdCpu from "../assets/banners/banner-amd-cpu.webp";
import bannerRam from "../assets/banners/banner-ram.webp";
import bannerSsd from "../assets/banners/banner-ssd.webp";
import bannerMobo from "../assets/banners/banner-mobo.webp";

export type HardwareKind = "cpu" | "gpu" | "ram" | "ssd" | "mobo";

export function pickBannerImage(kind: HardwareKind, brandHint = ""): string {
  const lo = brandHint.toLowerCase();
  if (kind === "gpu") {
    if (lo.includes("nvidia") || lo.includes("geforce") || lo.includes("rtx") || lo.includes("gtx")) {
      return bannerNvidia;
    }
    if (lo.includes("amd") || lo.includes("radeon") || lo.includes("rx ")) {
      return bannerAmdGpu;
    }
    return bannerIntelGpu;
  }
  if (kind === "cpu") {
    if (lo.includes("amd") || lo.includes("ryzen") || lo.includes("epyc") || lo.includes("threadripper")) {
      return bannerAmdCpu;
    }
    return bannerIntelCpu;
  }
  if (kind === "ram") return bannerRam;
  if (kind === "ssd") return bannerSsd;
  return bannerMobo;
}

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
 * Full-bleed real hardware photography banner dynamically matched to the user's detected brand,
 * framed with soft Clivne obsidian/creamy atmospheric edge scrims for guaranteed readability.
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
  const src = pickBannerImage(kind, brandHint || title);

  return (
    <section className="ca-hw-banner">
      <img className="ca-hw-banner-img" src={src} alt="" aria-hidden="true" />
      <div className="ca-hw-banner-scrim" aria-hidden="true" />
      <div className="ca-hw-banner-inner">
        <div className="ca-hw-banner-copy">
          <div className="ca-hw-brand-tag">{brandLabel}</div>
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
        {right ? <div className="ca-hw-banner-right">{right}</div> : null}
      </div>
    </section>
  );
}
