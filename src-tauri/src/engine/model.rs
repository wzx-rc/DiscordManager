//! Data shapes sent to the UI and to Claude (MCP). They mirror `src/data/types.ts`.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    pub mode: &'static str, // "engine" | "disconnected"
    pub connected: bool,
    pub label: String,
    pub bot_name: Option<String>,
    pub guild_id: Option<String>,
    pub guild_name: Option<String>,
    pub syncing: bool,
    pub error: Option<String>,
    pub needs_guild: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GuildSummary {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ServerSummary {
    pub id: String,
    pub name: String,
    pub short: String,
    pub piloted_since: String,
    pub owner: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Kpi {
    pub id: String,
    pub label: String,
    pub value: i64,
    pub delta: String,
    pub tone: &'static str,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DayCount {
    pub date: String,
    pub messages: u32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TopChannel {
    pub id: String,
    pub name: String,
    pub messages: u32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub headline: String,
    pub summary: String,
    pub kpis: Vec<Kpi>,
    pub heatmap: Vec<Vec<u32>>,
    pub daily: Vec<DayCount>,
    pub top_channels: Vec<TopChannel>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub emoji: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub kind: &'static str,
    pub category_id: String,
    pub topic: Option<String>,
    pub last_message_at: Option<String>,
    pub synced: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChannelTree {
    pub categories: Vec<Category>,
    pub channels: Vec<Channel>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PermRow {
    pub role_id: String,
    pub role_name: String,
    pub perms: std::collections::BTreeMap<&'static str, &'static str>,
    pub risky: Vec<&'static str>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PermissionMatrix {
    pub channel_id: String,
    pub rows: Vec<PermRow>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: String,
    pub name: String,
    pub color: String,
    pub position: usize,
    pub members: usize,
    pub is_bot: bool,
    /// Server-wide permissions the role grants (Discord names).
    pub permissions: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub name: String,
    pub avatar_color: String,
    pub top_role_id: String,
    pub joined_at: String,
    pub last_message_at: Option<String>,
    pub activity: &'static str,
    pub status: &'static str,
    pub flag_reason: Option<String>,
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct MemberQuery {
    pub activity: Option<String>,
    pub search: Option<String>,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MemberPage {
    pub total: usize,
    pub items: Vec<Member>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub id: &'static str,
    pub label: &'static str,
    pub count: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ActivityBreakdown {
    pub total: usize,
    pub coverage_since: String,
    pub segments: Vec<Segment>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PlanOp {
    pub kind: String, // add | remove | change
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: String,
    pub scope: String,
    pub source: String, // proactive | request | claude | app
    pub request: Option<String>,
    pub eyebrow: String,
    pub title: String,
    pub detail: Option<String>,
    pub ops: Vec<PlanOp>,
    pub footnote: String,
    pub irreversible: bool,
    pub approve_label: String,
    /// pending | waiting (request sent to Claude) | running | done | rejected | failed
    pub status: String,
    pub created_at: String,
    #[serde(default)]
    pub actions: Vec<super::actions::Action>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub snapshot_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: String,
    pub ok: bool,
    pub text: String,
    pub meta: String,
    pub at: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: String,
    pub scope: String,
    pub title: String,
    pub hint: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInfo {
    pub id: String,
    pub at: String,
    pub reason: String,
    pub channels: usize,
    pub roles: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct McpInfo {
    pub url: String,
    pub token: String,
    pub running: bool,
}

/// A plan as Claude (or the UI) proposes it.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PlanDraft {
    pub title: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub request_id: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    pub actions: Vec<super::actions::Action>,
}
