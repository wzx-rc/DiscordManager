import type {

  ActivityBreakdown,
  GuildSummary,
  McpInfo,
  SpamGuard,
  PlanDraft,
  SnapshotInfo,
  ChannelTree,
  EngineInfo,
  LogEntry,
  MemberPage,
  MemberQuery,
  Overview,
  Period,
  PermissionMatrix,
  Plan,
  Role,
  Scope,
  ServerSummary,
  Suggestion,
} from "./types";

/**
 * The only contract the UI depends on.
 *
 * Today `MockDataSource` implements it with fixtures. Later an
 * `EngineDataSource` will implement it by calling the Node engine (bot +
 * SQLite + MCP) through Tauri commands or a local HTTP port. Approval stays in
 * this app: `approvePlan` is the only path that runs a plan, and the engine
 * must refuse to run a plan that was not approved here.
 */
export interface DataSource {
  engine(): Promise<EngineInfo>;
  servers(): Promise<ServerSummary[]>;

  overview(serverId: string, period: Period): Promise<Overview>;
  channels(serverId: string): Promise<ChannelTree>;
  permissions(serverId: string, channelId: string): Promise<PermissionMatrix>;
  roles(serverId: string): Promise<Role[]>;
  activity(serverId: string): Promise<ActivityBreakdown>;
  members(serverId: string, q: MemberQuery): Promise<MemberPage>;

  plans(serverId: string): Promise<Plan[]>;
  suggestions(serverId: string, scope: Scope): Promise<Suggestion[]>;
  log(serverId: string): Promise<LogEntry[]>;

  /** Send a natural-language request to Claude; resolves with a draft plan. */
  ask(serverId: string, scope: Scope, text: string): Promise<Plan>;
  approvePlan(serverId: string, planId: string): Promise<void>;
  rejectPlan(serverId: string, planId: string): Promise<void>;

  /** A plan built by the app itself (rename style, member actions…). */
  createPlan(serverId: string, draft: PlanDraft): Promise<Plan>;

  // Connection to the real server (desktop app only).
  connect(token: string): Promise<EngineInfo>;
  disconnect(): Promise<EngineInfo>;
  guilds(): Promise<GuildSummary[]>;
  selectGuild(id: string): Promise<EngineInfo>;

  snapshot(reason: string): Promise<SnapshotInfo>;
  snapshots(serverId: string): Promise<SnapshotInfo[]>;
  restore(snapshotId: string): Promise<string>;
  mcp(): Promise<McpInfo | null>;
  spamGuard(): Promise<SpamGuard | null>;
  setSpamGuard(on: boolean): Promise<SpamGuard | null>;

  /** Push updates (plan status, new log lines). Returns an unsubscribe. */
  subscribe(listener: () => void): () => void;
}
