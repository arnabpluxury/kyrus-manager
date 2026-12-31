import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { PerformanceSnapshot, ProcessInfo } from "../types";
import { fixtureEnabled, fixtureHistory, fixturePerf } from "./visualFixture";

export type TelemetrySample = {
  t: number;
  cpu: number;
  memory: number;
  diskRead: number;
  diskWrite: number;
  netRx: number;
  netTx: number;
};

type TelemetryTickPayload = {
  perf: PerformanceSnapshot;
  topProcesses: ProcessInfo[];
};

const HISTORY_LIMIT = 80;
const FALLBACK_POLL_MS = 1200;

type TelemetryValue = {
  perf: PerformanceSnapshot | null;
  topProcesses: ProcessInfo[];
  history: TelemetrySample[];
  lastLatencyMs: number | null;
  paused: boolean;
  setPaused: (paused: boolean) => void;
  rangeSec: 30 | 60;
  setRangeSec: (seconds: 30 | 60) => void;
};

const TelemetryContext = createContext<TelemetryValue | null>(null);

export function TelemetryProvider({ children }: { children: ReactNode }) {
  const useFixture = fixtureEnabled();
  const [perf, setPerf] = useState<PerformanceSnapshot | null>(() => (useFixture ? fixturePerf() : null));
  const [topProcesses, setTopProcesses] = useState<ProcessInfo[]>([]);
  const [history, setHistory] = useState<TelemetrySample[]>(() => (useFixture ? fixtureHistory(60) : []));
  const [lastLatencyMs, setLastLatencyMs] = useState<number | null>(null);
  const [paused, setPaused] = useState(false);
  const [rangeSec, setRangeSec] = useState<30 | 60>(60);
  const inFlight = useRef(false);
  const pushedActive = useRef(false);
  const pausedRef = useRef(paused);
  pausedRef.current = paused;

  const ingest = useCallback((snap: PerformanceSnapshot, top?: ProcessInfo[], latency?: number) => {
    setPerf(snap);
    if (top) setTopProcesses(top);
    if (latency != null) setLastLatencyMs(latency);
    if (pausedRef.current) return;
    const memory = snap.memoryTotal > 0 ? (snap.memoryUsed / snap.memoryTotal) * 100 : 0;
    const sample: TelemetrySample = {
      t: Date.now(),
      cpu: snap.cpuUsage,
      memory,
      diskRead: snap.diskReadBytesPerSec,
      diskWrite: snap.diskWriteBytesPerSec,
      netRx: snap.networkRxBytesPerSec,
      netTx: snap.networkTxBytesPerSec,
    };
    setHistory((prev) => [...prev, sample].slice(-HISTORY_LIMIT));
  }, []);

  const pollOnce = useCallback(() => {
    if (useFixture) {
      setPerf(fixturePerf());
      if (!pausedRef.current) setHistory(fixtureHistory(60));
      return;
    }
    if (inFlight.current) return;
    inFlight.current = true;
    const t0 = performance.now();
    api
      .performance()
      .then((snap) => {
        ingest(snap, undefined, Math.max(0.1, performance.now() - t0));
      })
      .catch(() => undefined)
      .finally(() => {
        inFlight.current = false;
      });
  }, [useFixture, ingest]);

  useEffect(() => {
    if (useFixture) {
      pollOnce();
      return;
    }

    // Immediate 0ms-cached snapshot pull on mount
    pollOnce();

    // Subscribe to real-time push ticks from Rust background telemetry thread
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    listen<TelemetryTickPayload>("telemetry-tick", (ev) => {
      if (cancelled) return;
      pushedActive.current = true;
      ingest(ev.payload.perf, ev.payload.topProcesses, 0.2);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => undefined);

    // Fallback polling only if push events aren't active (e.g. browser preview)
    const id = window.setInterval(() => {
      if (!pushedActive.current) pollOnce();
    }, FALLBACK_POLL_MS);

    return () => {
      cancelled = true;
      unlisten?.();
      window.clearInterval(id);
    };
  }, [pollOnce, useFixture, ingest]);

  const value = useMemo(
    () => ({ perf, topProcesses, history, lastLatencyMs, paused, setPaused, rangeSec, setRangeSec }),
    [perf, topProcesses, history, lastLatencyMs, paused, rangeSec],
  );

  return <TelemetryContext.Provider value={value}>{children}</TelemetryContext.Provider>;
}

export function useTelemetry() {
  const ctx = useContext(TelemetryContext);
  if (!ctx) throw new Error("useTelemetry must be used within TelemetryProvider");
  return ctx;
}

export function windowSamples(history: TelemetrySample[], seconds: number, paused: boolean) {
  if (!history.length) return history;
  const end = paused ? history[history.length - 1].t : Date.now();
  const cut = end - seconds * 1000;
  const rows = history.filter((sample) => sample.t >= cut);
  return rows.length ? rows : history.slice(-1);
}
