//! The things a plan can do on Discord. Claude (through MCP) and the UI build
//! plans out of these actions; nothing runs until the plan is approved in the app.

use serde::{Deserialize, Serialize};
use serenity::all::{
    ChannelId, ChannelType, Colour, CreateChannel, EditChannel, EditMember, EditRole, GuildId, Http, PermissionOverwrite,
    PermissionOverwriteType, Permissions, RoleId, Timestamp, UserId,
};
use std::sync::Arc;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Change one permission overwrite on a channel. `allow` / `deny` / `inherit`
    /// list permission names (e.g. "send", "mentionEveryone", or Discord names like "SEND_MESSAGES").
    SetPermissions {
        channel_id: String,
        /// role id, or the guild id for @everyone
        target_id: String,
        #[serde(default)]
        target_is_member: bool,
        #[serde(default)]
        allow: Vec<String>,
        #[serde(default)]
        deny: Vec<String>,
        #[serde(default)]
        inherit: Vec<String>,
    },
    /// Copy the category's permissions onto the channel.
    SyncWithCategory { channel_id: String },
    RenameChannel { channel_id: String, name: String },
    SetTopic { channel_id: String, topic: String },
    SetSlowmode { channel_id: String, seconds: u16 },
    MoveChannel {
        channel_id: String,
        #[serde(default)]
        category_id: Option<String>,
        #[serde(default)]
        position: Option<u16>,
    },
    CreateChannel {
        name: String,
        /// text | voice | announcement | forum | category
        #[serde(default)]
        kind: Option<String>,
        #[serde(default)]
        category_id: Option<String>,
        #[serde(default)]
        topic: Option<String>,
    },
    DeleteChannel { channel_id: String },
    CreateRole {
        name: String,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        permissions: Vec<String>,
        #[serde(default)]
        hoist: bool,
        #[serde(default)]
        mentionable: bool,
    },
    EditRole {
        role_id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        add_permissions: Vec<String>,
        #[serde(default)]
        remove_permissions: Vec<String>,
    },
    DeleteRole { role_id: String },
    AddRole { user_id: String, role_id: String },
    RemoveRole { user_id: String, role_id: String },
    SetNickname { user_id: String, nickname: Option<String> },
    Timeout { user_id: String, minutes: u32 },
    RemoveTimeout { user_id: String },
    Kick {
        user_id: String,
        #[serde(default)]
        reason: Option<String>,
    },
    Ban {
        user_id: String,
        #[serde(default)]
        delete_message_days: u8,
        #[serde(default)]
        reason: Option<String>,
    },
    SendMessage {
        channel_id: String,
        content: String,
        /// https URL of a picture to attach (downloaded and uploaded with the message)
        #[serde(default)]
        image_url: Option<String>,
        /// pin the message once posted
        #[serde(default)]
        pin: bool,
    },
    DeleteMessages { channel_id: String, message_ids: Vec<String> },
    /// Server-wide safety settings. Each field is optional; missing fields stay as they are.
    SetServerSecurity {
        /// none | low (verified email) | medium (+ account older than 5 min) | high (+ member for 10 min) | highest (verified phone)
        #[serde(default)]
        verification_level: Option<String>,
        /// off | no_role (scan members without a role) | all
        #[serde(default)]
        explicit_content_filter: Option<String>,
        /// all | mentions
        #[serde(default)]
        default_notifications: Option<String>,
    },
    /// Create a Discord AutoMod rule (blocks messages before anyone sees them).
    CreateAutomodRule {
        name: String,
        /// spam | mention_spam | keywords | preset
        trigger: String,
        /// for keywords: words or phrases, with * wildcards (e.g. "*free nitro*")
        #[serde(default)]
        keywords: Vec<String>,
        /// for keywords: up to 10 regex patterns
        #[serde(default)]
        regex: Vec<String>,
        /// words that never trigger the rule
        #[serde(default)]
        allow: Vec<String>,
        /// for preset: profanity | sexual_content | slurs
        #[serde(default)]
        presets: Vec<String>,
        /// for mention_spam: max unique mentions per message (default 5)
        #[serde(default)]
        mention_limit: Option<u8>,
        /// block the message (default true)
        #[serde(default = "yes")]
        block: bool,
        /// shown to the member when a message is blocked
        #[serde(default)]
        block_message: Option<String>,
        /// post an alert with the blocked content in this channel
        #[serde(default)]
        alert_channel_id: Option<String>,
        /// keywords only: time the member out
        #[serde(default)]
        timeout_minutes: Option<u32>,
        #[serde(default)]
        exempt_roles: Vec<String>,
        #[serde(default)]
        exempt_channels: Vec<String>,
    },
    /// Change an existing AutoMod rule (e.g. one Discord won't let you delete).
    EditAutomodRule {
        rule_id: String,
        #[serde(default)]
        name: Option<String>,
        /// for a mention_spam rule: new max mentions per message
        #[serde(default)]
        mention_limit: Option<u8>,
        /// replaces the exempt roles when given
        #[serde(default)]
        exempt_roles: Option<Vec<String>>,
        #[serde(default)]
        exempt_channels: Option<Vec<String>>,
        #[serde(default)]
        enabled: Option<bool>,
    },
    DeleteAutomodRule { rule_id: String },
    DeleteWebhook { webhook_id: String },
    DeleteInvite { code: String },
    /// Discord prune: kick members with NO role who have not been online for `days` (1-30).
    PruneMembers { days: u8 },
    /// Unlock roles by message count. The app counts messages and gives each step's
    /// role when a member reaches it. Replaces the current steps; counts are kept.
    SetProgression {
        #[serde(default = "yes")]
        enabled: bool,
        #[serde(default)]
        steps: Vec<ProgressStep>,
        /// messages shorter than this don't count (default 3 characters)
        #[serde(default)]
        min_chars: Option<usize>,
        /// at most one counted message per member in this many seconds (default 60)
        #[serde(default)]
        cooldown_secs: Option<i64>,
        /// members with one of these roles are not counted (staff, veterans)
        #[serde(default)]
        skip_roles: Vec<String>,
    },
    /// Tune the spam guard (same message in several channels). Only the owner can
    /// switch it on or off, in the app's Settings; this never changes that.
    TuneSpamGuard {
        #[serde(default)]
        window_secs: Option<i64>,
        #[serde(default)]
        timeout_channels: Option<usize>,
        #[serde(default)]
        ban_channels: Option<usize>,
        /// ban threshold when the message holds a link or a picture
        #[serde(default)]
        link_ban_channels: Option<usize>,
        #[serde(default)]
        timeout_minutes: Option<u32>,
        #[serde(default)]
        min_chars: Option<usize>,
        /// never touched
        #[serde(default)]
        exempt_roles: Vec<String>,
        /// muted, never banned
        #[serde(default)]
        no_ban_roles: Vec<String>,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ProgressStep {
    pub messages: u32,
    pub add_role: String,
    #[serde(default)]
    pub remove_role: Option<String>,
    #[serde(default)]
    pub label: String,
}

fn yes() -> bool {
    true
}

/// Name lookup used to make plan lines readable.
pub trait Names {
    fn channel(&self, id: &str) -> String;
    fn role(&self, id: &str) -> String;
    fn member(&self, id: &str) -> String;
}

pub fn parse_perm(name: &str) -> Option<Permissions> {
    let short = match name {
        "view" => Some(Permissions::VIEW_CHANNEL),
        "send" => Some(Permissions::SEND_MESSAGES),
        "mentionEveryone" => Some(Permissions::MENTION_EVERYONE),
        "embedLinks" => Some(Permissions::EMBED_LINKS),
        "attachFiles" => Some(Permissions::ATTACH_FILES),
        "manageMessages" => Some(Permissions::MANAGE_MESSAGES),
        _ => None,
    };
    short.or_else(|| Permissions::from_name(&name.to_ascii_uppercase().replace([' ', '-'], "_")))
}

fn perms(list: &[String]) -> Result<Permissions, String> {
    let mut p = Permissions::empty();
    for n in list {
        p |= parse_perm(n).ok_or_else(|| format!("Unknown permission \"{n}\""))?;
    }
    Ok(p)
}

fn perm_words(list: &[String]) -> String {
    list.iter()
        .map(|n| match n.as_str() {
            "view" => "See".to_string(),
            "send" => "Post".to_string(),
            "mentionEveryone" => "Mention all".to_string(),
            "embedLinks" => "Links".to_string(),
            "attachFiles" => "Files".to_string(),
            "manageMessages" => "Moderate".to_string(),
            other => {
                let s = other.to_ascii_lowercase().replace('_', " ");
                let mut c = s.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn id(s: &str) -> Result<u64, String> {
    s.trim().parse::<u64>().map_err(|_| format!("\"{s}\" is not a Discord id"))
}

fn colour(s: &str) -> Result<Colour, String> {
    let h = s.trim().trim_start_matches('#');
    u32::from_str_radix(h, 16).map(Colour::new).map_err(|_| format!("\"{s}\" is not a colour like #5865F2"))
}

impl Action {
    /// Cannot be undone from a snapshot.
    pub fn irreversible(&self) -> bool {
        matches!(
            self,
            Action::DeleteChannel { .. }
                | Action::DeleteRole { .. }
                | Action::Kick { .. }
                | Action::Ban { .. }
                | Action::SendMessage { .. }
                | Action::DeleteMessages { .. }
                | Action::DeleteWebhook { .. }
                | Action::DeleteInvite { .. }
                | Action::PruneMembers { .. }
        )
    }

    /// (kind, text) for the plan's list: kind is add | remove | change.
    pub fn describe(&self, n: &dyn Names) -> (&'static str, String) {
        match self {
            Action::SetPermissions { channel_id, target_id, target_is_member, allow, deny, inherit } => {
                let who = if *target_is_member { n.member(target_id) } else { n.role(target_id) };
                let mut parts = vec![];
                if !allow.is_empty() {
                    parts.push(format!("allow {}", perm_words(allow)));
                }
                if !deny.is_empty() {
                    parts.push(format!("deny {}", perm_words(deny)));
                }
                if !inherit.is_empty() {
                    parts.push(format!("reset {}", perm_words(inherit)));
                }
                let kind = if deny.is_empty() { "change" } else { "remove" };
                (kind, format!("{} for {} in #{}", capital(&parts.join(", ")), who, n.channel(channel_id)))
            }
            Action::SyncWithCategory { channel_id } => ("change", format!("Sync #{} with its category permissions", n.channel(channel_id))),
            Action::RenameChannel { channel_id, name } => ("change", format!("Rename {} to {}", n.channel(channel_id), name)),
            Action::SetTopic { channel_id, topic } => ("change", format!("Set the topic of #{}: “{}”", n.channel(channel_id), short(topic, 80))),
            Action::SetSlowmode { channel_id, seconds } => (
                "change",
                if *seconds == 0 { format!("Turn off slowmode in #{}", n.channel(channel_id)) } else { format!("Set a {seconds} s slowmode in #{}", n.channel(channel_id)) },
            ),
            Action::MoveChannel { channel_id, category_id, position } => {
                let to = category_id.as_ref().map(|c| format!(" into {}", n.channel(c))).unwrap_or_default();
                let pos = position.map(|p| format!(" at position {p}")).unwrap_or_default();
                ("change", format!("Move #{}{}{}", n.channel(channel_id), to, pos))
            }
            Action::CreateChannel { name, kind, category_id, .. } => {
                let k = kind.clone().unwrap_or_else(|| "text".into());
                let inn = category_id.as_ref().map(|c| format!(" in {}", n.channel(c))).unwrap_or_default();
                ("add", format!("Create the {k} channel {name}{inn}"))
            }
            Action::DeleteChannel { channel_id } => ("remove", format!("Delete #{} and its messages", n.channel(channel_id))),
            Action::CreateRole { name, permissions, .. } => (
                "add",
                if permissions.is_empty() { format!("Create the role {name}") } else { format!("Create the role {name} with {}", perm_words(permissions)) },
            ),
            Action::EditRole { role_id, name, color, add_permissions, remove_permissions } => {
                let mut parts = vec![];
                if let Some(x) = name {
                    parts.push(format!("rename to {x}"));
                }
                if let Some(c) = color {
                    parts.push(format!("colour {c}"));
                }
                if !add_permissions.is_empty() {
                    parts.push(format!("add {}", perm_words(add_permissions)));
                }
                if !remove_permissions.is_empty() {
                    parts.push(format!("remove {}", perm_words(remove_permissions)));
                }
                ("change", format!("Role {}: {}", n.role(role_id), parts.join(", ")))
            }
            Action::DeleteRole { role_id } => ("remove", format!("Delete the role {}", n.role(role_id))),
            Action::AddRole { user_id, role_id } => ("add", format!("Give {} to {}", n.role(role_id), n.member(user_id))),
            Action::RemoveRole { user_id, role_id } => ("remove", format!("Take {} from {}", n.role(role_id), n.member(user_id))),
            Action::SetNickname { user_id, nickname } => (
                "change",
                match nickname {
                    Some(x) => format!("Rename {} to {x}", n.member(user_id)),
                    None => format!("Reset the nickname of {}", n.member(user_id)),
                },
            ),
            Action::Timeout { user_id, minutes } => ("remove", format!("Time out {} for {}", n.member(user_id), duration(*minutes))),
            Action::RemoveTimeout { user_id } => ("change", format!("End the timeout of {}", n.member(user_id))),
            Action::Kick { user_id, .. } => ("remove", format!("Kick {}", n.member(user_id))),
            Action::Ban { user_id, delete_message_days, .. } => (
                "remove",
                if *delete_message_days > 0 {
                    format!("Ban {} and delete {} days of their messages", n.member(user_id), delete_message_days)
                } else {
                    format!("Ban {}", n.member(user_id))
                },
            ),
            Action::SendMessage { channel_id, content, image_url, pin } => (
                "add",
                format!(
                    "Post in #{}{}{}: “{}”",
                    n.channel(channel_id),
                    if image_url.is_some() { " with a picture" } else { "" },
                    if *pin { ", pinned" } else { "" },
                    short(content, 80)
                ),
            ),
            Action::DeleteMessages { channel_id, message_ids } => ("remove", format!("Delete {} messages in #{}", message_ids.len(), n.channel(channel_id))),
            Action::SetServerSecurity { verification_level, explicit_content_filter, default_notifications } => {
                let mut parts = Vec::new();
                if let Some(v) = verification_level {
                    parts.push(format!("verification level to {v}"));
                }
                if let Some(v) = explicit_content_filter {
                    parts.push(format!("media filter to {}", v.replace('_', " ")));
                }
                if let Some(v) = default_notifications {
                    parts.push(format!("default notifications to {v}"));
                }
                ("change", format!("Set the server's {}", if parts.is_empty() { "security (no change)".into() } else { parts.join(", ") }))
            }
            Action::CreateAutomodRule { name, trigger, keywords, block, alert_channel_id, timeout_minutes, .. } => {
                let mut what = Vec::new();
                if *block {
                    what.push("block".to_string());
                }
                if let Some(c) = alert_channel_id {
                    what.push(format!("alert in #{}", n.channel(c)));
                }
                if let Some(m) = timeout_minutes {
                    what.push(format!("time out {}", duration(*m)));
                }
                let t = match trigger.as_str() {
                    "keywords" => format!("{} keyword{}", keywords.len(), if keywords.len() == 1 { "" } else { "s" }),
                    "mention_spam" => "mass mentions".into(),
                    "preset" => "Discord word lists".into(),
                    _ => "suspected spam".into(),
                };
                ("add", format!("AutoMod rule “{name}”: {t}, then {}", what.join(" + ")))
            }
            Action::EditAutomodRule { rule_id, mention_limit, .. } => (
                "change",
                match mention_limit {
                    Some(l) => format!("AutoMod rule {rule_id}: max {l} mentions per message"),
                    None => format!("Update AutoMod rule {rule_id}"),
                },
            ),
            Action::DeleteAutomodRule { rule_id } => ("remove", format!("Delete AutoMod rule {rule_id}")),
            Action::DeleteWebhook { webhook_id } => ("remove", format!("Delete webhook {webhook_id}")),
            Action::DeleteInvite { code } => ("remove", format!("Delete invite {}", mask(code))),
            Action::PruneMembers { days } => ("remove", format!("Prune members with no role who were not online for {days} days")),
            Action::SetProgression { enabled, steps, .. } => {
                if !*enabled {
                    return ("change", "Stop unlocking roles by message count".into());
                }
                let list = steps
                    .iter()
                    .map(|s| {
                        let what = if s.label.is_empty() { String::new() } else { format!(" ({})", s.label) };
                        format!("{} messages: {}{what}", s.messages, n.role(&s.add_role))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                ("change", format!("Unlock roles by message count: {list}"))
            }
            Action::TuneSpamGuard { window_secs, timeout_channels, ban_channels, link_ban_channels, exempt_roles, no_ban_roles, .. } => {
                let d = crate::engine::guard::GuardConfig::default();
                let names = |l: &[String]| l.iter().map(|r| n.role(r)).collect::<Vec<_>>().join(", ");
                let mut t = format!(
                    "Spam guard: same message in {} channels within {} s = muted, {}+ = banned ({}+ with a link or picture)",
                    timeout_channels.unwrap_or(d.timeout_channels),
                    window_secs.unwrap_or(d.window_secs),
                    ban_channels.unwrap_or(d.ban_channels),
                    link_ban_channels.unwrap_or(d.link_ban_channels)
                );
                if !exempt_roles.is_empty() {
                    t.push_str(&format!("; never for {}", names(exempt_roles)));
                }
                if !no_ban_roles.is_empty() {
                    t.push_str(&format!("; only muted for {}", names(no_ban_roles)));
                }
                ("change", t)
            }
        }
    }

    /// For tune_spam_guard: the settings the engine should apply (on/off stays the owner's).
    pub fn spam_guard(&self) -> Option<Result<crate::engine::guard::GuardConfig, String>> {
        let Action::TuneSpamGuard { window_secs, timeout_channels, ban_channels, link_ban_channels, timeout_minutes, min_chars, exempt_roles, no_ban_roles } = self else { return None };
        Some((|| {
            let mut c = crate::engine::guard::GuardConfig::default();
            if let Some(x) = window_secs {
                c.window_secs = (*x).clamp(5, 3600);
            }
            if let Some(x) = timeout_channels {
                c.timeout_channels = (*x).max(2);
            }
            if let Some(x) = ban_channels {
                c.ban_channels = (*x).max(2);
            }
            if let Some(x) = link_ban_channels {
                c.link_ban_channels = (*x).max(2);
            }
            if let Some(x) = timeout_minutes {
                c.timeout_minutes = *x;
            }
            if let Some(x) = min_chars {
                c.min_chars = *x;
            }
            c.exempt_roles = exempt_roles.iter().map(|r| id(r)).collect::<Result<_, _>>()?;
            c.no_ban_roles = no_ban_roles.iter().map(|r| id(r)).collect::<Result<_, _>>()?;
            Ok(c)
        })())
    }

    /// For set_progression: the setup the engine should apply (counts are kept by the engine).
    pub fn progression(&self) -> Option<Result<crate::engine::progress::Progression, String>> {
        let Action::SetProgression { enabled, steps, min_chars, cooldown_secs, skip_roles } = self else { return None };
        Some((|| {
            let mut out = crate::engine::progress::Progression { enabled: *enabled, ..Default::default() };
            for s in steps {
                if s.messages == 0 {
                    return Err("A step needs at least 1 message".to_string());
                }
                out.steps.push(crate::engine::progress::Step {
                    messages: s.messages,
                    add_role: id(&s.add_role)?,
                    remove_role: s.remove_role.as_deref().map(id).transpose()?,
                    label: s.label.clone(),
                });
            }
            out.steps.sort_by_key(|s| s.messages);
            if let Some(m) = min_chars {
                out.min_chars = *m;
            }
            if let Some(c) = cooldown_secs {
                out.cooldown_secs = (*c).max(0);
            }
            out.skip_roles = skip_roles.iter().map(|r| id(r)).collect::<Result<_, _>>()?;
            Ok(out)
        })())
    }

    /// Name a later step can use as "new:<name>" to point at what this step creates.
    pub fn created_name(&self) -> Option<&str> {
        match self {
            Action::CreateChannel { name, .. } | Action::CreateRole { name, .. } => Some(name.as_str()),
            _ => None,
        }
    }

    /// Runs the step. `created` receives the id of a channel or role the step creates.
    pub async fn run(&self, http: &Arc<Http>, guild: GuildId, created: &mut Option<String>) -> Result<(), String> {
        let reason = Some("Discord Pilot: plan approved in the app");
        let e = |x: serenity::Error| x.to_string();
        match self {
            Action::SetPermissions { channel_id, target_id, target_is_member, allow, deny, inherit } => {
                let ch = ChannelId::new(id(channel_id)?);
                let target = id(target_id)?;
                let kind = if *target_is_member { PermissionOverwriteType::Member(UserId::new(target)) } else { PermissionOverwriteType::Role(RoleId::new(target)) };
                let current = ch.to_channel(http).await.map_err(e)?.guild().ok_or("Not a server channel")?;
                let (mut a, mut d) = current
                    .permission_overwrites
                    .iter()
                    .find(|o| o.kind == kind)
                    .map(|o| (o.allow, o.deny))
                    .unwrap_or((Permissions::empty(), Permissions::empty()));
                let (pa, pd, pi) = (perms(allow)?, perms(deny)?, perms(inherit)?);
                a = (a | pa) - pd - pi;
                d = (d | pd) - pa - pi;
                if a.is_empty() && d.is_empty() {
                    http.delete_permission(ch, serenity::all::TargetId::new(target), reason).await.map_err(e)
                } else {
                    ch.create_permission(http, PermissionOverwrite { allow: a, deny: d, kind }).await.map_err(e)
                }
            }
            Action::SyncWithCategory { channel_id } => {
                let ch = ChannelId::new(id(channel_id)?);
                let c = ch.to_channel(http).await.map_err(e)?.guild().ok_or("Not a server channel")?;
                let parent = c.parent_id.ok_or("This channel has no category")?;
                let p = parent.to_channel(http).await.map_err(e)?.guild().ok_or("Category not found")?;
                ch.edit(http, EditChannel::new().permissions(p.permission_overwrites.clone())).await.map(|_| ()).map_err(e)
            }
            Action::RenameChannel { channel_id, name } => {
                ChannelId::new(id(channel_id)?).edit(http, EditChannel::new().name(name.clone())).await.map(|_| ()).map_err(e)
            }
            Action::SetTopic { channel_id, topic } => {
                ChannelId::new(id(channel_id)?).edit(http, EditChannel::new().topic(topic.clone())).await.map(|_| ()).map_err(e)
            }
            Action::SetSlowmode { channel_id, seconds } => {
                ChannelId::new(id(channel_id)?).edit(http, EditChannel::new().rate_limit_per_user(*seconds)).await.map(|_| ()).map_err(e)
            }
            Action::MoveChannel { channel_id, category_id, position } => {
                let mut b = EditChannel::new();
                if let Some(c) = category_id {
                    b = b.category(Some(ChannelId::new(id(c)?)));
                }
                if let Some(p) = position {
                    b = b.position(*p);
                }
                ChannelId::new(id(channel_id)?).edit(http, b).await.map(|_| ()).map_err(e)
            }
            Action::CreateChannel { name, kind, category_id, topic } => {
                let k = match kind.as_deref().unwrap_or("text") {
                    "voice" => ChannelType::Voice,
                    "announcement" | "news" => ChannelType::News,
                    "forum" => ChannelType::Forum,
                    "category" => ChannelType::Category,
                    "stage" => ChannelType::Stage,
                    _ => ChannelType::Text,
                };
                let mut b = CreateChannel::new(name.clone()).kind(k);
                if let Some(c) = category_id {
                    b = b.category(ChannelId::new(id(c)?));
                }
                if let Some(t) = topic {
                    b = b.topic(t.clone());
                }
                let ch = guild.create_channel(http, b).await.map_err(e)?;
                *created = Some(ch.id.to_string());
                Ok(())
            }
            Action::DeleteChannel { channel_id } => ChannelId::new(id(channel_id)?).delete(http).await.map(|_| ()).map_err(e),
            Action::CreateRole { name, color, permissions, hoist, mentionable } => {
                let mut b = EditRole::new().name(name.clone()).permissions(perms(permissions)?).hoist(*hoist).mentionable(*mentionable);
                if let Some(c) = color {
                    b = b.colour(colour(c)?);
                }
                let r = guild.create_role(http, b).await.map_err(e)?;
                *created = Some(r.id.to_string());
                Ok(())
            }
            Action::EditRole { role_id, name, color, add_permissions, remove_permissions } => {
                let rid = RoleId::new(id(role_id)?);
                let roles = guild.roles(http).await.map_err(e)?;
                let current = roles.get(&rid).ok_or("Role not found")?;
                let mut b = EditRole::new().permissions((current.permissions | perms(add_permissions)?) - perms(remove_permissions)?);
                if let Some(x) = name {
                    b = b.name(x.clone());
                }
                if let Some(c) = color {
                    b = b.colour(colour(c)?);
                }
                guild.edit_role(http, rid, b).await.map(|_| ()).map_err(e)
            }
            Action::DeleteRole { role_id } => guild.delete_role(http, RoleId::new(id(role_id)?)).await.map_err(e),
            Action::AddRole { user_id, role_id } => {
                http.add_member_role(guild, UserId::new(id(user_id)?), RoleId::new(id(role_id)?), reason).await.map_err(e)
            }
            Action::RemoveRole { user_id, role_id } => {
                http.remove_member_role(guild, UserId::new(id(user_id)?), RoleId::new(id(role_id)?), reason).await.map_err(e)
            }
            Action::SetNickname { user_id, nickname } => {
                let b = EditMember::new().nickname(nickname.clone().unwrap_or_default());
                guild.edit_member(http, UserId::new(id(user_id)?), b).await.map(|_| ()).map_err(e)
            }
            Action::Timeout { user_id, minutes } => {
                let until = chrono::Utc::now() + chrono::Duration::minutes((*minutes).min(40_320) as i64);
                let ts = Timestamp::from_unix_timestamp(until.timestamp()).map_err(|x| x.to_string())?;
                let b = EditMember::new().disable_communication_until_datetime(ts);
                guild.edit_member(http, UserId::new(id(user_id)?), b).await.map(|_| ()).map_err(e)
            }
            Action::RemoveTimeout { user_id } => {
                guild.edit_member(http, UserId::new(id(user_id)?), EditMember::new().enable_communication()).await.map(|_| ()).map_err(e)
            }
            Action::Kick { user_id, reason: r } => {
                guild.kick_with_reason(http, UserId::new(id(user_id)?), r.as_deref().unwrap_or("Discord Pilot")).await.map_err(e)
            }
            Action::Ban { user_id, delete_message_days, reason: r } => guild
                .ban_with_reason(http, UserId::new(id(user_id)?), (*delete_message_days).min(7), r.as_deref().unwrap_or("Discord Pilot"))
                .await
                .map_err(e),
            // Applied by the engine itself (see Engine::approve_plan), nothing to do on Discord.
            Action::SetProgression { .. } | Action::TuneSpamGuard { .. } => Ok(()),
            Action::SendMessage { .. } => {
                // Owner's rule: the bot never posts under its own name. Messages are drafted
                // by Claude and posted by the owner from their own account.
                Err("Pilot never posts messages under its own name. Post this text yourself.".into())
            }
            #[allow(unreachable_patterns)]
            Action::SendMessage { channel_id, content, image_url, pin } => {
                use serenity::all::{CreateAttachment, CreateMessage};
                let ch = ChannelId::new(id(channel_id)?);
                let mut b = CreateMessage::new().content(content.clone());
                if let Some(u) = image_url {
                    if !u.starts_with("https://") {
                        return Err("The picture must be an https:// link".into());
                    }
                    b = b.add_file(CreateAttachment::url(http, u).await.map_err(e)?);
                }
                let m = ch.send_message(http, b).await.map_err(e)?;
                if *pin {
                    m.pin(http).await.map_err(e)?;
                }
                Ok(())
            }
            Action::DeleteMessages { channel_id, message_ids } => {
                let ch = ChannelId::new(id(channel_id)?);
                let ids: Vec<serenity::all::MessageId> = message_ids.iter().filter_map(|m| m.parse::<u64>().ok()).map(serenity::all::MessageId::new).collect();
                // Discord only bulk-deletes messages younger than 14 days; older ones go one by one.
                let limit = chrono::Utc::now().timestamp() - 13 * 86_400;
                let (recent, old): (Vec<_>, Vec<_>) = ids.into_iter().partition(|m| m.created_at().unix_timestamp() > limit);
                for chunk in recent.chunks(100) {
                    if chunk.len() == 1 {
                        ch.delete_message(http, chunk[0]).await.map_err(e)?;
                    } else {
                        ch.delete_messages(http, chunk.to_vec()).await.map_err(e)?;
                    }
                }
                for m in old {
                    ch.delete_message(http, m).await.map_err(e)?;
                }
                Ok(())
            }
            Action::SetServerSecurity { verification_level, explicit_content_filter, default_notifications } => {
                use serenity::all::{DefaultMessageNotificationLevel, EditGuild, ExplicitContentFilter, VerificationLevel};
                let mut b = EditGuild::new().audit_log_reason("Discord Pilot: plan approved in the app");
                if let Some(v) = verification_level {
                    b = b.verification_level(match v.as_str() {
                        "none" => VerificationLevel::None,
                        "low" => VerificationLevel::Low,
                        "medium" => VerificationLevel::Medium,
                        "high" => VerificationLevel::High,
                        "highest" => VerificationLevel::Higher,
                        o => return Err(format!("Unknown verification level \"{o}\"")),
                    });
                }
                if let Some(v) = explicit_content_filter {
                    b = b.explicit_content_filter(Some(match v.as_str() {
                        "off" => ExplicitContentFilter::None,
                        "no_role" => ExplicitContentFilter::WithoutRole,
                        "all" => ExplicitContentFilter::All,
                        o => return Err(format!("Unknown media filter \"{o}\"")),
                    }));
                }
                if let Some(v) = default_notifications {
                    b = b.default_message_notifications(Some(match v.as_str() {
                        "all" => DefaultMessageNotificationLevel::All,
                        "mentions" => DefaultMessageNotificationLevel::Mentions,
                        o => return Err(format!("Unknown notification level \"{o}\"")),
                    }));
                }
                guild.edit(http, b).await.map(|_| ()).map_err(e)
            }
            Action::CreateAutomodRule {
                name,
                trigger,
                keywords,
                regex,
                allow,
                presets,
                mention_limit,
                block,
                block_message,
                alert_channel_id,
                timeout_minutes,
                exempt_roles,
                exempt_channels,
            } => {
                use serenity::all::automod::{Action as AmAction, EventType, KeywordPresetType, Trigger};
                use serenity::all::EditAutoModRule;
                let t = match trigger.as_str() {
                    "spam" => Trigger::Spam,
                    "mention_spam" => Trigger::MentionSpam { mention_total_limit: mention_limit.unwrap_or(5).clamp(1, 50) },
                    "keywords" => Trigger::Keyword { strings: keywords.clone(), regex_patterns: regex.clone(), allow_list: allow.clone() },
                    "preset" => Trigger::KeywordPreset {
                        presets: presets
                            .iter()
                            .map(|p| match p.as_str() {
                                "profanity" => Ok(KeywordPresetType::Profanity),
                                "sexual_content" => Ok(KeywordPresetType::SexualContent),
                                "slurs" => Ok(KeywordPresetType::Slurs),
                                o => Err(format!("Unknown word list \"{o}\"")),
                            })
                            .collect::<Result<Vec<_>, _>>()?,
                        allow_list: allow.clone(),
                    },
                    o => return Err(format!("Unknown AutoMod trigger \"{o}\"")),
                };
                let mut acts = Vec::new();
                if *block {
                    acts.push(AmAction::BlockMessage { custom_message: block_message.clone() });
                }
                if let Some(c) = alert_channel_id {
                    acts.push(AmAction::Alert(ChannelId::new(id(c)?)));
                }
                if let Some(m) = timeout_minutes {
                    acts.push(AmAction::Timeout(std::time::Duration::from_secs((*m as u64).min(40_320) * 60)));
                }
                if acts.is_empty() {
                    return Err("An AutoMod rule needs at least one action".into());
                }
                let roles = exempt_roles.iter().map(|r| id(r).map(RoleId::new)).collect::<Result<Vec<_>, _>>()?;
                let chans = exempt_channels.iter().map(|c| id(c).map(ChannelId::new)).collect::<Result<Vec<_>, _>>()?;
                let b = EditAutoModRule::new()
                    .name(name.clone())
                    .event_type(EventType::MessageSend)
                    .trigger(t)
                    .actions(acts)
                    .exempt_roles(roles)
                    .exempt_channels(chans)
                    .enabled(true);
                guild.create_automod_rule(http, b).await.map(|_| ()).map_err(e)
            }
            Action::EditAutomodRule { rule_id, name, mention_limit, exempt_roles, exempt_channels, enabled } => {
                use serenity::all::automod::Trigger;
                use serenity::all::EditAutoModRule;
                let mut b = EditAutoModRule::new();
                if let Some(x) = name {
                    b = b.name(x.clone());
                }
                if let Some(l) = mention_limit {
                    b = b.trigger(Trigger::MentionSpam { mention_total_limit: (*l).clamp(1, 50) });
                }
                if let Some(r) = exempt_roles {
                    b = b.exempt_roles(r.iter().map(|x| id(x).map(RoleId::new)).collect::<Result<Vec<_>, _>>()?);
                }
                if let Some(c) = exempt_channels {
                    b = b.exempt_channels(c.iter().map(|x| id(x).map(ChannelId::new)).collect::<Result<Vec<_>, _>>()?);
                }
                if let Some(en) = enabled {
                    b = b.enabled(*en);
                }
                guild.edit_automod_rule(http, id(rule_id)?, b).await.map(|_| ()).map_err(e)
            }
            Action::DeleteAutomodRule { rule_id } => guild.delete_automod_rule(http, id(rule_id)?).await.map_err(e),
            Action::DeleteWebhook { webhook_id } => {
                http.delete_webhook(serenity::all::WebhookId::new(id(webhook_id)?), reason).await.map_err(e)
            }
            Action::DeleteInvite { code } => http.delete_invite(code, reason).await.map(|_| ()).map_err(e),
            Action::PruneMembers { days } => http.start_guild_prune(guild, (*days).clamp(1, 30), reason).await.map(|_| ()).map_err(e),
        }
    }
}

/// Replaces every "new:<name>" string in the step with the id created earlier in the plan.
pub fn resolve_new_ids(a: &Action, created: &std::collections::HashMap<String, String>) -> Action {
    if created.is_empty() {
        return a.clone();
    }
    fn walk(v: &mut serde_json::Value, created: &std::collections::HashMap<String, String>) {
        match v {
            serde_json::Value::String(s) => {
                if let Some(id) = created.get(s.as_str()) {
                    *s = id.clone();
                }
            }
            serde_json::Value::Array(xs) => xs.iter_mut().for_each(|x| walk(x, created)),
            serde_json::Value::Object(m) => m.values_mut().for_each(|x| walk(x, created)),
            _ => {}
        }
    }
    let Ok(mut v) = serde_json::to_value(a) else { return a.clone() };
    walk(&mut v, created);
    serde_json::from_value(v).unwrap_or_else(|_| a.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_ids_are_resolved() {
        let mut m = std::collections::HashMap::new();
        m.insert("new:general".to_string(), "123".to_string());
        let a = Action::SetTopic { channel_id: "new:general".into(), topic: "new:general stays".into() };
        match resolve_new_ids(&a, &m) {
            Action::SetTopic { channel_id, topic } => {
                assert_eq!(channel_id, "123");
                assert_eq!(topic, "new:general stays");
            }
            _ => panic!(),
        }
    }
}

fn mask(code: &str) -> String {
    let keep: String = code.chars().take(3).collect();
    format!("{keep}…")
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        s.chars().take(n - 1).collect::<String>() + "…"
    } else {
        s.to_string()
    }
}

fn duration(min: u32) -> String {
    if min % 1440 == 0 {
        format!("{} day{}", min / 1440, if min / 1440 > 1 { "s" } else { "" })
    } else if min % 60 == 0 {
        format!("{} hour{}", min / 60, if min / 60 > 1 { "s" } else { "" })
    } else {
        format!("{min} minutes")
    }
}
