/**
 * Instant in-memory SWR view cache so switching between any of the 21 tabs
 * renders cached data in 0 ms while silently refreshing in the background.
 */

type CacheEntry<T> = {
  value: T;
  at: number;
  elapsedMs: number;
};

const store = new Map<string, CacheEntry<unknown>>();

export function getCached<T>(key: string): T | null {
  const entry = store.get(key);
  return entry ? (entry.value as T) : null;
}

export function getCachedMeta(key: string): { at: number; elapsedMs: number } | null {
  const entry = store.get(key);
  return entry ? { at: entry.at, elapsedMs: entry.elapsedMs } : null;
}

export function setCached<T>(key: string, value: T, elapsedMs = 0): T {
  store.set(key, { value, at: Date.now(), elapsedMs });
  return value;
}

export function invalidateCached(prefix?: string) {
  if (!prefix) {
    store.clear();
    return;
  }
  for (const k of store.keys()) {
    if (k.startsWith(prefix)) store.delete(k);
  }
}

export async function timedFetch<T>(
  key: string,
  fetcher: () => Promise<T>,
): Promise<{ data: T; elapsedMs: number }> {
  const t0 = performance.now();
  const data = await fetcher();
  const elapsedMs = Math.max(0.1, performance.now() - t0);
  setCached(key, data, elapsedMs);
  return { data, elapsedMs };
}
