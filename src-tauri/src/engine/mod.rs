//! The Discord engine: a bot connection living inside the app.
//!
//! - The token is kept in the Windows vault, never in files.
//! - Stats are counts only (no message text is stored).
//! - Plans (from Claude over MCP, or from the UI) run only after approval in the app,
//!   and a snapshot is taken first so names, topics, permissions and roles can be restored.

pub mod actions;
pub mod mcp;
pub mod guard;
pub mod model;
pub mod progress;
pub mod stats;
pub mod store;

use actions::{Action, Names};
use chrono::{DateTime, Utc};
use model::*;
use serde::{Deserialize, Serialize};
use serenity::all::{
    Cache, ChannelId, ChannelType, Client, Context, EventHandler, GatewayIntents, GetMessages, Guild, GuildChannel, GuildId,
    Http, Member as DMember, Message, PermissionOverwrite, PermissionOverwriteType, Permissions, Ready, Role as DRole, RoleId,
    ShardManager, User, UserId,
};
use stats::Stats;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use store::{Config, Paths};
use tauri::{AppHandle, Emitter};

pub const CHANGED_EVENT: &str = "engine://changed";

#[derive(Clone, Debug)]
pub struct MemberLite {
    pub id: u64,
    pub name: String,
    pub roles: Vec<u64>,
    pub joined_at: Option<String>,
    pub bot: bool,
}

impl From<&DMember> for MemberLite {
    fn from(m: &DMember) -> Self {
        MemberLite {
            id: m.user.id.get(),
            name: m.display_name().to_string(),
            roles: m.roles.iter().map(|r| r.get()).collect(),
            joined_at: m.joined_at.map(|t| t.to_rfc3339().unwrap_or_default()),
            bot: m.user.bot,
        }
    }
}

#[derive(Default)]
struct State {
    config: Config,
    http: Option<Arc<Http>>,
    cache: Option<Arc<Cache>>,
    shards: Option<Arc<ShardManager>>,
    bot_name: Option<String>,
    bot_id: Option<u64>,
    connecting: bool,
    error: Option<String>,
    syncing: bool,
    guilds: Vec<GuildSummary>,
    members: HashMap<u64, MemberLite>,
    stats: Stats,
    stats_dirty: bool,
    plans: Vec<Plan>,
    log: Vec<LogEntry>,
    seen: HashSet<u64>,
    progress: progress::Progression,
    guard_cfg: guard::GuardConfig,
    guard: guard::Guard,
}

pub struct Engine {
    paths: Paths,
    app: AppHandle,
    st: Mutex<State>,
    last_emit: AtomicI64,
}

#[derive(Serialize, Deserialize, Clone)]
struct SnapOverwrite {
    member: bool,
    target: u64,
    allow: u64,
    deny: u64,
}

#[derive(Serialize, Deserialize, Clone)]
struct SnapChannel {
    id: u64,
    name: String,
    topic: Option<String>,
    parent: Option<u64>,
    position: u16,
    slowmode: Option<u16>,
    overwrites: Vec<SnapOverwrite>,
}

#[derive(Serialize, Deserialize, Clone)]
struct SnapRole {
    id: u64,
    name: String,
    colour: u32,
    permissions: u64,
    hoist: bool,
    mentionable: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct Snapshot {
    id: String,
    at: String,
    reason: String,
    channels: Vec<SnapChannel>,
    roles: Vec<SnapRole>,
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}-{}", Utc::now().timestamp_millis(), rand::random::<u16>())
}

fn ago(iso: &str) -> String {
    let Ok(t) = DateTime::parse_from_rfc3339(iso) else { return String::new() };
    let s = (Utc::now() - t.with_timezone(&Utc)).num_seconds().max(0);
    match s {
        0..=59 => "Just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        86_400..=172_799 => "Yesterday".into(),
        _ => t.format("%b %-d").to_string(),
    }
}

const PALETTE: [&str; 8] = ["#5865F2", "#3BA55C", "#EB459E", "#FAA61A", "#ED4245", "#9B84EE", "#1ABC9C", "#E67E22"];

fn kind_of(k: ChannelType) -> Option<&'static str> {
    match k {
        ChannelType::Text => Some("text"),
        ChannelType::News => Some("announcement"),
        ChannelType::Voice | ChannelType::Stage => Some("voice"),
        ChannelType::Forum => Some("forum"),
        _ => None,
    }
}

/// Leading emoji / symbols of a name, and the name without them.
fn split_emoji(name: &str) -> (String, String) {
    let mut lead = String::new();
    let mut rest = name;
    for (i, c) in name.char_indices() {
        if c.is_alphanumeric() && c.is_ascii() {
            rest = &name[i..];
            break;
        }
        if !c.is_ascii() && !c.is_alphanumeric() {
            lead.push(c);
        }
        rest = &name[i + c.len_utf8()..];
    }
    let emoji: String = lead.chars().filter(|c| !matches!(c, '・' | '│' | '┊' | '|' | '「' | '」')).collect();
    (emoji.trim().to_string(), rest.to_string())
}

const PERM_KEYS: [(&str, Permissions); 6] = [
    ("view", Permissions::VIEW_CHANNEL),
    ("send", Permissions::SEND_MESSAGES),
    ("mentionEveryone", Permissions::MENTION_EVERYONE),
    ("embedLinks", Permissions::EMBED_LINKS),
    ("attachFiles", Permissions::ATTACH_FILES),
    ("manageMessages", Permissions::MANAGE_MESSAGES),
];

struct Lookup {
    guild: u64,
    channels: HashMap<u64, String>,
    roles: HashMap<u64, String>,
    members: HashMap<u64, String>,
}

impl Names for Lookup {
    fn channel(&self, id: &str) -> String {
        if let Some(n) = id.strip_prefix("new:") {
            return format!("{n} (new)");
        }
        id.parse::<u64>().ok().and_then(|i| self.channels.get(&i).cloned()).unwrap_or_else(|| format!("channel {id}"))
    }
    fn role(&self, id: &str) -> String {
        if let Some(n) = id.strip_prefix("new:") {
            return format!("@{n} (new)");
        }
        match id.parse::<u64>() {
            Ok(i) if i == self.guild => "@everyone".into(),
            Ok(i) => self.roles.get(&i).map(|r| format!("@{r}")).unwrap_or_else(|| format!("role {id}")),
            Err(_) => id.to_string(),
        }
    }
    fn member(&self, id: &str) -> String {
        id.parse::<u64>().ok().and_then(|i| self.members.get(&i).cloned()).unwrap_or_else(|| format!("member {id}"))
    }
}

