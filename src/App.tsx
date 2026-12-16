import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery, type Period } from "./data";
import { AppCtx, type AppState, type SectionId } from "./lib/app-state";
import { Sidebar } from "./components/Sidebar";
import { Header, Kpis } from "./sections/Overview";
import { PilotSection } from "./sections/Pilot";
import { ActivitySection } from "./sections/Activity";
import { ChannelsSection } from "./sections/Channels";
import { MembersSection } from "./sections/Members";
import { LogSection } from "./sections/Log";
import { Updater } from "./components/Updater";
import { ConnectPanel } from "./sections/Connect";
import { SettingsSection } from "./sections/Settings";

export const SECTIONS: SectionId[] = ["overview", "pilot", "activity", "channels", "members", "log", "settings"];

export function App() {
  const servers = useQuery((ds) => ds.servers(), [], true);
  const engine = useQuery((ds) => ds.engine(), [], true);
  const server = servers.data?.[0];
  const serverId = server?.id ?? "wzx";
  const [period, setPeriod] = useState<Period>(30);
  const [channelStyle, setChannelStyle] = useState("Icon");
  const [permChannel, setPermChannel] = useState("announcements");
  const [current, setCurrent] = useState<SectionId>("overview");
  const mainRef = useRef<HTMLElement>(null);

  // Scroll spy: the section whose top passed the upper third of the view is current.
  useEffect(() => {
    const main = mainRef.current;
    if (!main) return;
    const on = () => {
      const limit = main.getBoundingClientRect().top + main.clientHeight / 3;
      let cur: SectionId = "overview";
      for (const id of SECTIONS) {
        const el = document.getElementById(id);
        if (el && el.getBoundingClientRect().top <= limit) cur = id;
      }
      if (main.scrollTop + main.clientHeight >= main.scrollHeight - 4) cur = SECTIONS[SECTIONS.length - 1];
      setCurrent(cur);
    };
    main.addEventListener("scroll", on, { passive: true });
    return () => main.removeEventListener("scroll", on);
  }, []);

  const state: AppState = useMemo(
    () => ({
      serverId,
      period,
      setPeriod,
      channelStyle,
      setChannelStyle,
      permChannel,
      setPermChannel,
      goTo: (id) => document.getElementById(id)?.scrollIntoView({ block: "start" }),
    }),
    [serverId, period, channelStyle, permChannel],
  );

  const dataKey = engine.data?.mode === "engine" ? `live-${engine.data.guildId}` : "demo";

  return (
    <AppCtx.Provider value={state}>
      <div className="shell">
        <Sidebar server={server} current={current} />
        <main className="main" ref={mainRef}>
          <div className="page" key={dataKey}>
            <ConnectPanel />
            <Header server={server} />
            <Kpis />
            <PilotSection />
            <ActivitySection />
            <ChannelsSection />
            <MembersSection />
            <LogSection />
            <SettingsSection />
          </div>
        </main>
      </div>
      <Updater />
    </AppCtx.Provider>
  );
}
