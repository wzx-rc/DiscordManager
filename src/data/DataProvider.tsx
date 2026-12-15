import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import type { DataSource } from "./DataSource";

const DataCtx = createContext<DataSource | null>(null);

export function DataProvider({ source, children }: { source: DataSource; children: ReactNode }) {
  return <DataCtx.Provider value={source}>{children}</DataCtx.Provider>;
}

export function useDataSource(): DataSource {
  const ds = useContext(DataCtx);
  if (!ds) throw new Error("useDataSource must be used inside <DataProvider>");
  return ds;
}

export interface Query<T> {
  data: T | undefined;
  loading: boolean;
  error: Error | undefined;
  reload: () => void;
}

/**
 * Minimal async query hook. `live` re-runs the query whenever the source
 * pushes an update (plan approved, new log line…).
 */
export function useQuery<T>(fn: (ds: DataSource) => Promise<T>, deps: unknown[], live = false): Query<T> {
  const ds = useDataSource();
  const [data, setData] = useState<T>();
  const [error, setError] = useState<Error>();
  const [loading, setLoading] = useState(true);
  const [tick, setTick] = useState(0);
  const reload = useCallback(() => setTick((t) => t + 1), []);

  useEffect(() => {
    let alive = true;
    setLoading(true);
    fn(ds)
      .then((v) => alive && (setData(v), setError(undefined)))
      .catch((e: unknown) => alive && setError(e instanceof Error ? e : new Error(String(e))))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ds, tick, ...deps]);

  useEffect(() => (live ? ds.subscribe(reload) : undefined), [ds, live, reload]);

  return { data, loading, error, reload };
}
