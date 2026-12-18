import type { DataSource } from "../DataSource";
import type {
  ActivityBreakdown,
  ChannelTree,
  EngineInfo,
  LogEntry,
  Member,
  MemberPage,
  MemberQuery,
  GuildSummary,
  McpInfo,
  SpamGuard,
  Overview,
  PlanDraft,
  SnapshotInfo,
  Period,
  PermissionMatrix,
  Plan,
  Role,
  Scope,
  ServerSummary,
  Suggestion,
} from "../types";
import {
  CATEGORIES,
  CHANNELS,
  INITIAL_LOG,
  INITIAL_PLANS,
  NAMED_MEMBERS,
  PERMISSIONS,
  ROLES,
  SERVERS,
  SUGGESTIONS,
  defaultPermissions,
  generateCrowd,
} from "./fixtures";

const LATENCY = 180;
const wait = <T,>(v: T, ms = LATENCY) => new Promise<T>((r) => setTimeout(() => r(structuredClone(v)), ms));

const TODAY = new Date("2026-12-12T12:00:00Z");

function heatmap(): number[][] {
  const rows: number[][] = [];
  for (let d = 0; d < 7; d++) {
    const row: number[] = [];
    for (let h = 0; h < 24; h++) {
      const weekend = d >= 5;
      let v = h < 7 ? 0.08 + (h < 2 ? 0.25 : 0) : h < 12 ? 0.25 : h < 17 ? 0.42 : h < 23 ? 0.8 : 0.5;
      if (weekend) v = Math.min(1, v + (h > 10 ? 0.18 : 0.1));
      v = Math.min(1, v * (0.85 + ((d * 7 + h * 13) % 10) / 33));
      row.push(Math.round(v * 520));
    }
    rows.push(row);
  }
  return rows;
}

const BASE_30 = [620, 540, 710, 830, 760, 690, 580, 640, 900, 980, 870, 760, 700, 820, 1040, 1120, 990, 860, 780, 940, 1180, 1260, 1100, 980, 920, 1050, 1300, 1380, 1210, 1150];

function daily(period: Period) {
  const values: number[] = [];
  for (let i = 0; i < period; i++) {
    // Tail always ends on the same 30 days; longer periods extend backwards and lower.
    const from30 = i - (period - 30);
    if (from30 >= 0) values.push(BASE_30[from30]);
    else values.push(Math.round(520 + 140 * Math.sin(i / 3.1) + ((i * 37) % 90)));
  }
  return values.map((messages, i) => {
    const d = new Date(TODAY);
    d.setUTCDate(d.getUTCDate() - (period - 1 - i));
    return { date: d.toISOString().slice(0, 10), messages };
  });
}

export class MockDataSource implements DataSource {
  private planList: Plan[] = structuredClone(INITIAL_PLANS);
  private logEntries: LogEntry[] = structuredClone(INITIAL_LOG);
  private crowd: Member[] = [...NAMED_MEMBERS, ...generateCrowd(600)];
  private listeners = new Set<() => void>();
  private seq = 0;
  private snaps: SnapshotInfo[] = [];

  private emit() {
    this.listeners.forEach((l) => l());
  }

