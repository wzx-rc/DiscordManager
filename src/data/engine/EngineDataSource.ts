import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DataSource } from "../DataSource";
import type {
  ActivityBreakdown,
  ChannelTree,
  EngineInfo,
  GuildSummary,
  LogEntry,
  McpInfo,
  SpamGuard,
  MemberPage,
  MemberQuery,
  Overview,
  Period,
  PermissionMatrix,
  Plan,
  PlanDraft,
  Role,
  Scope,
  ServerSummary,
  SnapshotInfo,
  Suggestion,
} from "../types";

const call = <T,>(cmd: string, args?: Record<string, unknown>) =>
  invoke<T>(cmd, args).catch((e: unknown) => {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
  });

/** Talks to the Rust engine (src-tauri/src/engine) through Tauri commands. */
export class EngineDataSource implements DataSource {
  engine() {
    return call<EngineInfo>("engine_status").then((i) => ({ ...i, desktop: true }));
  }
  servers() {
    return call<ServerSummary[]>("engine_servers");
  }
  overview(_s: string, period: Period) {
    return call<Overview>("engine_overview", { period });
  }
  channels() {
    return call<ChannelTree>("engine_channels");
  }
  permissions(_s: string, channelId: string) {
    return call<PermissionMatrix>("engine_permissions", { channelId });
  }
  roles() {
    return call<Role[]>("engine_roles");
  }
  activity() {
    return call<ActivityBreakdown>("engine_activity");
  }
  members(_s: string, query: MemberQuery) {
    return call<MemberPage>("engine_members", { query });
  }
  plans() {
    return call<Plan[]>("engine_plans");
  }
  suggestions(_s: string, scope: Scope) {
    return call<Suggestion[]>("engine_suggestions", { scope });
  }
  log() {
    return call<LogEntry[]>("engine_log");
  }
  ask(_s: string, scope: Scope, text: string) {
    return call<Plan>("engine_ask", { scope, text });
  }
  approvePlan(_s: string, planId: string) {
    return call<void>("engine_approve", { planId });
  }
  rejectPlan(_s: string, planId: string) {
    return call<void>("engine_reject", { planId });
  }
  createPlan(_s: string, draft: PlanDraft) {
    return call<Plan>("engine_create_plan", { draft });
  }
  connect(token: string) {
    return call<EngineInfo>("engine_connect", { token });
  }
  disconnect() {
    return call<EngineInfo>("engine_disconnect");
  }
  guilds() {
    return call<GuildSummary[]>("engine_guilds");
  }
  selectGuild(guildId: string) {
    return call<EngineInfo>("engine_select_guild", { guildId });
  }
  snapshot(reason: string) {
    return call<SnapshotInfo>("engine_snapshot", { reason });
  }
  snapshots() {
    return call<SnapshotInfo[]>("engine_snapshots");
  }
  restore(snapshotId: string) {
    return call<string>("engine_restore", { snapshotId });
  }
  mcp() {
    return call<McpInfo>("engine_mcp");
  }
  spamGuard() {
    return call<SpamGuard>("engine_spam_guard");
  }
  setSpamGuard(on: boolean) {
    return call<SpamGuard>("engine_set_spam_guard", { on });
  }
  subscribe(listener: () => void) {
    let un: (() => void) | undefined;
    let dead = false;
    void listen("engine://changed", () => listener()).then((u) => (dead ? u() : (un = u)));
    return () => {
      dead = true;
      un?.();
    };
  }
}
