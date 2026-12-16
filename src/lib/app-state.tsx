import { createContext, useContext } from "react";
import type { Period } from "../data";

export type SectionId = "overview" | "pilot" | "activity" | "channels" | "members" | "log" | "settings";

export interface AppState {
  serverId: string;
  period: Period;
  setPeriod: (p: Period) => void;
  /** naming style picked in Channels, used by the matching plan */
  channelStyle: string;
  setChannelStyle: (s: string) => void;
  /** channel shown in the permission table */
  permChannel: string;
  setPermChannel: (id: string) => void;
  /** scroll the dashboard to a section */
  goTo: (id: SectionId) => void;
}

export const AppCtx = createContext<AppState | null>(null);

export function useApp(): AppState {
  const v = useContext(AppCtx);
  if (!v) throw new Error("useApp outside AppCtx");
  return v;
}
