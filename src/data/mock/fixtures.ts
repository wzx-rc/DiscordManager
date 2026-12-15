// Fictional data for the "WZX Community" server. Nothing here is real.
import type {
  Category,
  Channel,
  LogEntry,
  Member,
  PermissionMatrix,
  Plan,
  Role,
  ServerSummary,
  Suggestion,
} from "../types";

export const SERVERS: ServerSummary[] = [
  { id: "wzx", name: "WZX Community", short: "WZX", pilotedSince: "2026-11-02", owner: "Wzx" },
  { id: "labs", name: "WZX Labs", short: "LB", pilotedSince: "2026-12-01" },
  { id: "test", name: "Test server", short: "TS", pilotedSince: "2026-10-20" },
];

export const ROLES: Role[] = [
  { id: "r-admin", name: "Admin", color: "#F23F43", position: 1, members: 3 },
  { id: "r-pilot", name: "Pilot (bot)", color: "#5865F2", position: 2, members: 1, isBot: true },
  { id: "r-staff", name: "Staff", color: "#EB459E", position: 3, members: 18 },
  { id: "r-creator", name: "Creator", color: "#23A55A", position: 4, members: 310 },
  { id: "r-patreon", name: "Patreon", color: "#F0B232", position: 5, members: 920 },
  { id: "r-member", name: "Member", color: "#80848E", position: 6, members: 41206 },
];

export const CATEGORIES: Category[] = [
  { id: "c-info", name: "INFO", emoji: "📌" },
  { id: "c-general", name: "GENERAL", emoji: "💬" },
  { id: "c-gaming", name: "GAMING", emoji: "🎮" },
  { id: "c-media", name: "MEDIA", emoji: "🎬" },
  { id: "c-patreon", name: "PATREON", emoji: "⭐" },
];

const ch = (
  id: string,
  name: string,
  emoji: string,
  categoryId: string,
  extra: Partial<Channel> = {},
): Channel => ({ id, name, emoji, categoryId, kind: "text", synced: true, ...extra });

export const CHANNELS: Channel[] = [
  ch("announcements", "announcements", "📢", "c-info", { kind: "announcement", topic: "News from the team", synced: false }),
  ch("rules", "rules", "📜", "c-info", { topic: "Read before posting" }),
  ch("general", "general", "💬", "c-general", { synced: false }),
  ch("memes", "memes", "😂", "c-general", { synced: false }),
  ch("help", "help", "🛟", "c-general", { topic: "Ask anything" }),
  ch("off-topic", "off-topic", "🌀", "c-general"),
  ch("lfg", "lfg", "🎯", "c-gaming", { synced: false }),
  ch("clips", "clips", "🎬", "c-media", { synced: false }),
  ch("showcase", "showcase", "🖼️", "c-media", { topic: "Share your work" }),
  ch("patreon-lounge", "patreon-lounge", "✨", "c-patreon", { topic: "Thanks for the support" }),
];

const P = (
  view: string, send: string, mentionEveryone: string, embedLinks: string, attachFiles: string, manageMessages: string,
) => ({ view, send, mentionEveryone, embedLinks, attachFiles, manageMessages }) as PermissionMatrix["rows"][0]["perms"];

export const PERMISSIONS: Record<string, PermissionMatrix> = {
  announcements: {
    channelId: "announcements",
    rows: [
      { roleId: "everyone", roleName: "@everyone", perms: P("allow", "allow", "allow", "inherit", "inherit", "deny"), risky: ["send", "mentionEveryone"] },
      { roleId: "r-member", roleName: "Member", perms: P("inherit", "inherit", "inherit", "inherit", "inherit", "inherit"), risky: [] },
      { roleId: "r-patreon", roleName: "Patreon", perms: P("inherit", "deny", "deny", "inherit", "inherit", "inherit"), risky: [] },
      { roleId: "r-staff", roleName: "Staff", perms: P("allow", "allow", "allow", "allow", "allow", "allow"), risky: [] },
      { roleId: "r-pilot", roleName: "Pilot (bot)", perms: P("allow", "allow", "deny", "allow", "allow", "allow"), risky: [] },
    ],
  },
  general: {
    channelId: "general",
    rows: [
      { roleId: "everyone", roleName: "@everyone", perms: P("allow", "allow", "allow", "allow", "allow", "deny"), risky: ["mentionEveryone"] },
      { roleId: "r-member", roleName: "Member", perms: P("inherit", "inherit", "inherit", "inherit", "inherit", "inherit"), risky: [] },
      { roleId: "r-patreon", roleName: "Patreon", perms: P("inherit", "inherit", "inherit", "inherit", "inherit", "inherit"), risky: [] },
      { roleId: "r-staff", roleName: "Staff", perms: P("allow", "allow", "allow", "allow", "allow", "allow"), risky: [] },
      { roleId: "r-pilot", roleName: "Pilot (bot)", perms: P("allow", "allow", "deny", "allow", "allow", "allow"), risky: [] },
    ],
  },
};

