import type { DataSource } from "./DataSource";
import { MockDataSource } from "./mock/MockDataSource";

export * from "./types";
export type { DataSource } from "./DataSource";
export { DataProvider, useDataSource, useQuery } from "./DataProvider";

/**
 * The single switch between demo data and the real engine.
 * When the engine exists, add `EngineDataSource` and pick it here
 * (for example when `VITE_DATA_SOURCE=engine`).
 */
export function createDataSource(): DataSource {
  return new MockDataSource();
}
