import { createContext, useContext } from "react";

export type ScreenId =
  | "overview"
  | "analytics"
  | "channels"
  | "permissions"
  | "members"
  | "moderation"
  | "cleanup"
  | "snapshots"
  | "settings";

export interface AppState {
  serverId: string;
  screen: ScreenId;
  go: (s: ScreenId) => void;
  /** naming style picked on the Channels screen, used by the matching plan */
  channelStyle: string;
  setChannelStyle: (s: string) => void;
  /** permissions screen focus */
  permChannel: string;
  setPermChannel: (id: string) => void;
}

export const AppCtx = createContext<AppState | null>(null);

export function useApp(): AppState {
  const v = useContext(AppCtx);
  if (!v) throw new Error("useApp outside AppCtx");
  return v;
}
