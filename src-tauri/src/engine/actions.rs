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
    SendMessage { channel_id: String, content: String },
    DeleteMessages { channel_id: String, message_ids: Vec<String> },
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
            Action::SendMessage { channel_id, content } => ("add", format!("Post in #{}: “{}”", n.channel(channel_id), short(content, 80))),
            Action::DeleteMessages { channel_id, message_ids } => ("remove", format!("Delete {} messages in #{}", message_ids.len(), n.channel(channel_id))),
        }
    }

    pub async fn run(&self, http: &Arc<Http>, guild: GuildId) -> Result<(), String> {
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
                guild.create_channel(http, b).await.map(|_| ()).map_err(e)
            }
            Action::DeleteChannel { channel_id } => ChannelId::new(id(channel_id)?).delete(http).await.map(|_| ()).map_err(e),
            Action::CreateRole { name, color, permissions, hoist, mentionable } => {
                let mut b = EditRole::new().name(name.clone()).permissions(perms(permissions)?).hoist(*hoist).mentionable(*mentionable);
                if let Some(c) = color {
                    b = b.colour(colour(c)?);
                }
                guild.create_role(http, b).await.map(|_| ()).map_err(e)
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
            Action::SendMessage { channel_id, content } => ChannelId::new(id(channel_id)?).say(http, content).await.map(|_| ()).map_err(e),
            Action::DeleteMessages { channel_id, message_ids } => {
                let ch = ChannelId::new(id(channel_id)?);
                let ids: Vec<serenity::all::MessageId> = message_ids.iter().filter_map(|m| m.parse::<u64>().ok()).map(serenity::all::MessageId::new).collect();
                for chunk in ids.chunks(100) {
                    if chunk.len() == 1 {
                        ch.delete_message(http, chunk[0]).await.map_err(e)?;
                    } else {
                        ch.delete_messages(http, chunk.to_vec()).await.map_err(e)?;
                    }
                }
                Ok(())
            }
        }
    }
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
