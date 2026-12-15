import type { ScreenId } from "../lib/app-state";

const COPY: Partial<Record<ScreenId, { title: string; lede: string; next: string[] }>> = {
  analytics: {
    title: "Analytics",
    lede: "Growth, retention, and which channels keep people around.",
    next: ["Joins and leaves per week", "Retention after 7 and 30 days", "Channel health: replies, threads, dead channels", "Export a report"],
  },
  moderation: {
    title: "Moderation",
    lede: "AutoMod, raids and phishing waves, watched while you are away.",
    next: ["AutoMod rules in plain English", "Raid and phishing alerts", "Time-outs and kicks, reviewed before they run", "Who did what, and when"],
  },
  cleanup: {
    title: "Cleanup",
    lede: "Unused roles, dead channels, long-silent members. One tool among many.",
    next: ["Roles nobody has", "Channels with no message in 90 days", "Silent members, shown with data coverage", "Kick, never ban, for inactivity"],
  },
  snapshots: {
    title: "Snapshots",
    lede: "Categories, channels, roles and permissions, saved before every change.",
    next: ["Compare two snapshots", "Restore names, permissions or a category", "What cannot come back: messages, kicked members"],
  },
  settings: {
    title: "Settings",
    lede: "Bot connection, Claude access, protected roles and limits.",
    next: ["Connect the Discord bot", "Claude access, read and write kept apart", "Protected roles: Staff, Patreon, bots", "Caps per plan, approval expiry"],
  },
};

export function PlaceholderScreen({ id }: { id: ScreenId }) {
  const c = COPY[id];
  if (!c) return null;
  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1 className="h1">{c.title}</h1>
          <p className="lede">{c.lede}</p>
        </div>
      </header>
      <div className="empty">
        <div style={{ color: "var(--text)", fontWeight: 600 }}>Coming in a later build</div>
        <ul>
          {c.next.map((n) => (
            <li key={n}>{n}</li>
          ))}
        </ul>
      </div>
    </div>
  );
}
