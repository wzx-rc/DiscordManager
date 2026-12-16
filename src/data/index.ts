import type { DataSource } from "./DataSource";
import { MockDataSource } from "./mock/MockDataSource";
import { LiveDataSource } from "./LiveDataSource";

export * from "./types";
export type { DataSource } from "./DataSource";
export { DataProvider, useDataSource, useQuery } from "./DataProvider";

/**
 * The single switch between demo data and the real engine.
 * When the engine exists, add `EngineDataSource` and pick it here
 * (for example when `VITE_DATA_SOURCE=engine`).
 */
export function createDataSource(): DataSource {
  // Desktop app: real engine (with demo data until a server is connected). Browser: demo only.
  if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) return new LiveDataSource();
  return new MockDataSource();
}
