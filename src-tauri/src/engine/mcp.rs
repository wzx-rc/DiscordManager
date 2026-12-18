//! Local MCP server (Streamable HTTP, JSON responses) so Claude on this PC can
//! read the server and propose plans. Plans still need approval in the app.
//!
//! Listens on 127.0.0.1 only and requires the bearer token shown in Settings.

use super::model::{MemberQuery, PlanDraft};
use super::Engine;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};

pub const BASE_PORT: u16 = 47823;
static URL: OnceLock<String> = OnceLock::new();

pub fn url() -> Option<String> {
    URL.get().cloned()
}

pub fn start(engine: Arc<Engine>) {
    tauri::async_runtime::spawn(async move {
        for port in BASE_PORT..BASE_PORT + 10 {
            let Ok(listener) = tokio::net::TcpListener::bind(("127.0.0.1", port)).await else { continue };
            let _ = URL.set(format!("http://127.0.0.1:{port}/mcp"));
            let app = Router::new().route("/mcp", post(handle).get(no_stream).delete(no_stream)).with_state(engine);
            let _ = axum::serve(listener, app).await;
            return;
        }
    });
}

async fn no_stream() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

fn rpc_result(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

async fn handle(State(engine): State<Arc<Engine>>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    // DNS-rebinding guard: browsers send an Origin header, local MCP clients do not.
    if let Some(origin) = headers.get("origin").and_then(|o| o.to_str().ok()) {
        if !(origin.starts_with("http://127.0.0.1") || origin.starts_with("http://localhost")) {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    let expected = format!("Bearer {}", engine.mcp_token());
    let ok = headers.get("authorization").and_then(|v| v.to_str().ok()).map(|v| v == expected).unwrap_or(false);
    if !ok {
        return (StatusCode::UNAUTHORIZED, "Missing or wrong Discord Pilot token (see Settings in the app)").into_response();
    }

    if let Some(batch) = body.as_array() {
        let mut out = vec![];
        for msg in batch {
            if let Some(r) = one(&engine, msg).await {
                out.push(r);
            }
        }
        return if out.is_empty() { StatusCode::ACCEPTED.into_response() } else { Json(Value::Array(out)).into_response() };
    }
    match one(&engine, &body).await {
        Some(r) => Json(r).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

async fn one(engine: &Arc<Engine>, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned()?; // notifications get no answer
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    Some(match method {
        "initialize" => {
            let version = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or("2025-06-18").to_string();
            rpc_result(
                &id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "discord-pilot", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Discord Pilot controls the user's Discord server through a bot. Read with the get_/list_ tools. To change anything, call propose_plan: the user approves it in the Discord Pilot app, then it runs. Check pending requests typed in the app with get_requests and answer each one with propose_plan(requestId=...). Use real ids from list_channels / list_roles / list_members."
                }),
            )
        }
        "ping" => rpc_result(&id, json!({})),
        "tools/list" => rpc_result(&id, json!({ "tools": tools() })),
        "tools/call" => {
            let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match call(engine, name, args).await {
                Ok(v) => rpc_result(&id, json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }] })),
                Err(e) => rpc_result(&id, json!({ "content": [{ "type": "text", "text": e }], "isError": true })),
            }
        }
        _ => rpc_error(&id, -32601, "Method not found"),
    })
}

fn ser<T: serde::Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

