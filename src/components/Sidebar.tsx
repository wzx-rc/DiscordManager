import { useEffect, useState } from "react";
import { useQuery, type ServerSummary } from "../data";
import { useApp, type SectionId } from "../lib/app-state";
import { Icon, type IconName } from "./Icon";

const NAV: { id: SectionId; label: string; icon: IconName }[] = [
  { id: "overview", label: "Overview", icon: "grid" },
  { id: "pilot", label: "Pilot", icon: "pulse" },
  { id: "activity", label: "Activity", icon: "chart" },
  { id: "channels", label: "Channels", icon: "hash" },
  { id: "members", label: "Members & roles", icon: "users" },
  { id: "log", label: "Flight log", icon: "clock" },
  { id: "settings", label: "Settings", icon: "gear" },
];

export function Logo() {
  return (
    <svg width="28" height="28" viewBox="0 0 1024 1024" aria-hidden="true">
      <rect x="32" y="32" width="960" height="960" rx="224" fill="#5865F2" />
      <path transform="translate(80 -80) translate(512 512) scale(0.86) translate(-512 -512) rotate(45 512 512) translate(0 24)" d="M512 214 L746 790 L512 672 L278 790 Z" fill="#FFFFFF" stroke="#FFFFFF" strokeWidth="44" strokeLinejoin="round" />
    </svg>
  );
}

export function Sidebar({ server, current }: { server?: ServerSummary; current: SectionId }) {
  const { serverId, goTo } = useApp();
  const engine = useQuery((ds) => ds.engine(), [], true);
  const plans = useQuery((ds) => ds.plans(serverId), [serverId], true);
  void engine;
  const waiting = plans.data?.filter((p) => p.status === "pending").length ?? 0;
  const demo = engine.data?.mode === "mock";
  const [version, setVersion] = useState("");
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    void import("@tauri-apps/api/app").then((m) => m.getVersion()).then(setVersion, () => undefined);
  }, []);

  return (
    <aside className="side">
      <div className="brand">
        <Logo />
        <div className="col" style={{ gap: 2 }}>
          <span className="brand-name">DISCORD PILOT</span>
          <span className="mu xs">{server?.name ?? "…"}</span>
        </div>
      </div>
      <nav className="nav" aria-label="Sections">
        {NAV.filter((n) => n.id !== "settings" || engine.data?.desktop).map((n) => (
          <button key={n.id} aria-current={current === n.id} onClick={() => goTo(n.id)}>
            <Icon name={n.icon} size={18} width={1.8} />
            {n.label}
            {n.id === "pilot" && waiting > 0 && (
              <span className="count" aria-label={`${waiting} plans waiting`}>
                {waiting}
              </span>
            )}
          </button>
        ))}
      </nav>
      <div className="side-card">
        <span className="eb">{demo ? "Demo data" : engine.data?.syncing ? "Syncing" : "Connected"}</span>
        <span className="mu small" style={{ lineHeight: 1.45 }}>
          {demo
            ? "No server connected yet. Numbers are samples, not your server's data."
            : engine.data?.syncing
              ? "Reading the message history. Numbers fill in as it goes."
              : `Live data from ${engine.data?.guildName ?? "your server"}.`}
        </span>
        {version && <span className="mu xs">Version {version}, updates itself at launch</span>}
      </div>
    </aside>
  );
}