export function defaultPermissions(channelId: string): PermissionMatrix {
  return {
    channelId,
    rows: [
      { roleId: "everyone", roleName: "@everyone", perms: P("allow", "allow", "inherit", "inherit", "inherit", "deny"), risky: [] },
      { roleId: "r-member", roleName: "Member", perms: P("inherit", "inherit", "inherit", "inherit", "inherit", "inherit"), risky: [] },
      { roleId: "r-patreon", roleName: "Patreon", perms: P("inherit", "inherit", "inherit", "inherit", "inherit", "inherit"), risky: [] },
      { roleId: "r-staff", roleName: "Staff", perms: P("allow", "allow", "allow", "allow", "allow", "allow"), risky: [] },
      { roleId: "r-pilot", roleName: "Pilot (bot)", perms: P("allow", "allow", "deny", "allow", "allow", "allow"), risky: [] },
    ],
  };
}

// Hand-written members shown first, then a seeded crowd behind them.
export const NAMED_MEMBERS: Member[] = [
  { id: "m1", name: "nova.k", avatarColor: "#4A3FA8", topRoleId: "r-staff", joinedAt: "2019-03-02", lastMessageAt: "2026-12-12", activity: "active", status: "protected" },
  { id: "m2", name: "free_nitro_2024", avatarColor: "#6A2A3E", topRoleId: "r-member", joinedAt: "2020-07-11", lastMessageAt: "2026-12-12", activity: "flagged", status: "flagged", flagReason: "phishing link" },
  { id: "m3", name: "pixeldrift", avatarColor: "#1E5A52", topRoleId: "r-patreon", joinedAt: "2021-05-19", lastMessageAt: "2026-12-09", activity: "active", status: "protected" },
  { id: "m4", name: "k4ito", avatarColor: "#6A2A3E", topRoleId: "r-member", joinedAt: "2018-09-30", lastMessageAt: "2026-12-12", activity: "flagged", status: "flagged", flagReason: "phishing link" },
  { id: "m5", name: "sol.aris", avatarColor: "#2A4A7A", topRoleId: "r-creator", joinedAt: "2022-01-08", lastMessageAt: "2026-12-11", activity: "active", status: "active" },
  { id: "m6", name: "gh0stline", avatarColor: "#3A3578", topRoleId: "r-member", joinedAt: "2019-11-23", lastMessageAt: "2025-02-14", activity: "quiet", status: "quiet" },
  { id: "m7", name: "marlowe", avatarColor: "#3A3578", topRoleId: "r-member", joinedAt: "2018-04-17", activity: "unseen", status: "unseen" },
  { id: "m8", name: "tessaract", avatarColor: "#3A3578", topRoleId: "r-member", joinedAt: "2023-06-02", lastMessageAt: "2025-08-21", activity: "quiet", status: "quiet" },
];

const SYL = ["ka", "zu", "mi", "ro", "vel", "nyx", "ash", "dri", "lo", "ten", "qui", "sor", "bel", "fen", "ix", "ora", "pax", "ryu", "sei", "tor"];
const SUF = ["", "_", ".", "x", "99", "zz", "_dev", "07", ".gg", "art"];

function rng(seed: number) {
  let s = seed >>> 0;
  return () => ((s = (s * 1664525 + 1013904223) >>> 0) / 2 ** 32);
}

export function generateCrowd(n: number): Member[] {
  const r = rng(42);
  const out: Member[] = [];
  const acts: Member["activity"][] = ["active", "quiet", "quiet", "unseen", "unseen", "unseen", "active"];
  const colors = ["#3A3578", "#2A4A7A", "#1E5A52", "#4A3FA8", "#5A3A78"];
  for (let i = 0; i < n; i++) {
    const name = SYL[Math.floor(r() * SYL.length)] + SYL[Math.floor(r() * SYL.length)] + SUF[Math.floor(r() * SUF.length)];
    const activity = acts[Math.floor(r() * acts.length)];
    const year = 2017 + Math.floor(r() * 9);
    const month = String(1 + Math.floor(r() * 12)).padStart(2, "0");
    const roleRoll = r();
    const topRoleId = roleRoll > 0.97 ? "r-creator" : roleRoll > 0.9 ? "r-patreon" : "r-member";
    let lastMessageAt: string | undefined;
    if (activity === "active") lastMessageAt = `2026-12-${String(1 + Math.floor(r() * 11)).padStart(2, "0")}`;
    if (activity === "quiet") lastMessageAt = `${2024 + Math.floor(r() * 2)}-${month}-15`;
    out.push({
      id: `g${i}`,
      name,
      avatarColor: colors[i % colors.length],
      topRoleId,
      joinedAt: `${year}-${month}-01`,
      lastMessageAt,
      activity,
      status: topRoleId === "r-patreon" ? "protected" : activity,
    });
  }
  return out;
}

