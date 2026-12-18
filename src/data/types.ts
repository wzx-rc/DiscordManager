// Domain types shared by every data source (mock today, real engine later).
// Keep these close to what the engine's MCP tools will return, so the UI does
// not change when the mock is swapped out.

export type Period = 7 | 30 | 90;

export interface ServerSummary {
  id: string;
  name: string;
  short: string; // 2–3 letters for the server rail
  pilotedSince: string; // ISO date
  /** display name of the person who connected the server */
  owner?: string;
}

export type Tone = "good" | "neutral" | "warn" | "bad";

export interface Kpi {
  id: string;
  label: string;
  value: number;
  delta: string;
  tone: Tone;
}

export interface Overview {
  headline: string; // written by Claude
  summary: string;
  kpis: Kpi[];
  /** 7 rows (Mon..Sun) × 24 hours, message counts */
  heatmap: number[][];
  /** messages per day, oldest first */
  daily: { date: string; messages: number }[];
  topChannels: { id: string; name: string; messages: number }[];
}

export type ChannelKind = "text" | "voice" | "announcement" | "forum";

export interface Channel {
  id: string;
  name: string;
  emoji: string;
  kind: ChannelKind;
  categoryId: string;
  topic?: string;
  lastMessageAt?: string;
  synced: boolean; // permissions match the parent category
}

export interface Category {
  id: string;
  name: string;
  emoji: string;
}

export interface ChannelTree {
  categories: Category[];
  channels: Channel[];
}

export type PermKey = "view" | "send" | "mentionEveryone" | "embedLinks" | "attachFiles" | "manageMessages";
export type PermState = "allow" | "deny" | "inherit";

export interface PermRow {
  roleId: string;
  roleName: string;
  perms: Record<PermKey, PermState>;
  /** perms that are allowed but considered risky for this role */
  risky: PermKey[];
}

export interface PermissionMatrix {
  channelId: string;
  rows: PermRow[];
}

export interface Role {
  id: string;
  name: string;
  color: string;
  position: number; // 1 = top
  members: number;
  isBot?: boolean;
}

export type Activity = "active" | "quiet" | "unseen" | "flagged";
export type MemberStatus = "active" | "quiet" | "unseen" | "flagged" | "protected";

export interface Member {
  id: string;
  name: string;
  avatarColor: string;
  topRoleId: string;
  joinedAt: string;
  lastMessageAt?: string;
  activity: Activity;
  status: MemberStatus;
  flagReason?: string;
}

export interface MemberQuery {
  activity?: Activity | "all";
  search?: string;
  offset?: number;
  limit?: number;
}

export interface MemberPage {
  total: number;
  items: Member[];
}

export interface ActivityBreakdown {
  total: number;
  coverageSince: string; // the bot has seen messages since this date
  segments: { id: Activity; label: string; count: number }[];
}

// ── Pilot: plans proposed by Claude, approved in the app ──────────────────

export type Scope = "overview" | "channels" | "members" | "permissions" | "global";
export type PlanStatus = "pending" | "waiting" | "running" | "done" | "rejected" | "failed";
export type OpKind = "add" | "remove" | "change";

export interface PlanOp {
  kind: OpKind;
  text: string;
}

export interface Plan {
  id: string;
  scope: Scope;
  source: "proactive" | "request";
  /** the user's words, when the plan answers a request */
  request?: string;
  eyebrow: string;
  title: string;
  detail?: string;
  ops: PlanOp[];
  footnote: string;
  /** true when some ops cannot be undone (kicks, deletions) */
  irreversible: boolean;
  approveLabel: string;
  status: PlanStatus;
  createdAt: string;
  /** why it failed, when it did */
  error?: string | null;
  snapshotId?: string | null;
}

export interface LogEntry {
  id: string;
  ok: boolean;
  text: string;
  meta: string;
  at: string;
}

export interface Suggestion {
  id: string;
  scope: Scope;
  title: string;
  hint?: string;
}

export interface EngineInfo {
  mode: "mock" | "engine" | "disconnected";
  connected: boolean;
  label: string;
  botName?: string | null;
  guildId?: string | null;
  guildName?: string | null;
  syncing?: boolean;
  error?: string | null;
  needsGuild?: boolean;
  /** true inside the desktop app, where a real bot can be connected */
  desktop?: boolean;
}

export interface GuildSummary {
  id: string;
  name: string;
}

/** One step of a plan, run by the engine (see src-tauri/src/engine/actions.rs). */
export type Action = { type: string } & Record<string, unknown>;

export interface PlanDraft {
  title: string;
  detail?: string;
  scope?: Scope;
  actions: Action[];
}

export interface SnapshotInfo {
  id: string;
  at: string;
  reason: string;
  channels: number;
  roles: number;
}

export interface SpamGuard {
  enabled: boolean;
  since: string | null;
  windowSecs: number;
  timeoutChannels: number;
  banChannels: number;
  linkBanChannels: number;
  timeoutMinutes: number;
  minChars: number;
  exemptRoles: number[];
  noBanRoles: number[];
}

export interface McpInfo {
  url: string;
  token: string;
  running: boolean;
}
