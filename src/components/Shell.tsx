import { useQuery, type ServerSummary } from "../data";
import { useApp, type ScreenId } from "../lib/app-state";
import { Icon, type IconName } from "./Icon";

const NAV: { id: ScreenId; label: string; icon: IconName }[] = [
  { id: "overview", label: "Overview", icon: "pulse" },
  { id: "analytics", label: "Analytics", icon: "chart" },
  { id: "channels", label: "Channels", icon: "hash" },
  { id: "permissions", label: "Permissions", icon: "lock" },
  { id: "members", label: "Members & roles", icon: "users" },
  { id: "moderation", label: "Moderation", icon: "shield" },
  { id: "cleanup", label: "Cleanup", icon: "trash" },
  { id: "snapshots", label: "Snapshots", icon: "restore" },
  { id: "settings", label: "Settings", icon: "gear" },
];

export function ServerRail({ servers, current, onPick }: { servers: ServerSummary[]; current: string; onPick: (id: string) => void }) {
  const { go } = useApp();
  return (
    <nav className="rail" aria-label="Servers">
      <button className="rail-home" aria-label="Discord Pilot home" onClick={() => go("overview")}>
        <Icon name="pulse" size={17} stroke="#0F0D22" width={2.4} />
      </button>
      <div className="rail-sep" />
      {servers.map((s) => (
        <div className="rail-item" key={s.id}>
          {s.id === current && <span className="rail-pill" />}
          <button className="rail-btn" aria-label={s.name} title={s.name} aria-current={s.id === current} onClick={() => onPick(s.id)}>
            {s.short}
          </button>
        </div>
      ))}
      <button className="rail-add" aria-label="Connect a server" title="Connect a server">
        +
      </button>
    </nav>
  );
}

export function Sidebar({ server }: { server?: ServerSummary }) {
  const { screen, go } = useApp();
  const engine = useQuery((ds) => ds.engine(), []);
  const plans = useQuery((ds) => ds.plans(server?.id ?? ""), [server?.id], true);
  const pendingByScreen = (id: ScreenId) => plans.data?.filter((p) => p.status === "pending" && p.scope === id).length ?? 0;
  const demo = engine.data?.mode === "mock";
  const since = server ? new Date(server.pilotedSince).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : "";

  return (
    <nav className="side" aria-label="Sections">
      <div className="side-head">
        <div className="side-title">{server?.name ?? "…"}</div>
        <div className="side-sub">Piloted by Claude since {since}</div>
      </div>
      {NAV.map((n) => {
        const pending = pendingByScreen(n.id);
        return (
          <button key={n.id} className="side-link" aria-current={screen === n.id ? "page" : undefined} onClick={() => go(n.id)}>
            <Icon name={n.icon} size={15} />
            <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{n.label}</span>
            {pending > 0 && (
              <span className="count num" aria-label={`${pending} plan waiting`}>
                {pending}
              </span>
            )}
          </button>
        );
      })}
      <div className="side-foot">
        <span className="dot" style={{ background: demo ? "var(--warn)" : "var(--good)" }} />
        {demo ? "Demo data, no bot yet" : "Claude is piloting"}
      </div>
    </nav>
  );
}