async fn call(engine: &Arc<Engine>, name: &str, a: Value) -> Result<Value, String> {
    let s = |k: &str| a.get(k).and_then(|v| v.as_str()).map(|x| x.to_string());
    let n = |k: &str| a.get(k).and_then(|v| v.as_i64());
    match name {
        "get_status" => ser(json!({ "engine": engine.info(), "server": engine.servers() })),
        "get_overview" => ser(engine.overview(n("days").unwrap_or(30))?),
        "list_channels" => ser(engine.channels()?),
        "get_permissions" => ser(engine.permissions(&s("channelId").ok_or("channelId is required")?)?),
        "list_roles" => ser(json!({ "everyonePermissions": engine.everyone_permissions()?, "roles": engine.roles()? })),
        "get_security" => engine.security().await,
        "get_progression" => Ok(engine.progression()),
        "get_spam_guard" => ser(engine.spam_guard()),
        "prune_count" => engine.prune_count(n("days").unwrap_or(30) as u8).await,
        "list_members" => ser(engine.members(MemberQuery {
            activity: s("activity"),
            search: s("search"),
            offset: n("offset").map(|x| x as usize),
            limit: n("limit").map(|x| x as usize),
        })?),
        "get_activity" => ser(engine.activity()?),
        "read_messages" => engine.recent_messages(&s("channelId").ok_or("channelId is required")?, n("limit").unwrap_or(30) as u8).await,
        "get_requests" => ser(engine.requests()),
        "list_plans" => ser(engine.plans().into_iter().take(20).collect::<Vec<_>>()),
        "get_flight_log" => ser(engine.log().into_iter().take(30).collect::<Vec<_>>()),
        "propose_plan" => {
            let draft: PlanDraft = serde_json::from_value(a).map_err(|e| format!("Bad plan: {e}"))?;
            let p = engine.create_plan(draft)?;
            ser(json!({ "planId": p.id, "status": "waiting for approval in the Discord Pilot app", "steps": p.ops, "irreversible": p.irreversible }))
        }
        "withdraw_plan" => {
            engine.reject_plan(&s("planId").ok_or("planId is required")?)?;
            ser(json!({ "withdrawn": true }))
        }
        "take_snapshot" => ser(engine.snapshot(&s("reason").unwrap_or_else(|| "Asked by Claude".into()))?),
        "list_snapshots" => ser(engine.snapshots()),
        _ => Err(format!("Unknown tool {name}")),
    }
}