export const INITIAL_PLANS: Plan[] = [
  {
    id: "p-everyone",
    scope: "overview",
    source: "proactive",
    eyebrow: "Waiting for your approval",
    title: "Stop @everyone pings outside Staff",
    ops: [
      { kind: "remove", text: "Mention all for @everyone in #general, #memes, #lfg, #clips" },
      { kind: "remove", text: "Send messages for @everyone in #announcements" },
      { kind: "add", text: "Snapshot of all permissions before the change" },
    ],
    footnote: "5 overrides changed. Undo from Snapshots.",
    irreversible: false,
    approveLabel: "Approve and run",
    status: "pending",
    createdAt: "2026-12-12T17:40:00Z",
  },
  {
    id: "p-format",
    scope: "channels",
    source: "request",
    request: "Give every category an icon and small caps, and lock #announcements to Staff.",
    eyebrow: "Plan from your message",
    title: "Restyle the sidebar and lock #announcements",
    ops: [
      { kind: "change", text: "Rename 5 categories and 10 channels in the {style} style" },
      { kind: "remove", text: "Remove Post and Ping everyone for @everyone in #announcements" },
      { kind: "add", text: "Snapshot first, so every name can be restored" },
    ],
    footnote: "About 2 minutes, Discord limits renames to 2 per 10 s per channel.",
    irreversible: false,
    approveLabel: "Approve and run",
    status: "pending",
    createdAt: "2026-12-12T18:05:00Z",
  },
  {
    id: "p-nitro",
    scope: "members",
    source: "proactive",
    eyebrow: "Found while you were away",
    title: "212 accounts posted the same fake Nitro link",
    detail: "All within 3 hours last night. 31 are older than 2 years, so they look stolen rather than new bots. Staff and Patreon are left out.",
    ops: [
      { kind: "remove", text: "Kick 212 accounts, no ban, they can rejoin once safe" },
      { kind: "remove", text: "Delete their 1,904 messages from the last 24 h" },
      { kind: "add", text: "AutoMod rule blocking that domain" },
    ],
    footnote: "Kicks and deleted messages cannot be undone.",
    irreversible: true,
    approveLabel: "Review and approve",
    status: "pending",
    createdAt: "2026-12-12T07:12:00Z",
  },
];

export const INITIAL_LOG: LogEntry[] = [
  { id: "l1", ok: true, text: "Created the role Event Host with 6 permissions", meta: "12 minutes ago", at: "2026-12-12T19:07:00Z" },
  { id: "l2", ok: true, text: "Moved #clips into Media and synced its permissions", meta: "40 minutes ago", at: "2026-12-12T18:39:00Z" },
  { id: "l3", ok: true, text: "Set a 10 second slowmode on #general", meta: "1 hour ago", at: "2026-12-12T18:19:00Z" },
  { id: "l4", ok: false, text: "Could not rename #off-topic: the bot role sits below it", meta: "3 hours ago, needs a role move", at: "2026-12-12T16:19:00Z" },
  { id: "l5", ok: true, text: "Wrote the weekly report and pinned it in #staff", meta: "Monday", at: "2026-12-07T09:00:00Z" },
];

export const SUGGESTIONS: Suggestion[] = [
  { id: "s1", scope: "overview", title: "Weekly report" },
  { id: "s2", scope: "overview", title: "Tidy categories" },
  { id: "s3", scope: "overview", title: "New event channel" },
  { id: "s4", scope: "channels", title: "Archive 6 channels with no message in 90 days", hint: "#off-topic-2, #voice-text, and 4 more" },
  { id: "s5", scope: "channels", title: "Sync 5 channels that drifted from their category", hint: "Their permissions no longer match the parent" },
  { id: "s6", scope: "channels", title: "Write a topic for the channels without one", hint: "Claude drafts, you review each one" },
  { id: "s7", scope: "members", title: "Give the Veteran role to members here 3+ years who still talk" },
  { id: "s8", scope: "members", title: "Show who joined this week and never wrote" },
  { id: "s9", scope: "members", title: "Merge the roles nobody has" },
  { id: "s10", scope: "permissions", title: "Find every channel where @everyone can ping everyone" },
  { id: "s11", scope: "permissions", title: "Explain why Patreon cannot post in #announcements" },
];