impl Engine {
    pub fn new(app: AppHandle, root: std::path::PathBuf) -> Arc<Self> {
        let paths = Paths { root };
        let mut st = State { config: store::load(&paths.config()), ..Default::default() };
        if st.config.mcp_token.is_none() {
            st.config.mcp_token = Some(format!("{:032x}", rand::random::<u128>()));
            store::save(&paths.config(), &st.config);
        }
        if let Some(g) = st.config.guild_id {
            st.stats = store::load(&paths.stats(g));
            st.plans = store::load(&paths.plans(g));
            st.log = store::load(&paths.log(g));
            st.progress = store::load(&paths.progress(g));
            st.guard_cfg = store::load(&paths.guard(g));
            // A plan cut by an app restart did not finish.
            for p in st.plans.iter_mut().filter(|p| p.status == "running") {
                p.status = "failed".into();
                p.error = Some("The app closed while this plan was running".into());
            }
        }
        Arc::new(Engine { paths, app, st: Mutex::new(st), last_emit: AtomicI64::new(0) })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Tell the UI that something changed. `soft` events are throttled (messages).
    pub fn changed(&self, soft: bool) {
        let t = Utc::now().timestamp();
        if soft && t - self.last_emit.load(Ordering::Relaxed) < 10 {
            return;
        }
        self.last_emit.store(t, Ordering::Relaxed);
        let _ = self.app.emit(CHANGED_EVENT, ());
    }

    pub fn mcp_token(&self) -> String {
        self.lock().config.mcp_token.clone().unwrap_or_default()
    }

    fn guild_id(&self) -> Option<GuildId> {
        self.lock().config.guild_id.map(GuildId::new)
    }

    fn http(&self) -> Result<Arc<Http>, String> {
        self.lock().http.clone().ok_or_else(|| "Not connected to Discord".to_string())
    }

    fn require(&self) -> Result<(Arc<Cache>, GuildId), String> {
        let s = self.lock();
        let cache = s.cache.clone().ok_or("Not connected to Discord")?;
        let g = s.config.guild_id.ok_or("No server selected")?;
        Ok((cache, GuildId::new(g)))
    }

    fn with_guild<T>(&self, f: impl FnOnce(&Guild) -> T) -> Result<T, String> {
        let (cache, g) = self.require()?;
        let guild = cache.guild(g).ok_or("The server is still loading, try again in a few seconds")?;
        Ok(f(&guild))
    }

    // ── Connection ───────────────────────────────────────────────────────────

    pub fn info(&self) -> EngineInfo {
        let s = self.lock();
        let guild_name = s.config.guild_id.and_then(|g| s.guilds.iter().find(|x| x.id == g.to_string()).map(|x| x.name.clone()));
        let connected = s.http.is_some();
        let needs_guild = connected && (s.config.guild_id.is_none() || guild_name.is_none() && !s.guilds.is_empty());
        EngineInfo {
            mode: if connected { "engine" } else { "disconnected" },
            connected,
            label: if s.connecting {
                "Connecting…".into()
            } else if !connected {
                "Not connected".into()
            } else if s.syncing {
                "Reading the server history…".into()
            } else {
                "Connected".into()
            },
            bot_name: s.bot_name.clone(),
            guild_id: s.config.guild_id.map(|g| g.to_string()),
            guild_name,
            syncing: s.syncing,
            error: s.error.clone(),
            needs_guild,
        }
    }

    pub fn guilds(&self) -> Vec<GuildSummary> {
        self.lock().guilds.clone()
    }

    /// Try the saved token at startup.
    pub fn autostart(self: &Arc<Self>) {
        if let Some(token) = store::token_get() {
            let me = self.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = me.connect(token, false).await {
                    me.lock().error = Some(e);
                    me.changed(false);
                }
            });
        }
    }

    pub async fn connect(self: &Arc<Self>, token: String, save: bool) -> Result<EngineInfo, String> {
        let token = token.trim().trim_start_matches("Bot ").to_string();
        if token.len() < 50 {
            return Err("This does not look like a bot token. Copy it from the Bot page of the Developer Portal (Reset Token).".into());
        }
        self.disconnect_inner(false).await;
        {
            let mut s = self.lock();
            s.connecting = true;
            s.error = None;
        }
        self.changed(false);

        let http = Http::new(&token);
        let me = match http.get_current_user().await {
            Ok(u) => u,
            Err(e) => {
                let mut s = self.lock();
                s.connecting = false;
                return Err(if e.to_string().contains("401") || e.to_string().to_lowercase().contains("unauthorized") {
                    "Discord refused this token. Reset it on the Bot page and paste the new one.".into()
                } else {
                    format!("Could not reach Discord: {e}")
                });
            }
        };
        let guilds = http.get_guilds(None, None).await.map_err(|e| e.to_string())?;
        if save {
            store::token_set(&token)?;
        }

        let intents = GatewayIntents::GUILDS
            | GatewayIntents::GUILD_MEMBERS
            | GatewayIntents::GUILD_MESSAGES
            | GatewayIntents::MESSAGE_CONTENT
            | GatewayIntents::GUILD_MODERATION;
        let mut client = Client::builder(&token, intents)
            .event_handler_arc(Arc::new(Handler { engine: self.clone() }))
            .await
            .map_err(|e| e.to_string())?;

        {
            let mut s = self.lock();
            s.http = Some(client.http.clone());
            s.cache = Some(client.cache.clone());
            s.shards = Some(client.shard_manager.clone());
            s.bot_name = Some(me.name.clone());
            s.bot_id = Some(me.id.get());
            s.guilds = guilds.iter().map(|g| GuildSummary { id: g.id.to_string(), name: g.name.clone() }).collect();
            let known = s.config.guild_id.map(|g| guilds.iter().any(|x| x.id.get() == g)).unwrap_or(false);
            if !known {
                let pick = if guilds.len() == 1 { Some(guilds[0].id.get()) } else { None };
                self.switch_guild_locked(&mut s, pick);
            }
            if s.config.connected_at.is_none() {
                s.config.connected_at = Some(now());
            }
            store::save(&self.paths.config(), &s.config);
            s.connecting = false;
        }

        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = client.start().await {
                let msg = e.to_string();
                let text = if msg.contains("Disallowed") {
                    "Discord refused the bot's intents. On the Bot page, turn on Server Members Intent and Message Content Intent, save, then reconnect.".to_string()
                } else {
                    format!("The bot was disconnected: {msg}")
                };
                let mut s = engine.lock();
                s.error = Some(text);
                s.http = None;
                s.cache = None;
                s.shards = None;
                drop(s);
                engine.changed(false);
            }
        });

        // Persist stats regularly.
        let saver = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                if saver.lock().http.is_none() {
                    break;
                }
                saver.save_stats();
            }
        });

        self.changed(false);
        Ok(self.info())
    }

    fn switch_guild_locked(&self, s: &mut State, guild: Option<u64>) {
        if let Some(old) = s.config.guild_id {
            store::save(&self.paths.stats(old), &s.stats);
            store::save(&self.paths.progress(old), &s.progress);
        }
        s.config.guild_id = guild;
        s.members.clear();
        s.seen.clear();
        if let Some(g) = guild {
            s.stats = store::load(&self.paths.stats(g));
            s.plans = store::load(&self.paths.plans(g));
            s.log = store::load(&self.paths.log(g));
            s.progress = store::load(&self.paths.progress(g));
            s.guard_cfg = store::load(&self.paths.guard(g));
            s.guard = Default::default();
        } else {
            s.stats = Stats::default();
            s.progress = Default::default();
            s.guard_cfg = Default::default();
            s.plans.clear();
            s.log.clear();
        }
    }

    pub async fn select_guild(self: &Arc<Self>, guild_id: String) -> Result<EngineInfo, String> {
        let g: u64 = guild_id.parse().map_err(|_| "Bad server id")?;
        {
            let mut s = self.lock();
            if !s.guilds.iter().any(|x| x.id == guild_id) {
                return Err("The bot is not in this server".into());
            }
            self.switch_guild_locked(&mut s, Some(g));
            store::save(&self.paths.config(), &s.config);
        }
        let me = self.clone();
        tauri::async_runtime::spawn(async move { me.sync().await });
        self.changed(false);
        Ok(self.info())
    }

    async fn disconnect_inner(&self, forget: bool) {
        let shards = {
            let mut s = self.lock();
            s.http = None;
            s.cache = None;
            s.bot_name = None;
            s.syncing = false;
            s.shards.take()
        };
        self.save_stats();
        if let Some(m) = shards {
            m.shutdown_all().await;
        }
        if forget {
            store::token_clear();
            let mut s = self.lock();
            s.error = None;
            s.guilds.clear();
        }
    }

    pub async fn disconnect(&self) -> EngineInfo {
        self.disconnect_inner(true).await;
        self.changed(false);
        self.info()
    }

    fn save_stats(&self) {
        let mut s = self.lock();
        if let (Some(g), true) = (s.config.guild_id, s.stats_dirty) {
            store::save(&self.paths.stats(g), &s.stats);
            store::save(&self.paths.progress(g), &s.progress);
            s.stats_dirty = false;
        }
    }

    fn save_plans(&self, s: &State) {
        if let Some(g) = s.config.guild_id {
            store::save(&self.paths.plans(g), &s.plans);
            store::save(&self.paths.log(g), &s.log);
        }
    }

    fn add_log(&self, s: &mut State, ok: bool, text: String) {
        s.log.insert(0, LogEntry { id: new_id("l"), ok, text, meta: String::new(), at: now() });
        s.log.truncate(300);
    }

    // ── Sync: members + message history ─────────────────────────────────────

    async fn sync(self: &Arc<Self>) {
        let (Ok(http), Some(guild)) = (self.http(), self.guild_id()) else { return };
        {
            let mut s = self.lock();
            if s.syncing {
                return;
            }
            s.syncing = true;
        }
        self.changed(false);

        // Members, 1000 at a time.
        let mut after: Option<UserId> = None;
        let mut all = HashMap::new();
        loop {
            match guild.members(&http, Some(1000), after).await {
                Ok(list) => {
                    let n = list.len();
                    for m in &list {
                        all.insert(m.user.id.get(), MemberLite::from(m));
                    }
                    after = list.last().map(|m| m.user.id);
                    if n < 1000 {
                        break;
                    }
                }
                Err(e) => {
                    self.lock().error = Some(format!("Could not list members: {e}"));
                    break;
                }
            }
        }
        {
            let mut s = self.lock();
            if s.config.guild_id != Some(guild.get()) {
                return;
            }
            s.members = all;
        }
        self.propose_risk_fixes();
        self.changed(false);

        // Message history, channel by channel. Only counts are kept.
        let channels: Vec<ChannelId> = self
            .with_guild(|g| {
                g.channels
                    .values()
                    .filter(|c| matches!(c.kind, ChannelType::Text | ChannelType::News | ChannelType::Voice))
                    .map(|c| c.id)
                    .collect()
            })
            .unwrap_or_default();
        let horizon = Utc::now() - chrono::Duration::days(stats::HISTORY_DAYS);
        for ch in channels {
            if self.guild_id() != Some(guild) || self.lock().http.is_none() {
                break;
            }
            // Catch up on what was posted while the app was closed.
            let newest = self.lock().stats.cursors.get(&ch.get()).map(|c| c.newest).unwrap_or(0);
            if newest > 0 {
                let mut cursor = newest;
                for _ in 0..30 {
                    let Ok(batch) = ch.messages(&http, GetMessages::new().after(cursor).limit(100)).await else { break };
                    if batch.is_empty() {
                        break;
                    }
                    cursor = batch.iter().map(|m| m.id.get()).max().unwrap_or(cursor);
                    self.count_batch(ch.get(), &batch);
                    if batch.len() < 100 {
                        break;
                    }
                }
            }
            // Then go back in time up to the window or the cap.
            loop {
                let (done, oldest, count) = {
                    let s = self.lock();
                    let c = s.stats.cursors.get(&ch.get()).cloned().unwrap_or_default();
                    (c.history_done, c.oldest, c.history_count)
                };
                if done {
                    break;
                }
                let req = if oldest > 0 { GetMessages::new().before(oldest).limit(100) } else { GetMessages::new().limit(100) };
                let batch = match ch.messages(&http, req).await {
                    Ok(b) => b,
                    Err(_) => {
                        self.mark_history_done(ch.get());
                        break;
                    }
                };
                let too_old = batch.iter().any(|m| *m.timestamp < horizon);
                let fresh: Vec<Message> = batch.iter().filter(|m| *m.timestamp >= horizon).cloned().collect();
                self.count_batch(ch.get(), &fresh);
                {
                    let mut s = self.lock();
                    let c = s.stats.cursors.entry(ch.get()).or_default();
                    if let Some(min) = batch.iter().map(|m| m.id.get()).min() {
                        c.oldest = min;
                    }
                    c.history_count = count + batch.len() as u32;
                    if batch.len() < 100 || too_old || c.history_count >= stats::HISTORY_CAP {
                        c.history_done = true;
                    }
                }
                self.changed(true);
            }
            self.save_stats();
        }
        self.lock().syncing = false;
        self.save_stats();
        self.grant_all_due();
        self.changed(false);
    }

    fn mark_history_done(&self, ch: u64) {
        let mut s = self.lock();
        s.stats.cursors.entry(ch).or_default().history_done = true;
    }

    fn count_batch(self: &Arc<Self>, ch: u64, batch: &[Message]) {
        let mut verdicts = vec![];
        let mut s = self.lock();
        for m in batch {
            if m.author.bot || !s.seen.insert(m.id.get()) {
                continue;
            }
            s.stats.record(ch, m.author.id.get(), *m.timestamp);
            let roles = s.members.get(&m.author.id.get()).map(|x| x.roles.clone()).unwrap_or_default();
            let _ = Self::progress_count(&mut s, m, &roles);
            if let Some(v) = Self::guard_check(&mut s, m, &roles) {
                verdicts.push((m.author.id.get(), m.author.name.clone(), v));
            }
            let c = s.stats.cursors.entry(ch).or_default();
            c.newest = c.newest.max(m.id.get());
            if c.oldest == 0 || m.id.get() < c.oldest {
                c.oldest = m.id.get();
            }
        }
        s.stats_dirty = true;
        drop(s);
        for (u, n, v) in verdicts {
            self.guard_act(u, n, v);
        }
    }

    // ── Queries for the UI and for Claude ───────────────────────────────────

    pub fn servers(&self) -> Vec<ServerSummary> {
        let s = self.lock();
        let Some(g) = s.config.guild_id else { return vec![] };
        let name = s.guilds.iter().find(|x| x.id == g.to_string()).map(|x| x.name.clone()).unwrap_or_else(|| "Discord server".into());
        let owner = s.cache.as_ref().and_then(|c| c.guild(GuildId::new(g)).map(|gg| gg.owner_id.get())).and_then(|o| s.members.get(&o).map(|m| m.name.clone()));
        let short: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect::<String>().to_uppercase();
        vec![ServerSummary {
            id: g.to_string(),
            name,
            short,
            piloted_since: s.config.connected_at.clone().unwrap_or_else(now),
            owner,
        }]
    }

    fn risky_channels(g: &Guild) -> Vec<(u64, String)> {
        let everyone = PermissionOverwriteType::Role(RoleId::new(g.id.get()));
        let mut out: Vec<(u64, String, u16)> = g
            .channels
            .values()
            .filter(|c| kind_of(c.kind).is_some())
            .filter(|c| c.permission_overwrites.iter().any(|o| o.kind == everyone && o.allow.contains(Permissions::MENTION_EVERYONE)))
            .map(|c| (c.id.get(), c.name.clone(), c.position))
            .collect();
        out.sort_by_key(|x| x.2);
        out.into_iter().map(|(a, b, _)| (a, b)).collect()
    }

    fn everyone_role_can_ping(g: &Guild) -> bool {
        g.roles.get(&RoleId::new(g.id.get())).map(|r| r.permissions.contains(Permissions::MENTION_EVERYONE)).unwrap_or(false)
    }

    pub fn overview(&self, period: i64) -> Result<Overview, String> {
        let period = period.clamp(1, 365);
        let (risky, everyone_ping, member_count, names) = self.with_guild(|g| {
            let names: HashMap<u64, String> = g.channels.values().map(|c| (c.id.get(), c.name.clone())).collect();
            (Self::risky_channels(g).len(), Self::everyone_role_can_ping(g), g.member_count, names)
        })?;
        let s = self.lock();
        let all = stats::last_dates(period * 2);
        let (prev, cur) = all.split_at(period as usize);
        let daily: Vec<DayCount> = cur.iter().map(|d| DayCount { date: d.clone(), messages: s.stats.day_total(d) }).collect();
        let total: u32 = daily.iter().map(|d| d.messages).sum();
        let prev_total: u32 = prev.iter().map(|d| s.stats.day_total(d)).sum();
        let talked = s.stats.active_authors(&cur[0]);
        let joined = s.members.values().filter(|m| m.joined_at.as_deref().map(|j| j[..10] >= *cur[0]).unwrap_or(false)).count();
        let mut top: Vec<(u64, u32)> = s.stats.channel_totals(cur).into_iter().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1));
        let top_channels: Vec<TopChannel> = top
            .iter()
            .take(5)
            .map(|(id, n)| TopChannel { id: id.to_string(), name: names.get(id).cloned().unwrap_or_else(|| "deleted-channel".into()), messages: *n })
            .collect();
        let heatmap = s.stats.heatmap(cur);
        let risks = risky + usize::from(everyone_ping);
        let pct = if prev_total > 0 { ((total as f64 - prev_total as f64) / prev_total as f64 * 100.0).round() as i64 } else { 0 };
        let pct_text = if prev_total == 0 { "no earlier data".to_string() } else if pct >= 0 { format!("+{pct}% vs previous period") } else { format!("{pct}% vs previous period") };

        let headline = if s.syncing && total == 0 {
            "Reading the server history, numbers fill in as it goes.".to_string()
        } else if total == 0 {
            format!("No messages seen in the last {period} days.")
        } else if prev_total == 0 {
            format!("{} messages in the last {period} days.", fmt(total as i64))
        } else if pct >= 10 {
            format!("Busier than before: {} messages, {:+}%.", fmt(total as i64), pct)
        } else if pct <= -10 {
            format!("Quieter than before: {} messages, {}%.", fmt(total as i64), pct)
        } else {
            format!("A steady stretch: {} messages in {period} days.", fmt(total as i64))
        };
        let busiest = top_channels.iter().take(2).map(|c| format!("#{}", c.name)).collect::<Vec<_>>().join(" and ");
        let peak_hour = (0..24).max_by_key(|h| heatmap.iter().map(|r| r[*h]).sum::<u32>()).unwrap_or(20);
        let mut summary = String::new();
        if !busiest.is_empty() {
            summary.push_str(&format!("Most of it happens in {busiest}, around {peak_hour}h. "));
        }
        summary.push_str(&match risks {
            0 => "No open risk found.".to_string(),
            1 => "One open risk, a fix is ready in Pilot.".to_string(),
            n => format!("{n} open risks, a fix is ready in Pilot."),
        });

        Ok(Overview {
            headline,
            summary,
            kpis: vec![
                Kpi { id: "members".into(), label: "Members".into(), value: member_count.max(s.members.len() as u64) as i64, delta: format!("+{joined} joined in {period} days"), tone: "good" },
                Kpi {
                    id: "talkers".into(),
                    label: format!("Talked in {period} days"),
                    value: talked as i64,
                    delta: if member_count > 0 { format!("{}% of members", talked as u64 * 100 / member_count.max(1)) } else { String::new() },
                    tone: "neutral",
                },
                Kpi { id: "messages".into(), label: "Messages".into(), value: total as i64, delta: pct_text, tone: if pct >= 0 { "good" } else { "warn" } },
                Kpi {
                    id: "risks".into(),
                    label: "Open risks".into(),
                    value: risks as i64,
                    delta: if risks == 0 { "All clear".into() } else { "Fix ready in Pilot".into() },
                    tone: if risks == 0 { "good" } else { "warn" },
                },
            ],
            heatmap,
            daily,
            top_channels,
        })
    }

    pub fn channels(&self) -> Result<ChannelTree, String> {
        self.with_guild(|g| {
            let mut cats: Vec<&GuildChannel> = g.channels.values().filter(|c| c.kind == ChannelType::Category).collect();
            cats.sort_by_key(|c| (c.position, c.id.get()));
            let mut categories: Vec<Category> = cats
                .iter()
                .map(|c| {
                    let (emoji, _) = split_emoji(&c.name);
                    Category { id: c.id.to_string(), name: c.name.clone(), emoji: if emoji.is_empty() { "📁".into() } else { emoji } }
                })
                .collect();
            let cat_pos: HashMap<u64, usize> = cats.iter().enumerate().map(|(i, c)| (c.id.get(), i)).collect();
            let mut chans: Vec<&GuildChannel> = g.channels.values().filter(|c| kind_of(c.kind).is_some()).collect();
            chans.sort_by_key(|c| {
                let cp = c.parent_id.and_then(|p| cat_pos.get(&p.get()).copied()).map(|x| x + 1).unwrap_or(0);
                let voice = matches!(c.kind, ChannelType::Voice | ChannelType::Stage) as u8;
                (cp, voice, c.position, c.id.get())
            });
            let mut orphan = false;
            let channels = chans
                .iter()
                .map(|c| {
                    let kind = kind_of(c.kind).unwrap_or("text");
                    let (emoji, _) = split_emoji(&c.name);
                    let parent = c.parent_id.and_then(|p| g.channels.get(&p));
                    let synced = parent.map(|p| same_overwrites(&p.permission_overwrites, &c.permission_overwrites)).unwrap_or(true);
                    if parent.is_none() {
                        orphan = true;
                    }
                    Channel {
                        id: c.id.to_string(),
                        name: c.name.clone(),
                        emoji: if !emoji.is_empty() {
                            emoji
                        } else {
                            match kind {
                                "voice" => "🔊",
                                "announcement" => "📢",
                                "forum" => "🗂️",
                                _ => "💬",
                            }
                            .into()
                        },
                        kind,
                        category_id: parent.map(|p| p.id.to_string()).unwrap_or_else(|| "none".into()),
                        topic: c.topic.clone().filter(|t| !t.is_empty()),
                        last_message_at: c.last_message_id.map(|m| m.created_at().to_rfc3339().unwrap_or_default()),
                        synced,
                    }
                })
                .collect();
            if orphan {
                categories.insert(0, Category { id: "none".into(), name: "NO CATEGORY".into(), emoji: "📁".into() });
            }
            ChannelTree { categories, channels }
        })
    }

    pub fn permissions(&self, channel_id: &str) -> Result<PermissionMatrix, String> {
        let id: u64 = channel_id.parse().map_err(|_| "Bad channel id")?;
        self.with_guild(|g| {
            let Some(c) = g.channels.get(&ChannelId::new(id)) else {
                return PermissionMatrix { channel_id: channel_id.into(), rows: vec![] };
            };
            let mut targets: Vec<(u64, String, u16)> = vec![(g.id.get(), "@everyone".into(), 0)];
            for o in &c.permission_overwrites {
                if let PermissionOverwriteType::Role(r) = o.kind {
                    if r.get() != g.id.get() {
                        if let Some(role) = g.roles.get(&r) {
                            targets.push((r.get(), role.name.clone(), role.position));
                        }
                    }
                }
            }
            targets[1..].sort_by(|a, b| a.2.cmp(&b.2));
            let rows = targets
                .into_iter()
                .map(|(rid, name, _)| {
                    let ow = c.permission_overwrites.iter().find(|o| o.kind == PermissionOverwriteType::Role(RoleId::new(rid)));
                    let mut perms = std::collections::BTreeMap::new();
                    let mut risky = vec![];
                    for (key, flag) in PERM_KEYS {
                        let state = match ow {
                            Some(o) if o.allow.contains(flag) => "allow",
                            Some(o) if o.deny.contains(flag) => "deny",
                            _ => "inherit",
                        };
                        perms.insert(key, state);
                        if rid == g.id.get() && state == "allow" {
                            let bad = matches!(key, "mentionEveryone" | "manageMessages") || (key == "send" && c.kind == ChannelType::News);
                            if bad {
                                risky.push(key);
                            }
                        }
                    }
                    PermRow { role_id: rid.to_string(), role_name: name, perms, risky }
                })
                .collect();
            PermissionMatrix { channel_id: channel_id.into(), rows }
        })
    }

    pub fn roles(&self) -> Result<Vec<Role>, String> {
        let counts: HashMap<u64, usize> = {
            let s = self.lock();
            let mut m = HashMap::new();
            for mem in s.members.values() {
                for r in &mem.roles {
                    *m.entry(*r).or_insert(0) += 1;
                }
            }
            m
        };
        self.with_guild(|g| {
            let mut roles: Vec<&DRole> = g.roles.values().filter(|r| r.id.get() != g.id.get()).collect();
            roles.sort_by(|a, b| b.position.cmp(&a.position));
            roles
                .iter()
                .enumerate()
                .map(|(i, r)| Role {
                    id: r.id.to_string(),
                    name: r.name.clone(),
                    color: if r.colour.0 == 0 { "#80848E".into() } else { format!("#{}", r.colour.hex()) },
                    position: i + 1,
                    members: counts.get(&r.id.get()).copied().unwrap_or(0),
                    is_bot: r.tags.bot_id.is_some() || r.managed,
                    permissions: r.permissions.get_permission_names().into_iter().map(String::from).collect(),
                })
                .collect()
        })
    }

    fn member_rows(&self) -> Result<Vec<Member>, String> {
        let (roles, owner, gid): (HashMap<u64, (u16, Permissions)>, u64, u64) =
            self.with_guild(|g| (g.roles.values().map(|r| (r.id.get(), (r.position, r.permissions))).collect(), g.owner_id.get(), g.id.get()))?;
        let s = self.lock();
        let month_ago = (Utc::now() - chrono::Duration::days(30)).to_rfc3339();
        let mut rows: Vec<(Option<String>, Member)> = s
            .members
            .values()
            .map(|m| {
                let top = m.roles.iter().filter_map(|r| roles.get(r).map(|x| (*r, x.0))).max_by_key(|x| x.1).map(|x| x.0).unwrap_or(gid);
                let perms = m.roles.iter().filter_map(|r| roles.get(r).map(|x| x.1)).fold(Permissions::empty(), |a, b| a | b);
                let last = s.stats.last_seen.get(&m.id).cloned();
                let activity = match &last {
                    Some(l) if *l >= month_ago => "active",
                    Some(_) => "quiet",
                    None => "unseen",
                };
                let protected = m.bot || m.id == owner || perms.intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_GUILD);
                (
                    last.clone(),
                    Member {
                        id: m.id.to_string(),
                        name: m.name.clone(),
                        avatar_color: PALETTE[(m.id % PALETTE.len() as u64) as usize].into(),
                        top_role_id: top.to_string(),
                        joined_at: m.joined_at.clone().map(|j| j.chars().take(10).collect()).unwrap_or_default(),
                        last_message_at: last.map(|l| l.chars().take(10).collect()),
                        activity,
                        status: if protected { "protected" } else { activity },
                        flag_reason: None,
                    },
                )
            })
            .collect();
        rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase())));
        Ok(rows.into_iter().map(|x| x.1).collect())
    }

    pub fn members(&self, q: MemberQuery) -> Result<MemberPage, String> {
        let search = q.search.unwrap_or_default().trim().to_lowercase();
        let act = q.activity.unwrap_or_else(|| "all".into());
        let rows: Vec<Member> = self
            .member_rows()?
            .into_iter()
            .filter(|m| (act == "all" || m.activity == act) && (search.is_empty() || m.name.to_lowercase().contains(&search) || m.id == search))
            .collect();
        let off = q.offset.unwrap_or(0);
        let lim = q.limit.unwrap_or(50).min(1000);
        Ok(MemberPage { total: rows.len(), items: rows.into_iter().skip(off).take(lim).collect() })
    }

    pub fn activity(&self) -> Result<ActivityBreakdown, String> {
        let rows = self.member_rows()?;
        let count = |a: &str| rows.iter().filter(|m| m.activity == a).count();
        let since = self.lock().stats.coverage_since().unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());
        Ok(ActivityBreakdown {
            total: rows.len(),
            coverage_since: since,
            segments: vec![
                Segment { id: "active", label: "Talked in 30 days", count: count("active") },
                Segment { id: "quiet", label: "Talked before", count: count("quiet") },
                Segment { id: "unseen", label: "No message seen", count: count("unseen") },
                Segment { id: "flagged", label: "Flagged", count: 0 },
            ],
        })
    }

    pub fn plans(&self) -> Vec<Plan> {
        self.lock().plans.clone()
    }

    pub fn log(&self) -> Vec<LogEntry> {
        self.lock().log.iter().take(100).cloned().map(|mut l| {
            l.meta = ago(&l.at);
            l
        }).collect()
    }

    pub fn suggestions(&self, scope: &str) -> Vec<Suggestion> {
        let list: &[(&str, &str)] = match scope {
            "channels" => &[("Archive channels with no message in 90 days", ""), ("Write a topic for the channels without one", "")],
            "members" => &[("Who joined this week and never wrote?", ""), ("Clean up roles nobody has", "")],
            _ => &[("Weekly report", ""), ("Tidy categories", ""), ("New event channel", "")],
        };
        list.iter()
            .enumerate()
            .map(|(i, (t, h))| Suggestion { id: format!("{scope}-{i}"), scope: scope.into(), title: t.to_string(), hint: (!h.is_empty()).then(|| h.to_string()) })
            .collect()
    }

    /// Recent messages of a channel, read live (not stored). For Claude.
    pub async fn recent_messages(&self, channel_id: &str, limit: u8) -> Result<serde_json::Value, String> {
        let http = self.http()?;
        let ch = ChannelId::new(channel_id.parse().map_err(|_| "Bad channel id")?);
        let msgs = ch.messages(&http, GetMessages::new().limit(limit.clamp(1, 100))).await.map_err(|e| e.to_string())?;
        Ok(serde_json::json!(msgs
            .iter()
            .map(|m| serde_json::json!({
                "id": m.id.to_string(),
                "author": m.author.name,
                "authorId": m.author.id.to_string(),
                "bot": m.author.bot,
                "at": m.timestamp.to_rfc3339(),
                "content": m.content,
                "attachments": m.attachments.len(),
            }))
            .collect::<Vec<_>>()))
    }

    /// Server safety settings, AutoMod rules, webhooks, invites and the recent audit log.
    /// Webhook tokens are left out.
    pub async fn security(&self) -> Result<serde_json::Value, String> {
        use serde_json::json;
        let http = self.http()?;
        let g = self.guild_id().ok_or("No server selected")?;
        let err = |e: serenity::Error| e.to_string();
        let guild = http.get_guild_with_counts(g).await.map_err(err)?;
        let gv = serde_json::to_value(&guild).unwrap_or_default();
        let pick = |k: &str| gv.get(k).cloned().unwrap_or(serde_json::Value::Null);
        let rules = g.automod_rules(&http).await.map(|r| serde_json::to_value(r).unwrap_or_default()).unwrap_or_else(|e| json!({ "error": e.to_string() }));
        let hooks = match g.webhooks(&http).await {
            Ok(list) => json!(list
                .iter()
                .map(|w| json!({
                    "id": w.id.to_string(),
                    "name": w.name,
                    "channelId": w.channel_id.map(|c| c.to_string()),
                    "creator": w.user.as_ref().map(|u| u.name.clone()),
                    "kind": format!("{:?}", w.kind),
                }))
                .collect::<Vec<_>>()),
            Err(e) => json!({ "error": e.to_string() }),
        };
        let invites = match g.invites(&http).await {
            Ok(list) => json!(list
                .iter()
                .map(|i| json!({
                    "code": i.code.clone(),
                    "channel": i.channel.name,
                    "uses": i.uses,
                    "maxUses": i.max_uses,
                    "maxAgeSeconds": i.max_age,
                    "temporary": i.temporary,
                    "inviter": i.inviter.as_ref().map(|u| u.name.clone()),
                    "createdAt": i.created_at.to_rfc3339(),
                }))
                .collect::<Vec<_>>()),
            Err(e) => json!({ "error": e.to_string() }),
        };
        let audit = match g.audit_logs(&http, None, None, None, Some(100)).await {
            Ok(log) => {
                let names: std::collections::HashMap<_, _> = log.users.iter().map(|(id, u)| (*id, u.name.clone())).collect();
                json!(log
                    .entries
                    .iter()
                    .map(|en| json!({
                        "at": en.id.created_at().to_rfc3339(),
                        "action": format!("{:?}", en.action),
                        "by": names.get(&en.user_id).cloned().unwrap_or_else(|| en.user_id.to_string()),
                        "targetId": en.target_id.map(|t| t.to_string()),
                        "reason": en.reason,
                    }))
                    .collect::<Vec<_>>())
            }
            Err(e) => json!({ "error": e.to_string() }),
        };
        Ok(json!({
            "verificationLevel": pick("verification_level"),
            "explicitContentFilter": pick("explicit_content_filter"),
            "defaultNotifications": pick("default_message_notifications"),
            "mfaLevel": pick("mfa_level"),
            "features": pick("features"),
            "rulesChannelId": pick("rules_channel_id"),
            "systemChannelId": pick("system_channel_id"),
            "approxMembers": pick("approximate_member_count"),
            "approxOnline": pick("approximate_presence_count"),
            "automodRules": rules,
            "webhooks": hooks,
            "invites": invites,
            "auditLog": audit,
        }))
    }

    /// Permissions @everyone has server-wide.
    pub fn everyone_permissions(&self) -> Result<Vec<String>, String> {
        self.with_guild(|g| {
            g.roles
                .get(&serenity::all::RoleId::new(g.id.get()))
                .map(|r| r.permissions.get_permission_names().into_iter().map(String::from).collect())
                .unwrap_or_default()
        })
    }

    /// How many members a prune of `days` would remove (members with no role only).
    pub async fn prune_count(&self, days: u8) -> Result<serde_json::Value, String> {
        let http = self.http()?;
        let g = self.guild_id().ok_or("No server selected")?;
        let p = http.get_guild_prune_count(g, days.clamp(1, 30)).await.map_err(|e| e.to_string())?;
        Ok(serde_json::json!({ "days": days.clamp(1, 30), "wouldRemove": p.pruned }))
    }

    // ── Plans ────────────────────────────────────────────────────────────────

    fn lookup(&self) -> Lookup {
        let (guild, channels, roles) = self
            .with_guild(|g| {
                (
                    g.id.get(),
                    g.channels.values().map(|c| (c.id.get(), c.name.clone())).collect(),
                    g.roles.values().map(|r| (r.id.get(), r.name.clone())).collect(),
                )
            })
            .unwrap_or_default();
        let members = self.lock().members.values().map(|m| (m.id, m.name.clone())).collect();
        Lookup { guild, channels, roles, members }
    }

    pub fn create_plan(&self, d: PlanDraft) -> Result<Plan, String> {
        if d.actions.is_empty() {
            return Err("A plan needs at least one action".into());
        }
        if d.actions.len() > 500 {
            return Err("Too many actions in one plan (500 max)".into());
        }
        let names = self.lookup();
        let ops = d.actions.iter().map(|a| a.describe(&names)).map(|(k, t)| PlanOp { kind: k.into(), text: t }).collect();
        let irreversible = d.actions.iter().any(Action::irreversible);
        let mut s = self.lock();
        let request = d.request_id.as_ref().and_then(|rid| s.plans.iter().find(|p| &p.id == rid).and_then(|p| p.request.clone()));
        if let Some(rid) = &d.request_id {
            s.plans.retain(|p| &p.id != rid);
        }
        let source = d.source.unwrap_or_else(|| "claude".into());
        let plan = Plan {
            id: new_id("p"),
            scope: d.scope.unwrap_or_else(|| "global".into()),
            eyebrow: match (source.as_str(), request.is_some()) {
                (_, true) => "Plan from your message".into(),
                ("app", _) => "Plan from the app".into(),
                ("proactive", _) => "Found by Pilot".into(),
                _ => "Plan from Claude".into(),
            },
            source: if request.is_some() { "request".into() } else { source },
            request,
            title: d.title,
            detail: d.detail,
            ops,
            footnote: if irreversible {
                "Some steps cannot be undone: kicks, bans, deletions and sent messages.".into()
            } else {
                "A snapshot is taken first, so this can be undone from Snapshots.".into()
            },
            irreversible,
            approve_label: if irreversible { "Review and approve".into() } else { "Approve and run".into() },
            status: "pending".into(),
            created_at: now(),
            actions: d.actions,
            error: None,
            snapshot_id: None,
        };
        s.plans.insert(0, plan.clone());
        s.plans.truncate(200);
        self.save_plans(&s);
        drop(s);
        self.changed(false);
        Ok(plan)
    }

    /// A request typed in the app, waiting for Claude to turn it into a plan.
    pub fn ask(&self, scope: String, text: String) -> Plan {
        let plan = Plan {
            id: new_id("r"),
            scope,
            source: "request".into(),
            request: Some(text.clone()),
            eyebrow: "Sent to Claude".into(),
            title: "Waiting for Claude to draft a plan".into(),
            detail: Some("Open Claude on this PC (with Discord Pilot connected) and say: “check my Discord Pilot requests”.".into()),
            ops: vec![],
            footnote: "Nothing runs until you approve the plan Claude proposes.".into(),
            irreversible: false,
            approve_label: String::new(),
            status: "waiting".into(),
            created_at: now(),
            actions: vec![],
            error: None,
            snapshot_id: None,
        };
        let mut s = self.lock();
        s.plans.insert(0, plan.clone());
        self.save_plans(&s);
        drop(s);
        self.changed(false);
        plan
    }

    pub fn requests(&self) -> Vec<serde_json::Value> {
        self.lock()
            .plans
            .iter()
            .filter(|p| p.status == "waiting")
            .map(|p| serde_json::json!({ "requestId": p.id, "text": p.request, "scope": p.scope, "at": p.created_at }))
            .collect()
    }

    pub fn reject_plan(&self, id: &str) -> Result<(), String> {
        let mut s = self.lock();
        let p = s.plans.iter_mut().find(|p| p.id == id).ok_or("Plan not found")?;
        if p.status != "pending" && p.status != "waiting" {
            return Err("This plan already ran".into());
        }
        let was_request = p.status == "waiting";
        p.status = "rejected".into();
        let title = p.title.clone();
        if !was_request {
            self.add_log(&mut s, false, format!("Dropped: {title}"));
        }
        self.save_plans(&s);
        drop(s);
        self.changed(false);
        Ok(())
    }

    pub async fn approve_plan(self: &Arc<Self>, id: &str) -> Result<(), String> {
        let http = self.http()?;
        let guild = self.guild_id().ok_or("No server selected")?;
        let (actions, title, needs_snapshot) = {
            let mut s = self.lock();
            let p = s.plans.iter_mut().find(|p| p.id == id).ok_or("Plan not found")?;
            if p.status != "pending" {
                return Err("This plan is not waiting for approval".into());
            }
            p.status = "running".into();
            let needs = p.actions.iter().any(|a| !a.irreversible());
            (p.actions.clone(), p.title.clone(), needs)
        };
        self.changed(false);

        let mut snap_id = None;
        if needs_snapshot {
            match self.snapshot(&format!("Before: {title}")) {
                Ok(i) => snap_id = Some(i.id),
                Err(e) => {
                    self.finish_plan(id, "failed", Some(format!("Snapshot failed, nothing changed: {e}")), None, 0, actions.len());
                    return Err(e);
                }
            }
        }
        let names = self.lookup();
        let mut done = 0;
        // Ids of channels and roles created earlier in this plan, so later steps can
        // point at them as "new:<name>".
        let mut created: HashMap<String, String> = HashMap::new();
        for a in &actions {
            let a = actions::resolve_new_ids(a, &created);
            let mut new_id = None;
            if let Some(c) = a.spam_guard() {
                match c {
                    Ok(c) => {
                        self.tune_spam_guard(c);
                        done += 1;
                        continue;
                    }
                    Err(e) => {
                        let (_, line) = a.describe(&names);
                        self.finish_plan(id, "failed", Some(format!("Stopped at “{line}”: {e}")), snap_id, done, actions.len());
                        return Err(e);
                    }
                }
            }
            if let Some(p) = a.progression() {
                match p {
                    Ok(p) => {
                        self.apply_progression(p);
                        done += 1;
                        continue;
                    }
                    Err(e) => {
                        let (_, line) = a.describe(&names);
                        self.finish_plan(id, "failed", Some(format!("Stopped at “{line}”: {e}")), snap_id, done, actions.len());
                        return Err(e);
                    }
                }
            }
            if let Err(e) = a.run(&http, guild, &mut new_id).await {
                let (_, line) = a.describe(&names);
                self.finish_plan(id, "failed", Some(format!("Stopped at “{line}”: {e}")), snap_id, done, actions.len());
                return Err(e);
            }
            if let (Some(i), Some(n)) = (new_id, a.created_name()) {
                created.insert(format!("new:{n}"), i);
            }
            done += 1;
        }
        self.finish_plan(id, "done", None, snap_id, done, actions.len());
        Ok(())
    }

    fn finish_plan(&self, id: &str, status: &str, error: Option<String>, snap: Option<String>, done: usize, total: usize) {
        let mut s = self.lock();
        let mut title = String::new();
        if let Some(p) = s.plans.iter_mut().find(|p| p.id == id) {
            p.status = status.into();
            p.error = error.clone();
            p.snapshot_id = snap;
            title = p.title.clone();
        }
        match &error {
            None => self.add_log(&mut s, true, title),
            Some(e) => self.add_log(&mut s, false, format!("{title}: {done} of {total} steps done. {e}")),
        }
        self.save_plans(&s);
        drop(s);
        self.changed(false);
    }

    /// Plans the engine finds by itself, today: @everyone allowed to ping everyone.
    fn propose_risk_fixes(&self) {
        let Ok((channels, role_level, gid)) = self.with_guild(|g| (Self::risky_channels(g), Self::everyone_role_can_ping(g), g.id.get())) else { return };
        if channels.is_empty() && !role_level {
            return;
        }
        if self.lock().plans.iter().any(|p| p.source == "proactive" && p.status == "pending") {
            return;
        }
        let mut actions: Vec<Action> = channels
            .iter()
            .map(|(id, _)| Action::SetPermissions {
                channel_id: id.to_string(),
                target_id: gid.to_string(),
                target_is_member: false,
                allow: vec![],
                deny: vec![],
                inherit: vec!["mentionEveryone".into()],
            })
            .collect();
        if role_level {
            actions.push(Action::EditRole {
                role_id: gid.to_string(),
                name: None,
                color: None,
                add_permissions: vec![],
                remove_permissions: vec!["MENTION_EVERYONE".into()],
            });
        }
        let _ = self.create_plan(PlanDraft {
            title: "Stop @everyone pings outside Staff".into(),
            detail: Some("Anyone can ping the whole server today. Staff and admins keep the right.".into()),
            scope: Some("overview".into()),
            request_id: None,
            source: Some("proactive".into()),
            actions,
        });
    }

    // ── Snapshots ────────────────────────────────────────────────────────────

    pub fn snapshot(&self, reason: &str) -> Result<SnapshotInfo, String> {
        let snap = self.with_guild(|g| Snapshot {
            id: new_id("s"),
            at: now(),
            reason: reason.into(),
            channels: g
                .channels
                .values()
                .map(|c| SnapChannel {
                    id: c.id.get(),
                    name: c.name.clone(),
                    topic: c.topic.clone(),
                    parent: c.parent_id.map(|p| p.get()),
                    position: c.position,
                    slowmode: c.rate_limit_per_user,
                    overwrites: c
                        .permission_overwrites
                        .iter()
                        .map(|o| match o.kind {
                            PermissionOverwriteType::Member(u) => SnapOverwrite { member: true, target: u.get(), allow: o.allow.bits(), deny: o.deny.bits() },
                            PermissionOverwriteType::Role(r) => SnapOverwrite { member: false, target: r.get(), allow: o.allow.bits(), deny: o.deny.bits() },
                            _ => SnapOverwrite { member: false, target: 0, allow: 0, deny: 0 },
                        })
                        .filter(|o| o.target != 0)
                        .collect(),
                })
                .collect(),
            roles: g
                .roles
                .values()
                .filter(|r| !r.managed)
                .map(|r| SnapRole { id: r.id.get(), name: r.name.clone(), colour: r.colour.0, permissions: r.permissions.bits(), hoist: r.hoist, mentionable: r.mentionable })
                .collect(),
        })?;
        let g = self.guild_id().ok_or("No server selected")?;
        let dir = self.paths.snapshots(g.get());
        store::save(&dir.join(format!("{}.json", snap.id)), &snap);
        let info = SnapshotInfo { id: snap.id, at: snap.at, reason: snap.reason, channels: snap.channels.len(), roles: snap.roles.len() };
        let mut s = self.lock();
        self.add_log(&mut s, true, format!("Snapshot saved: {}", info.reason));
        self.save_plans(&s);
        drop(s);
        self.changed(false);
        Ok(info)
    }

    pub fn snapshots(&self) -> Vec<SnapshotInfo> {
        let Some(g) = self.guild_id() else { return vec![] };
        let dir = self.paths.snapshots(g.get());
        let mut out: Vec<SnapshotInfo> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| std::fs::read(e.path()).ok())
                    .filter_map(|b| serde_json::from_slice::<Snapshot>(&b).ok())
                    .map(|s| SnapshotInfo { id: s.id, at: s.at, reason: s.reason, channels: s.channels.len(), roles: s.roles.len() })
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by(|a, b| b.at.cmp(&a.at));
        out
    }

    /// Put back names, topics, slowmode, categories, permissions and roles.
    pub async fn restore(self: &Arc<Self>, snapshot_id: &str) -> Result<String, String> {
        let http = self.http()?;
        let g = self.guild_id().ok_or("No server selected")?;
        if snapshot_id.contains(['/', '\\', '.']) {
            return Err("Bad snapshot id".into());
        }
        let path = self.paths.snapshots(g.get()).join(format!("{snapshot_id}.json"));
        let snap: Snapshot = serde_json::from_slice(&std::fs::read(path).map_err(|_| "Snapshot not found")?).map_err(|e| e.to_string())?;
        let _ = self.snapshot("Before restoring a snapshot");
        let current = self.with_guild(|gg| {
            (
                gg.channels.iter().map(|(id, c)| (id.get(), c.clone())).collect::<HashMap<u64, GuildChannel>>(),
                gg.roles.iter().map(|(id, r)| (id.get(), r.clone())).collect::<HashMap<u64, DRole>>(),
            )
        })?;
        let mut fixed = 0;
        let mut missing = 0;
        for c in &snap.channels {
            let Some(now_c) = current.0.get(&c.id) else {
                missing += 1;
                continue;
            };
            let ow: Vec<PermissionOverwrite> = c
                .overwrites
                .iter()
                .map(|o| PermissionOverwrite {
                    allow: Permissions::from_bits_truncate(o.allow),
                    deny: Permissions::from_bits_truncate(o.deny),
                    kind: if o.member { PermissionOverwriteType::Member(UserId::new(o.target)) } else { PermissionOverwriteType::Role(RoleId::new(o.target)) },
                })
                .collect();
            let differs = now_c.name != c.name
                || now_c.topic != c.topic
                || now_c.parent_id.map(|p| p.get()) != c.parent
                || now_c.rate_limit_per_user != c.slowmode
                || !same_overwrites(&now_c.permission_overwrites, &ow);
            if !differs {
                continue;
            }
            let mut b = serenity::all::EditChannel::new().name(c.name.clone()).permissions(ow);
            if now_c.kind != ChannelType::Category {
                b = b.category(c.parent.map(ChannelId::new));
            }
            if matches!(now_c.kind, ChannelType::Text | ChannelType::News | ChannelType::Forum) {
                b = b.topic(c.topic.clone().unwrap_or_default());
            }
            if let Some(sm) = c.slowmode {
                if now_c.kind == ChannelType::Text {
                    b = b.rate_limit_per_user(sm);
                }
            }
            ChannelId::new(c.id).edit(&http, b).await.map_err(|e| e.to_string())?;
            fixed += 1;
        }
        for r in &snap.roles {
            let Some(now_r) = current.1.get(&r.id) else {
                missing += 1;
                continue;
            };
            if now_r.name == r.name && now_r.colour.0 == r.colour && now_r.permissions.bits() == r.permissions && now_r.hoist == r.hoist && now_r.mentionable == r.mentionable {
                continue;
            }
            let b = serenity::all::EditRole::new()
                .name(r.name.clone())
                .colour(r.colour)
                .permissions(Permissions::from_bits_truncate(r.permissions))
                .hoist(r.hoist)
                .mentionable(r.mentionable);
            g.edit_role(&http, RoleId::new(r.id), b).await.map_err(|e| e.to_string())?;
            fixed += 1;
        }
        let msg = if missing > 0 {
            format!("Restored {fixed} channels and roles from {}. {missing} were deleted since and cannot come back.", snap.at.chars().take(10).collect::<String>())
        } else {
            format!("Restored {fixed} channels and roles from {}.", snap.at.chars().take(10).collect::<String>())
        };
        let mut s = self.lock();
        self.add_log(&mut s, true, msg.clone());
        self.save_plans(&s);
        drop(s);
        self.changed(false);
        Ok(msg)
    }

    // ── Gateway events ───────────────────────────────────────────────────────

    fn on_message(self: &Arc<Self>, m: &Message) {
        let Some(g) = m.guild_id else { return };
        if Some(g) != self.guild_id() || m.author.bot {
            return;
        }
        let mut s = self.lock();
        if !s.seen.insert(m.id.get()) {
            return;
        }
        s.stats.record(m.channel_id.get(), m.author.id.get(), *m.timestamp);
        let c = s.stats.cursors.entry(m.channel_id.get()).or_default();
        c.newest = c.newest.max(m.id.get());
        if c.oldest == 0 {
            c.oldest = m.id.get();
        }
        s.stats_dirty = true;
        let roles: Vec<u64> = match &m.member {
            Some(pm) => pm.roles.iter().map(|r| r.get()).collect(),
            None => s.members.get(&m.author.id.get()).map(|x| x.roles.clone()).unwrap_or_default(),
        };
        let due = Self::progress_count(&mut s, m, &roles);
        let verdict = Self::guard_check(&mut s, m, &roles);
        drop(s);
        self.grant_steps(m.author.id.get(), due);
        if let Some(v) = verdict {
            self.guard_act(m.author.id.get(), m.author.name.clone(), v);
        }
        self.changed(true);
    }

    fn guard_check(s: &mut State, m: &Message, roles: &[u64]) -> Option<guard::Verdict> {
        if !s.guard_cfg.enabled {
            return None;
        }
        if let Some(since) = s.guard_cfg.since.as_deref().and_then(|x| DateTime::parse_from_rfc3339(x).ok()) {
            if *m.timestamp < since {
                return None;
            }
        }
        let files: Vec<(String, u32)> = m.attachments.iter().map(|a| (a.filename.clone(), a.size)).collect();
        let fp = guard::fingerprint(&m.content, &files);
        let cfg = s.guard_cfg.clone();
        s.guard.check(&cfg, m.author.id.get(), roles, m.channel_id.get(), m.id.get(), m.timestamp.unix_timestamp(), fp)
    }

    /// Carries out the spam guard's verdict and writes it to the flight log.
    fn guard_act(self: &Arc<Self>, user: u64, fallback: String, v: guard::Verdict) {
        let (Ok(http), Some(guild)) = (self.http(), self.guild_id()) else { return };
        let name = self.lock().members.get(&user).map(|m| m.name.clone()).unwrap_or(fallback);
        let minutes = self.lock().guard_cfg.timeout_minutes.clamp(1, 40_320);
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let reason = "Discord Pilot spam guard: same message in several channels";
            let (ok, text) = match v {
                guard::Verdict::Ban { channels } => match guild.ban_with_reason(&http, UserId::new(user), 1, reason).await {
                    Ok(()) => {
                        me.lock().guard.forget(user);
                        (true, format!("Spam guard banned {name}: same message in {channels} channels. Their last 24 h of messages were deleted."))
                    }
                    Err(e) => (false, format!("Spam guard could not ban {name}: {e}")),
                },
                guard::Verdict::Timeout { messages, channels } => {
                    let mut deleted = 0;
                    for (ch, msg) in &messages {
                        if ChannelId::new(*ch).delete_message(&http, serenity::all::MessageId::new(*msg)).await.is_ok() {
                            deleted += 1;
                        }
                    }
                    let until = Utc::now() + chrono::Duration::minutes(minutes as i64);
                    let res = match serenity::all::Timestamp::from_unix_timestamp(until.timestamp()) {
                        Ok(ts) => guild
                            .edit_member(&http, UserId::new(user), serenity::all::EditMember::new().disable_communication_until_datetime(ts).audit_log_reason(reason))
                            .await
                            .map(|_| ())
                            .map_err(|e| e.to_string()),
                        Err(e) => Err(e.to_string()),
                    };
                    match res {
                        Ok(()) => (true, format!("Spam guard: {name} posted the same message in {channels} channels. {deleted} deleted, muted {minutes} min.")),
                        Err(e) => (false, format!("Spam guard deleted {deleted} copies from {name} but could not mute them: {e}")),
                    }
                }
            };
            {
                let mut s = me.lock();
                me.add_log(&mut s, ok, text);
                me.save_plans(&s);
            }
            me.changed(true);
        });
    }

    pub fn spam_guard(&self) -> guard::GuardConfig {
        self.lock().guard_cfg.clone()
    }

    /// Only the owner switches the guard on or off, from the app.
    pub fn set_spam_guard(&self, on: bool) -> guard::GuardConfig {
        let mut s = self.lock();
        s.guard_cfg.enabled = on;
        s.guard_cfg.since = if on { Some(Utc::now().to_rfc3339()) } else { None };
        let text = if on { "Spam guard turned on" } else { "Spam guard turned off" };
        self.add_log(&mut s, true, text.into());
        if let Some(g) = s.config.guild_id {
            store::save(&self.paths.guard(g), &s.guard_cfg);
        }
        self.save_plans(&s);
        let out = s.guard_cfg.clone();
        drop(s);
        self.changed(false);
        out
    }

    /// Tuning from an approved plan; never changes on/off.
    fn tune_spam_guard(&self, mut c: guard::GuardConfig) {
        let mut s = self.lock();
        c.enabled = s.guard_cfg.enabled;
        c.since = s.guard_cfg.since.clone();
        s.guard_cfg = c;
        if let Some(g) = s.config.guild_id {
            store::save(&self.paths.guard(g), &s.guard_cfg);
        }
    }

    /// Counts one message toward the unlock steps; returns the steps now due.
    fn progress_count(s: &mut State, m: &Message, roles: &[u64]) -> Vec<progress::Step> {
        let chars = m.content.trim().chars().count();
        match s.progress.count(m.author.id.get(), roles, *m.timestamp, chars) {
            Some(_) => {
                s.stats_dirty = true;
                s.progress.due(m.author.id.get(), roles)
            }
            None => vec![],
        }
    }

    /// Gives the roles of the steps a member reached (and takes away the step's
    /// remove_role). Runs in the background; failures go to the flight log and are
    /// retried at the next sync.
    fn grant_steps(self: &Arc<Self>, user: u64, steps: Vec<progress::Step>) {
        if steps.is_empty() {
            return;
        }
        let (Ok(http), Some(guild)) = (self.http(), self.guild_id()) else { return };
        let name = self.lock().members.get(&user).map(|m| m.name.clone()).unwrap_or_else(|| format!("member {user}"));
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let reason = Some("Discord Pilot: message count unlock");
            for st in steps {
                let res = http.add_member_role(guild, UserId::new(user), RoleId::new(st.add_role), reason).await;
                let remove = {
                    let mut s = me.lock();
                    let remove = match &res {
                        Ok(()) => {
                            let r = st.remove_role.filter(|r| s.members.get(&user).map(|m| m.roles.contains(r)).unwrap_or(false));
                            if let Some(m) = s.members.get_mut(&user) {
                                if !m.roles.contains(&st.add_role) {
                                    m.roles.push(st.add_role);
                                }
                            }
                            let what = if st.label.is_empty() { String::new() } else { format!(": {} unlocked", st.label) };
                            me.add_log(&mut s, true, format!("{name} reached {} messages{what}", st.messages));
                            r
                        }
                        Err(e) => {
                            me.add_log(&mut s, false, format!("Could not give {name} the role for {} messages: {e}", st.messages));
                            None
                        }
                    };
                    me.save_plans(&s);
                    remove
                };
                if let Some(r) = remove {
                    if http.remove_member_role(guild, UserId::new(user), RoleId::new(r), reason).await.is_ok() {
                        if let Some(m) = me.lock().members.get_mut(&user) {
                            m.roles.retain(|x| *x != r);
                        }
                    }
                }
            }
            me.changed(true);
        });
    }

    /// Members who reached a step while a grant failed or the app was closed.
    fn grant_all_due(self: &Arc<Self>) {
        let due = {
            let s = self.lock();
            if !s.progress.enabled {
                return;
            }
            let roles: HashMap<u64, Vec<u64>> = s.members.iter().map(|(k, m)| (*k, m.roles.clone())).collect();
            s.progress.all_due(&roles)
        };
        let mut by_user: HashMap<u64, Vec<progress::Step>> = HashMap::new();
        for (u, st) in due {
            by_user.entry(u).or_default().push(st);
        }
        for (u, steps) in by_user {
            self.grant_steps(u, steps);
        }
    }

    pub fn progression(&self) -> serde_json::Value {
        self.lock().progress.summary()
    }

    fn apply_progression(self: &Arc<Self>, p: progress::Progression) {
        let mut s = self.lock();
        let counts = std::mem::take(&mut s.progress.counts);
        let since = s.progress.since.clone();
        s.progress = progress::Progression { counts, since: since.or_else(|| Some(Utc::now().to_rfc3339())), ..p };
        if let Some(g) = s.config.guild_id {
            store::save(&self.paths.progress(g), &s.progress);
        }
        drop(s);
        self.grant_all_due();
    }

    fn on_member(&self, m: &DMember, joined: bool) {
        if Some(m.guild_id) != self.guild_id() {
            return;
        }
        let mut s = self.lock();
        s.members.insert(m.user.id.get(), MemberLite::from(m));
        if joined {
            let d = Utc::now().format("%Y-%m-%d").to_string();
            *s.stats.joins.entry(d).or_insert(0) += 1;
            s.stats_dirty = true;
        }
        drop(s);
        self.changed(true);
    }

    fn on_member_left(&self, g: GuildId, u: &User) {
        if Some(g) != self.guild_id() {
            return;
        }
        let mut s = self.lock();
        s.members.remove(&u.id.get());
        let d = Utc::now().format("%Y-%m-%d").to_string();
        *s.stats.leaves.entry(d).or_insert(0) += 1;
        s.stats_dirty = true;
        drop(s);
        self.changed(true);
    }
}