  subscribe(listener: () => void) {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  engine(): Promise<EngineInfo> {
    return wait({ mode: "mock", connected: true, label: "Demo data" }, 50);
  }

  servers(): Promise<ServerSummary[]> {
    return wait(SERVERS, 50);
  }

  overview(_serverId: string, period: Period): Promise<Overview> {
    const series = daily(period);
    const total = series.reduce((a, b) => a + b.messages, 0);
    const scale = period / 30;
    const headline =
      period === 7
        ? "A loud week, and the @everyone leak is still open."
        : period === 30
          ? "Busier than last month, with one leak still open."
          : "Three months of steady growth, one leak still open.";
    const top = [
      { id: "general", name: "general", messages: Math.round(8410 * scale) },
      { id: "memes", name: "memes", messages: Math.round(5230 * scale) },
      { id: "help", name: "help", messages: Math.round(3880 * scale) },
      { id: "showcase", name: "showcase", messages: Math.round(2140 * scale) },
      { id: "patreon-lounge", name: "patreon-lounge", messages: Math.round(1620 * scale) },
    ];
    return wait({
      headline,
      summary:
        "Messages are up 18%, mostly in #general and #help on weekday evenings. Anyone can still ping @everyone in 4 channels. A fix is ready in Pilot.",
      kpis: [
        { id: "members", label: "Members", value: 48312, delta: `+${Math.round(872 * scale)} in ${period} days`, tone: "good" },
        { id: "talkers", label: `Talked in ${period} days`, value: Math.round(6940 * Math.sqrt(scale)), delta: `${Math.round(14 * Math.sqrt(scale))}% of members`, tone: "neutral" },
        { id: "messages", label: "Messages", value: total, delta: "+18% vs previous period", tone: "good" },
        { id: "risks", label: "Open risks", value: 2, delta: "Fix ready for 1", tone: "warn" },
      ],
      heatmap: heatmap(),
      daily: series,
      topChannels: top,
    });
  }

  channels(): Promise<ChannelTree> {
    return wait({ categories: CATEGORIES, channels: CHANNELS });
  }

  permissions(_serverId: string, channelId: string): Promise<PermissionMatrix> {
    return wait(PERMISSIONS[channelId] ?? defaultPermissions(channelId));
  }

  roles(): Promise<Role[]> {
    return wait(ROLES);
  }

  activity(): Promise<ActivityBreakdown> {
    return wait({
      total: 48312,
      coverageSince: "2024-03-01",
      segments: [
        { id: "active", label: "Talked in 30 days", count: 6940 },
        { id: "quiet", label: "Talked before", count: 18400 },
        { id: "unseen", label: "No message seen", count: 22760 },
        { id: "flagged", label: "Flagged", count: 212 },
      ],
    });
  }

  members(_serverId: string, q: MemberQuery): Promise<MemberPage> {
    const s = q.search?.trim().toLowerCase();
    const filtered = this.crowd.filter(
      (m) => (!q.activity || q.activity === "all" || m.activity === q.activity) && (!s || m.name.toLowerCase().includes(s)),
    );
    const offset = q.offset ?? 0;
    const limit = q.limit ?? 50;
    return wait({ total: filtered.length, items: filtered.slice(offset, offset + limit) }, 120);
  }

  plans(): Promise<Plan[]> {
    return wait(this.planList, 60);
  }

  suggestions(_serverId: string, scope: Scope): Promise<Suggestion[]> {
    return wait(SUGGESTIONS.filter((s) => s.scope === scope), 60);
  }

  log(): Promise<LogEntry[]> {
    return wait(this.logEntries, 60);
  }

  async ask(_serverId: string, scope: Scope, text: string): Promise<Plan> {
    // Stand-in for Claude: echo the request as a reviewable draft plan.
    const plan: Plan = {
      id: `p-${++this.seq}-${Date.now()}`,
      scope,
      source: "request",
      request: text,
      eyebrow: "Plan from your message",
      title: "Draft plan, ready to review",
      detail: "Demo mode: the engine is not connected yet, so this plan is a placeholder for what Claude will prepare.",
      ops: [
        { kind: "add", text: "Snapshot of the affected settings before anything changes" },
        { kind: "change", text: `Apply: “${text.length > 80 ? text.slice(0, 77) + "…" : text}”` },
      ],
      footnote: "Nothing runs until you approve.",
      irreversible: false,
      approveLabel: "Approve and run",
      status: "pending",
      createdAt: new Date().toISOString(),
    };
    await wait(null, 700);
    this.planList = [plan, ...this.planList];
    this.emit();
    return structuredClone(plan);
  }

  async approvePlan(_serverId: string, planId: string): Promise<void> {
    const plan = this.planList.find((p) => p.id === planId);
    if (!plan || plan.status !== "pending") return;
    plan.status = "running";
    this.emit();
    await wait(null, 1400);
    plan.status = "done";
    this.logEntries = [
      { id: `l-${Date.now()}`, ok: true, text: plan.title, meta: "Just now, approved by you", at: new Date().toISOString() },
      ...this.logEntries,
    ];
    this.emit();
  }

  async createPlan(_serverId: string, d: PlanDraft): Promise<Plan> {
    const plan: Plan = {
      id: `p-${++this.seq}-${Date.now()}`,
      scope: d.scope ?? "global",
      source: "proactive",
      eyebrow: "Plan from the app",
      title: d.title,
      detail: d.detail ?? "Demo mode: connect your server in the desktop app to run it for real.",
      ops: d.actions.map((a) => ({ kind: "change" as const, text: String(a.type).replace(/_/g, " ") })),
      footnote: "Nothing runs until you approve.",
      irreversible: d.actions.some((a) => ["kick", "ban", "delete_channel", "delete_role", "send_message", "delete_messages"].includes(String(a.type))),
      approveLabel: "Approve and run",
      status: "pending",
      createdAt: new Date().toISOString(),
    };
    this.planList = [plan, ...this.planList];
    this.emit();
    return structuredClone(plan);
  }

  connect(): Promise<EngineInfo> {
    return Promise.reject(new Error("Connecting a server works in the desktop app."));
  }
  disconnect(): Promise<EngineInfo> {
    return this.engine();
  }
  guilds(): Promise<GuildSummary[]> {
    return wait([], 20);
  }
  selectGuild(): Promise<EngineInfo> {
    return this.engine();
  }
  snapshot(reason: string): Promise<SnapshotInfo> {
    const s = { id: `s-${Date.now()}`, at: new Date().toISOString(), reason, channels: CHANNELS.length, roles: ROLES.length };
    this.snaps = [s, ...this.snaps];
    this.emit();
    return wait(s, 200);
  }
  snapshots(): Promise<SnapshotInfo[]> {
    return wait(this.snaps, 40);
  }
  restore(): Promise<string> {
    return wait("Demo mode: nothing to restore.", 300);
  }
  mcp(): Promise<McpInfo | null> {
    return wait(null, 10);
  }
  spamGuard(): Promise<SpamGuard | null> {
    return wait(null, 10);
  }
  setSpamGuard(): Promise<SpamGuard | null> {
    return wait(null, 10);
  }

  async rejectPlan(_serverId: string, planId: string): Promise<void> {
    const plan = this.planList.find((p) => p.id === planId);
    if (!plan || plan.status !== "pending") return;
    plan.status = "rejected";
    this.logEntries = [
      { id: `l-${Date.now()}`, ok: false, text: `Dropped: ${plan.title}`, meta: "Just now, rejected by you", at: new Date().toISOString() },
      ...this.logEntries,
    ];
    this.emit();
  }
}
