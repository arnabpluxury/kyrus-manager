import { resolveHardwareBrand } from "../lib/brands";

type Props = {
  hint: string;
  kind?: "cpu" | "gpu" | "ram" | "ssd" | "mobo" | "audio" | "network" | "display" | "psu" | "generic";
  size?: "sm" | "md";
};

/**
 * Compact real brand logo chip/emblem for individual RAM DIMMs, SSDs, GPUs,
 * network adapters, audio chips, and disk rows.
 */
export function BrandMark({ hint, kind = "generic", size = "sm" }: Props) {
  const b = resolveHardwareBrand(hint, kind);
  if (!b.logo && !b.wordmarkFallback) return null;

  return (
    <span
      className={`ca-brand-mark is-${size}`}
      style={{ ["--brand-accent" as string]: b.accentHex }}
      title={b.subProduct ? `${b.brand} · ${b.subProduct}` : b.brand}
    >
      {b.logo ? (
        <img
          src={b.logo}
          alt={b.brand}
          className={`ca-brand-mark-img mode-${b.logoMode}`}
          draggable={false}
        />
      ) : (
        <span className="ca-brand-mark-text">{b.wordmarkFallback}</span>
      )}
      {b.tierTag && <span className="ca-brand-tier">{b.tierTag}</span>}
    </span>
  );
}