fn tools() -> Value {
    let obj = |props: Value, req: Vec<&str>| json!({ "type": "object", "properties": props, "required": req });
    let action_schema = json!({
        "type": "object",
        "description": "One step. Field `type` is one of: set_permissions {channel_id, target_id (role id, or the server id for @everyone), target_is_member?, allow[], deny[], inherit[] (names: view, send, mentionEveryone, embedLinks, attachFiles, manageMessages, or any Discord name like MANAGE_CHANNELS)}, sync_with_category {channel_id}, rename_channel {channel_id, name}, set_topic {channel_id, topic}, set_slowmode {channel_id, seconds}, move_channel {channel_id, category_id?, position?}, create_channel {name, kind? (text|voice|announcement|forum|category), category_id?, topic?}, delete_channel {channel_id}, create_role {name, color? (#hex), permissions[], hoist?, mentionable?}, edit_role {role_id, name?, color?, add_permissions[], remove_permissions[]}, delete_role {role_id}, add_role {user_id, role_id}, remove_role {user_id, role_id}, set_nickname {user_id, nickname?}, timeout {user_id, minutes}, remove_timeout {user_id}, kick {user_id, reason?}, ban {user_id, delete_message_days?, reason?}, send_message (DISABLED: the owner forbids the bot from posting under its own name; give message drafts to the user as text instead), delete_messages {channel_id, message_ids[]}, set_server_security {verification_level? (none|low|medium|high|highest), explicit_content_filter? (off|no_role|all), default_notifications? (all|mentions)}, create_automod_rule {name, trigger (spam|mention_spam|keywords|preset), keywords[] (with * wildcards), regex[], allow[], presets[] (profanity|sexual_content|slurs), mention_limit?, block? (default true), block_message?, alert_channel_id?, timeout_minutes? (keywords only), exempt_roles[], exempt_channels[]}, edit_automod_rule {rule_id, name?, mention_limit?, exempt_roles[]?, exempt_channels[]?, enabled?}, delete_automod_rule {rule_id}, delete_webhook {webhook_id}, delete_invite {code}, prune_members {days (1-30): kicks members with no role offline that long}, set_progression {enabled? (default true), steps[] {messages, add_role, remove_role?, label?}, min_chars? (default 3), cooldown_secs? (default 60), skip_roles[]}: the app counts each member's messages (from the moment it is turned on; short messages and more than one per cooldown don't count) and gives a step's role when reached, e.g. 5 messages -> a role allowed to attach files, 15 -> a role exempt from the AutoMod link rule. Counting runs while the app is open, with catch-up at launch. tune_spam_guard {window_secs? (60), timeout_channels? (2), ban_channels? (3), link_ban_channels? (2: when the message holds a link or picture), timeout_minutes? (60), min_chars? (10, text-only messages), exempt_roles[] (never touched), no_ban_roles[] (muted, never banned)}: the spam guard catches one member posting the same text, link or picture in several channels; it deletes the copies and mutes, or bans and deletes their last 24 h. Only the owner switches it on or off in the app's Settings; this action only tunes it. All ids are strings.",
        "properties": { "type": { "type": "string" } },
        "required": ["type"],
        "additionalProperties": true
    });
    json!([
        { "name": "get_status", "description": "Connection state, bot and server.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "get_overview", "description": "Key numbers, messages per day, busiest channels, hour x weekday heatmap.", "inputSchema": obj(json!({ "days": { "type": "integer", "description": "7, 30 or 90" } }), vec![]) },
        { "name": "list_channels", "description": "Categories and channels with ids, kind, topic, and whether permissions are synced with the category.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "get_permissions", "description": "Who can do what in one channel (overwrites per role), with risky ones flagged.", "inputSchema": obj(json!({ "channelId": { "type": "string" } }), vec!["channelId"]) },
        { "name": "get_security", "description": "Server safety settings (verification level, media filter, 2FA, features), AutoMod rules, webhooks, invites and the last 100 audit log entries.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "get_progression", "description": "The message-count unlock setup (set with the set_progression action): steps, roles, and how many members reached each step.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "get_spam_guard", "description": "Spam guard settings (same message in several channels: mute or ban) and whether the owner turned it on.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "prune_count", "description": "How many members a Discord prune would remove: members with no role, offline for `days` (1-30).", "inputSchema": obj(json!({ "days": { "type": "integer", "minimum": 1, "maximum": 30 } }), vec![]) },
        { "name": "list_roles", "description": "Roles from top to bottom with member counts and server-wide permissions, plus what @everyone can do.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "list_members", "description": "Members with top role, join date, last message and activity (active = wrote in 30 days, quiet, unseen).", "inputSchema": obj(json!({ "activity": { "type": "string", "enum": ["all", "active", "quiet", "unseen"] }, "search": { "type": "string" }, "offset": { "type": "integer" }, "limit": { "type": "integer" } }), vec![]) },
        { "name": "get_activity", "description": "Members split by activity, and since when the bot has data.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "read_messages", "description": "Latest messages of a channel (read live, not stored).", "inputSchema": obj(json!({ "channelId": { "type": "string" }, "limit": { "type": "integer", "maximum": 100 } }), vec!["channelId"]) },
        { "name": "get_requests", "description": "Requests the user typed in the app's Ask Claude box, waiting for a plan.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "list_plans", "description": "Recent plans and their status (pending, running, done, failed, rejected).", "inputSchema": obj(json!({}), vec![]) },
        { "name": "get_flight_log", "description": "What was done on the server, newest first.", "inputSchema": obj(json!({}), vec![]) },
        { "name": "propose_plan", "description": "Propose changes. They show up in the Discord Pilot app and run only after the user approves. A snapshot is taken before running.", "inputSchema": obj(json!({
            "title": { "type": "string", "description": "Short, plain title" },
            "detail": { "type": "string", "description": "One or two sentences on why" },
            "requestId": { "type": "string", "description": "The request this answers, from get_requests" },
            "scope": { "type": "string", "enum": ["overview", "channels", "members", "permissions", "global"] },
            "actions": { "type": "array", "description": "Steps run in order. A later step can point at a channel or role created earlier in the same plan with \"new:<its name>\" in place of an id (e.g. category_id \"new:COMMUNITY\").", "items": action_schema }
        }), vec!["title", "actions"]) },
        { "name": "withdraw_plan", "description": "Withdraw one of your own pending plans that is outdated or replaced, so the user doesn't see duplicates. Only pending plans; never one the user is still deciding on unless you replace it.", "inputSchema": obj(json!({ "planId": { "type": "string" } }), vec!["planId"]) },
        { "name": "take_snapshot", "description": "Save names, topics, permissions and roles now.", "inputSchema": obj(json!({ "reason": { "type": "string" } }), vec![]) },
        { "name": "list_snapshots", "description": "Saved snapshots.", "inputSchema": obj(json!({}), vec![]) }
    ])
}
