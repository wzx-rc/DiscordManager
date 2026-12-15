import { useEffect, useMemo, useState } from "react";
import { useQuery, type Scope } from "./data";
import { AppCtx, type AppState, type ScreenId } from "./lib/app-state";
import { ServerRail, Sidebar } from "./components/Shell";
import { PilotPanel } from "./components/PilotPanel";
import { OverviewScreen } from "./screens/Overview";
import { ChannelsScreen } from "./screens/Channels";
import { PermissionsScreen } from "./screens/Permissions";
import { MembersScreen } from "./screens/Members";
import { PlaceholderScreen } from "./screens/Placeholder";

const SCOPE: Record<ScreenId, Scope> = {
  overview: "overview",
  analytics: "overview",
  channels: "channels",
  permissions: "permissions",
  members: "members",
  moderation: "members",
  cleanup: "members",
  snapshots: "global",
  settings: "global",
};

function readHash(): ScreenId {
  const h = window.location.hash.replace("#/", "") as ScreenId;
  return h in SCOPE ? h : "overview";
}

export function App() {
  const servers = useQuery((ds) => ds.servers(), []);
  const [serverId, setServerId] = useState("wzx");
  const [screen, setScreen] = useState<ScreenId>(readHash);
  const [channelStyle, setChannelStyle] = useState("Small caps");
  const [permChannel, setPermChannel] = useState("announcements");

  useEffect(() => {
    const on = () => setScreen(readHash());
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, []);

  const state: AppState = useMemo(
    () => ({
      serverId,
      screen,
      go: (s) => {
        window.location.hash = `#/${s}`;
        setScreen(s);
      },
      channelStyle,
      setChannelStyle,
      permChannel,
      setPermChannel,
    }),
    [serverId, screen, channelStyle, permChannel],
  );

  const server = servers.data?.find((s) => s.id === serverId);

  return (
    <AppCtx.Provider value={state}>
      <div className="shell">
        <ServerRail servers={servers.data ?? []} current={serverId} onPick={setServerId} />
        <Sidebar server={server} />
        <main className="main" key={screen}>
          {screen === "overview" && <OverviewScreen />}
          {screen === "channels" && <ChannelsScreen />}
          {screen === "permissions" && <PermissionsScreen />}
          {screen === "members" && <MembersScreen />}
          {!["overview", "channels", "permissions", "members"].includes(screen) && <PlaceholderScreen id={screen} />}
        </main>
        <PilotPanel scope={SCOPE[screen]} />
      </div>
    </AppCtx.Provider>
  );
}
