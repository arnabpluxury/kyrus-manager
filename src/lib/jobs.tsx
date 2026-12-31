import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type { JobInfo } from "../types";

type JobsContextValue = {
  jobs: JobInfo[];
  activeJobs: JobInfo[];
  revertibleCount: number;
  pause: (id: string) => Promise<string>;
  resume: (id: string) => Promise<string>;
  cancel: (id: string) => Promise<string>;
  revert: (id: string) => Promise<string>;
  dismiss: (id: string) => Promise<void>;
  refresh: () => void;
};

const JobsContext = createContext<JobsContextValue | null>(null);

export function JobsProvider({ children }: { children: ReactNode }) {
  const [jobs, setJobs] = useState<JobInfo[]>([]);

  const refresh = useCallback(() => {
    api
      .listJobs()
      .then(setJobs)
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    refresh();
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    listen<JobInfo[]>("jobs-updated", (ev) => {
      if (!cancelled) setJobs(ev.payload);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [refresh]);

  const pause = useCallback(async (id: string) => {
    const m = await api.pauseJob(id);
    refresh();
    return m;
  }, [refresh]);

  const resume = useCallback(async (id: string) => {
    const m = await api.resumeJob(id);
    refresh();
    return m;
  }, [refresh]);

  const cancel = useCallback(async (id: string) => {
    const m = await api.cancelJob(id);
    refresh();
    return m;
  }, [refresh]);

  const revert = useCallback(async (id: string) => {
    const m = await api.revertJob(id);
    refresh();
    return m;
  }, [refresh]);

  const dismiss = useCallback(async (id: string) => {
    await api.dismissJob(id);
    refresh();
  }, [refresh]);

  const activeJobs = useMemo(
    () => jobs.filter((j) => j.status === "running" || j.status === "paused"),
    [jobs],
  );
  const revertibleCount = useMemo(
    () => jobs.filter((j) => j.canRevert).length,
    [jobs],
  );

  const value = useMemo(
    () => ({ jobs, activeJobs, revertibleCount, pause, resume, cancel, revert, dismiss, refresh }),
    [jobs, activeJobs, revertibleCount, pause, resume, cancel, revert, dismiss, refresh],
  );

  return <JobsContext.Provider value={value}>{children}</JobsContext.Provider>;
}

export function useJobs() {
  const ctx = useContext(JobsContext);
  if (!ctx) throw new Error("useJobs must be used inside JobsProvider");
  return ctx;
}