fn same_overwrites(a: &[PermissionOverwrite], b: &[PermissionOverwrite]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.iter().any(|y| y.kind == x.kind && y.allow == x.allow && y.deny == x.deny))
}

fn fmt(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

struct Handler {
    engine: Arc<Engine>,
}

#[serenity::async_trait]
impl EventHandler for Handler {
    async fn ready(&self, _ctx: Context, ready: Ready) {
        let mut s = self.engine.lock();
        s.bot_name = Some(ready.user.name.clone());
        s.error = None;
        s.guilds = ready.guilds.iter().map(|g| GuildSummary { id: g.id.to_string(), name: s.guilds.iter().find(|x| x.id == g.id.to_string()).map(|x| x.name.clone()).unwrap_or_default() }).collect();
        drop(s);
        self.engine.changed(false);
    }

    async fn guild_create(&self, _ctx: Context, guild: Guild, _is_new: Option<bool>) {
        {
            let mut s = self.engine.lock();
            let id = guild.id.to_string();
            match s.guilds.iter_mut().find(|g| g.id == id) {
                Some(g) => g.name = guild.name.clone(),
                None => s.guilds.push(GuildSummary { id, name: guild.name.clone() }),
            }
        }
        if Some(guild.id) == self.engine.guild_id() {
            let e = self.engine.clone();
            tauri::async_runtime::spawn(async move { e.sync().await });
        }
        self.engine.changed(false);
    }

    async fn message(&self, _ctx: Context, msg: Message) {
        self.engine.on_message(&msg);
    }

    async fn guild_member_addition(&self, _ctx: Context, m: DMember) {
        self.engine.on_member(&m, true);
    }

    async fn guild_member_update(&self, _ctx: Context, _old: Option<DMember>, new: Option<DMember>, _ev: serenity::all::GuildMemberUpdateEvent) {
        if let Some(m) = new {
            self.engine.on_member(&m, false);
        }
    }

    async fn guild_member_removal(&self, _ctx: Context, g: GuildId, user: User, _m: Option<DMember>) {
        self.engine.on_member_left(g, &user);
    }

    async fn channel_create(&self, _ctx: Context, _c: GuildChannel) {
        self.engine.changed(true);
    }

    async fn channel_update(&self, _ctx: Context, _old: Option<GuildChannel>, _new: GuildChannel) {
        self.engine.changed(true);
    }

    async fn guild_role_update(&self, _ctx: Context, _old: Option<DRole>, _new: DRole) {
        self.engine.changed(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_split() {
        assert_eq!(split_emoji("📢・announcements"), ("📢".to_string(), "announcements".to_string()));
        assert_eq!(split_emoji("general"), ("".to_string(), "general".to_string()));
        assert_eq!(split_emoji("「 INFO 」"), ("".to_string(), "INFO 」".to_string()));
    }

    #[test]
    fn stats_count() {
        let mut s = Stats::default();
        let t = Utc::now();
        s.record(1, 10, t);
        s.record(1, 10, t);
        s.record(2, 11, t);
        let d = t.format("%Y-%m-%d").to_string();
        assert_eq!(s.day_total(&d), 3);
        assert_eq!(s.active_authors(&d), 2);
        assert_eq!(s.channel_totals(&[d.clone()]).get(&1), Some(&2));
        let h = s.heatmap(&[d]);
        assert_eq!(h.iter().flatten().sum::<u32>(), 3);
    }

    #[test]
    fn number_format() {
        assert_eq!(fmt(1234567), "1,234,567");
        assert_eq!(fmt(12), "12");
    }

    #[test]
    fn actions_parse_and_describe() {
        let a: Action = serde_json::from_value(serde_json::json!({ "type": "set_permissions", "channel_id": "1", "target_id": "9", "deny": ["mentionEveryone"] })).unwrap();
        let names = Lookup { guild: 9, channels: [(1, "general".to_string())].into(), roles: HashMap::new(), members: HashMap::new() };
        let (k, t) = a.describe(&names);
        assert_eq!(k, "remove");
        assert_eq!(t, "Deny Mention all for @everyone in #general");
        assert!(actions::parse_perm("MANAGE_CHANNELS").is_some());
        assert!(actions::parse_perm("manage channels").is_some());
        let k: Action = serde_json::from_value(serde_json::json!({ "type": "kick", "user_id": "5" })).unwrap();
        assert!(k.irreversible());
    }
}
