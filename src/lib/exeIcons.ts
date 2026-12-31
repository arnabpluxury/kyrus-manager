import { useEffect, useMemo, useState } from "react";
import { api } from "./api";

const iconCache = new Map<string, string | null>();
const inFlight = new Set<string>();

/**
 * Extracts a clean executable path from a Windows command line or service ImagePath
 * (e.g. `"C:\Program Files\App\app.exe" --flag` -> `C:\Program Files\App\app.exe`).
 */
export function extractExePath(raw?: string | null): string | null {
  if (!raw) return null;
  let s = raw.trim();
  if (!s) return null;
  if (s.startsWith('"')) {
    const end = s.indexOf('"', 1);
    if (end > 1) s = s.slice(1, end);
  } else {
    const lower = s.toLowerCase();
    const exeIdx = lower.indexOf(".exe");
    if (exeIdx >= 0) {
      s = s.slice(0, exeIdx + 4);
    } else {
      const sp = s.indexOf(" ");
      if (sp > 0) s = s.slice(0, sp);
    }
  }
  s = s.trim();
  if (s.toLowerCase().startsWith("\\systemroot\\")) {
    s = `C:\\Windows\\${s.slice("\\systemroot\\".length)}`;
  } else if (s.toLowerCase().startsWith("%systemroot%\\")) {
    s = `C:\\Windows\\${s.slice("%systemroot%\\".length)}`;
  } else if (s.toLowerCase().startsWith("system32\\")) {
    s = `C:\\Windows\\${s}`;
  }
  if (!/^[a-zA-Z]:\\/.test(s)) return null;
  return s;
}

/**
 * Fetches and caches real Windows Win32 `.exe` icons (base64 PNG data URLs) in parallel batches.
 * Cached icons return synchronously on subsequent renders with zero IPC overhead.
 */
export function useExeIcons(paths: (string | null | undefined)[]): Record<string, string> {
  const [tick, setTick] = useState(0);

  const uniquePaths = useMemo(() => {
    const set = new Set<string>();
    for (const p of paths) {
      if (p && p.length > 3) set.add(p);
    }
    return [...set];
  }, [paths]);

  const key = uniquePaths.join("|");

  useEffect(() => {
    const missing = uniquePaths.filter((p) => !iconCache.has(p) && !inFlight.has(p));
    if (!missing.length) return;
    let alive = true;
    const chunk = missing.slice(0, 120);
    for (const p of chunk) inFlight.add(p);
    api
      .exeIcons(chunk)
      .then((map) => {
        for (const p of chunk) {
          inFlight.delete(p);
          iconCache.set(p, map[p] ?? null);
        }
        if (alive) setTick((t) => t + 1);
      })
      .catch(() => {
        for (const p of chunk) {
          inFlight.delete(p);
          iconCache.set(p, null);
        }
      });
    return () => {
      alive = false;
    };
  }, [key, uniquePaths]);

  return useMemo(() => {
    const out: Record<string, string> = {};
    for (const p of uniquePaths) {
      const hit = iconCache.get(p);
      if (hit) out[p] = hit;
    }
    return out;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, tick]);
}
