// WZX Studio spam watch: a Cloudflare Worker run every minute by a cron trigger.
//
// Each run reads the new messages of the watched channels (and their active
// threads) through the Discord REST API, then:
//  1. counts each member's messages and gives the unlock roles
//     (5 messages -> Rookie: pictures, 15 -> Member: links),
//  2. catches one member posting the same text, link or picture in several channels
//     within a minute: 2 channels = copies deleted + muted 1 h, 3 = banned and their
//     last 24 h of messages deleted. Trusted roles are only muted, Admin never touched.
//
// Only ids, counts and hashes are stored (D1), never message text.
// DRY_RUN = "true" logs what would be done without doing it.
// The bot token is the DISCORD_TOKEN secret, entered by the owner in the dashboard.

const API = "https://discord.com/api/v10";
const UA = "DiscordBot (https://github.com/wzx-rc/DiscordManager, 1.0)";
const MAX_DISCORD_CALLS = 40; // free plan: 50 external subrequests per run
const ROLE_CACHE_SECS = 600;

export default {
  async scheduled(_event, env, ctx) {
    ctx.waitUntil(run(env).catch((e) => log(env, "error", null, null, String(e && e.stack || e))));
  },
  async fetch() {
    return new Response("WZX Studio spam watch. Nothing to see here.", { status: 404 });
  },
};

function cfg(env) {
  const list = (s) => (s || "").split(",").map((x) => x.trim()).filter(Boolean);
  return {
    guild: env.GUILD_ID,
    channels: list(env.WATCH_CHANNELS),
    trusted: list(env.TRUSTED_ROLES), // not counted (already unlocked)
    exempt: list(env.EXEMPT_ROLES), // never touched by the guard
    noBan: list(env.NO_BAN_ROLES), // only muted
    steps: [
      { messages: Number(env.STEP1_MESSAGES || 5), role: env.STEP1_ROLE, label: "images" },
      { messages: Number(env.STEP2_MESSAGES || 15), role: env.STEP2_ROLE, label: "links" },
    ].filter((s) => s.role),
    minChars: Number(env.MIN_CHARS || 3),
    cooldown: Number(env.COOLDOWN_SECS || 60),
    window: Number(env.GUARD_WINDOW_SECS || 60),
    muteAt: Number(env.MUTE_CHANNELS || 2),
    banAt: Number(env.BAN_CHANNELS || 3),
    guardMinChars: Number(env.GUARD_MIN_CHARS || 10),
    muteMinutes: Number(env.MUTE_MINUTES || 60),
    dry: String(env.DRY_RUN || "true") !== "false",
  };
}

// ── Discord REST with a per-run call budget ─────────────────────────────────

class Discord {
  constructor(token) {
    this.token = token;
    this.calls = 0;
    this.limited = false;
  }
  left() {
    return MAX_DISCORD_CALLS - this.calls;
  }
  async req(method, path, body, reason) {
    if (this.calls >= MAX_DISCORD_CALLS || this.limited) throw new Budget();
    this.calls++;
    const headers = { Authorization: `Bot ${this.token}`, "User-Agent": UA };
    if (body !== undefined) headers["Content-Type"] = "application/json";
    if (reason) headers["X-Audit-Log-Reason"] = encodeURIComponent(reason);
    const r = await fetch(API + path, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
    if (r.status === 429) {
      this.limited = true;
      const t = await r.text();
      throw new Error(`Discord rate limit on ${method} ${path}: ${t.slice(0, 200)}`);
    }
    if (r.status === 204) return null;
    const text = await r.text();
    if (!r.ok) {
      const e = new Error(`Discord ${r.status} on ${method} ${path}: ${text.slice(0, 200)}`);
      e.status = r.status;
      throw e;
    }
    return text ? JSON.parse(text) : null;
  }
}
class Budget extends Error {}

// ── D1 helpers ──────────────────────────────────────────────────────────────

const now = () => Math.floor(Date.now() / 1000);

async function getState(env, k) {
  const r = await env.DB.prepare("SELECT v FROM state WHERE k = ?").bind(k).first();
  return r ? r.v : null;
}
async function setState(env, k, v) {
  await env.DB.prepare("INSERT INTO state (k, v) VALUES (?, ?) ON CONFLICT(k) DO UPDATE SET v = excluded.v").bind(k, String(v)).run();
}
async function log(env, kind, user, name, detail, dry = false) {
  await env.DB.prepare("INSERT INTO log (at, kind, user, name, detail, dry) VALUES (?, ?, ?, ?, ?, ?)")
    .bind(now(), kind, user, name, detail, dry ? 1 : 0)
    .run();
}

const bigger = (a, b) => (BigInt(a) > BigInt(b) ? a : b);

// ── The run ─────────────────────────────────────────────────────────────────

async function run(env) {
  const c = cfg(env);
  if (!env.DISCORD_TOKEN) {
    if (!(await getState(env, "warned_no_token"))) {
      await log(env, "setup", null, null, "No DISCORD_TOKEN secret yet: nothing is watched.");
      await setState(env, "warned_no_token", "1");
    }
    return;
  }
  const d = new Discord(env.DISCORD_TOKEN);
  await setState(env, "last_run", new Date().toISOString());

  // Channels to read: the watched ones plus their active threads.
  let sources = [...c.channels];
  const threads = new Set();
  try {
    const t = await d.req("GET", `/guilds/${c.guild}/threads/active`);
    for (const th of t.threads || []) {
      if (c.channels.includes(th.parent_id)) {
        sources.push(th.id);
        threads.add(th.id);
      }
    }
  } catch (e) {
    if (!(e instanceof Budget)) await log(env, "error", null, null, String(e.message || e));
  }

  // New messages since each source's cursor. A new source starts from "now".
  const messages = [];
  for (const ch of sources) {
    if (d.left() < 10) break; // keep calls for the actions
    // A thread is read from its creation; a channel seen for the first time from now.
    const cur = (await getState(env, `cursor:${ch}`)) || (threads.has(ch) ? ch : null);
    try {
      if (!cur) {
        const last = await d.req("GET", `/channels/${ch}/messages?limit=1`);
        await setState(env, `cursor:${ch}`, last && last[0] ? last[0].id : "0");
        continue;
      }
      const batch = await d.req("GET", `/channels/${ch}/messages?after=${cur}&limit=100`);
      for (const m of batch || []) {
        m.channel_id = ch;
        messages.push(m);
      }
    } catch (e) {
      if (e instanceof Budget) break;
      if (e.status === 404 || e.status === 403) {
        await setState(env, `cursor:${ch}`, cur || "0");
        continue;
      }
      await log(env, "error", null, null, String(e.message || e));
    }
  }
  messages.sort((a, b) => (BigInt(a.id) < BigInt(b.id) ? -1 : 1));

  // Process in order; stop when the budget is spent so the rest waits for the next run.
  const done = {};
  for (const m of messages) {
    if (m.author && m.author.bot) {
      done[m.channel_id] = bigger(done[m.channel_id] || "0", m.id);
      continue;
    }
    if (m.type !== 0 && m.type !== 19) {
      done[m.channel_id] = bigger(done[m.channel_id] || "0", m.id);
      continue;
    }
    try {
      await handle(env, d, c, m);
      done[m.channel_id] = bigger(done[m.channel_id] || "0", m.id);
    } catch (e) {
      if (e instanceof Budget || d.limited) break;
      await log(env, "error", m.author && m.author.id, m.author && m.author.username, String(e.message || e));
      done[m.channel_id] = bigger(done[m.channel_id] || "0", m.id);
    }
  }
  for (const [ch, id] of Object.entries(done)) await setState(env, `cursor:${ch}`, id);

  // Housekeeping.
  const t = now();
  await env.DB.batch([
    env.DB.prepare("DELETE FROM recent WHERE at < ?").bind(t - 3600),
    env.DB.prepare("DELETE FROM handled WHERE at < ?").bind(t - 86400),
    env.DB.prepare("DELETE FROM log WHERE at < ?").bind(t - 30 * 86400),
  ]);
}

async function rolesOf(env, d, c, user) {
  const r = await env.DB.prepare("SELECT roles, at FROM roles WHERE user = ?").bind(user).first();
  if (r && now() - r.at < ROLE_CACHE_SECS) return JSON.parse(r.roles);
  let roles = [];
  try {
    const m = await d.req("GET", `/guilds/${c.guild}/members/${user}`);
    roles = m.roles || [];
  } catch (e) {
    if (e instanceof Budget || d.limited) throw e;
    if (e.status !== 404) throw e; // 404: left the server
  }
  await env.DB.prepare("INSERT INTO roles (user, roles, at) VALUES (?, ?, ?) ON CONFLICT(user) DO UPDATE SET roles = excluded.roles, at = excluded.at")
    .bind(user, JSON.stringify(roles), now())
    .run();
  return roles;
}

async function cacheRoles(env, user, roles) {
  await env.DB.prepare("UPDATE roles SET roles = ? WHERE user = ?").bind(JSON.stringify(roles), user).run();
}

async function sha(text) {
  const b = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(b)].slice(0, 12).map((x) => x.toString(16).padStart(2, "0")).join("");
}

async function handle(env, d, c, m) {
  const user = m.author.id;
  const name = m.author.global_name || m.author.username;
  const at = Math.floor(Date.parse(m.timestamp) / 1000);
  const roles = await rolesOf(env, d, c, user);
  const has = (list) => roles.some((r) => list.includes(r));
  const text = (m.content || "").split(/\s+/).filter(Boolean).join(" ").toLowerCase();
  const files = (m.attachments || []).map((a) => `${(a.filename || "").toLowerCase()}:${a.size}`);

  // 1. Spam guard.
  if (!has(c.exempt) && (text || files.length)) {
    const payload = files.length > 0 || text.includes("http");
    if (payload || text.length >= c.guardMinChars) {
      const hash = await sha(text + "|" + files.join(","));
      await env.DB.prepare("INSERT INTO recent (user, hash, ch, msg, at) VALUES (?, ?, ?, ?, ?)").bind(user, hash, m.channel_id, m.id, at).run();
      const same = (await env.DB.prepare("SELECT ch, msg FROM recent WHERE user = ? AND hash = ? AND at >= ? AND at <= ?").bind(user, hash, at - c.window, at + c.window).all()).results;
      const chans = new Set(same.map((s) => s.ch)).size;
      const canBan = !has(c.noBan);
      if (chans >= c.banAt && canBan) {
        if (await firstTime(env, user, hash, "ban")) {
          if (!c.dry) await d.req("PUT", `/guilds/${c.guild}/bans/${user}`, { delete_message_seconds: 86400 }, "Spam watch: same message in several channels");
          await log(env, "ban", user, name, `Same message in ${chans} channels: banned, last 24 h of messages deleted.`, c.dry);
        }
        return;
      }
      if (chans >= c.muteAt) {
        let deleted = 0;
        for (const s of same) {
          if (!s.msg) continue; // already deleted
          if (!c.dry) {
            try {
              await d.req("DELETE", `/channels/${s.ch}/messages/${s.msg}`, undefined, "Spam watch: duplicate message");
              deleted++;
            } catch (e) {
              if (e instanceof Budget || d.limited) throw e;
            }
          } else deleted++;
        }
        // Keep the rows (they still count channels toward a ban), forget the deleted ids.
        await env.DB.prepare("UPDATE recent SET msg = '' WHERE user = ? AND hash = ?").bind(user, hash).run();
        if (await firstTime(env, user, hash, "mute")) {
          const until = new Date(Date.now() + c.muteMinutes * 60000).toISOString();
          if (!c.dry) await d.req("PATCH", `/guilds/${c.guild}/members/${user}`, { communication_disabled_until: until }, "Spam watch: same message in several channels");
          await log(env, "mute", user, name, `Same message in ${chans} channels: ${deleted} copies deleted, muted ${c.muteMinutes} min.`, c.dry);
        } else {
          await log(env, "delete", user, name, `${deleted} more copies deleted.`, c.dry);
        }
        return;
      }
    }
  }

  // 2. Message count unlocks.
  if (has(c.trusted) || !c.steps.length) return;
  const chars = (m.content || "").trim().length;
  if (chars < c.minChars) return;
  const row = await env.DB.prepare("SELECT n, last FROM counts WHERE user = ?").bind(user).first();
  if (row && Math.abs(at - row.last) < c.cooldown) return;
  const n = (row ? row.n : 0) + 1;
  await env.DB.prepare("INSERT INTO counts (user, n, last) VALUES (?, ?, ?) ON CONFLICT(user) DO UPDATE SET n = excluded.n, last = excluded.last").bind(user, n, at).run();
  for (const s of c.steps) {
    if (n >= s.messages && !roles.includes(s.role)) {
      if (!c.dry) await d.req("PUT", `/guilds/${c.guild}/members/${user}/roles/${s.role}`, undefined, `Spam watch: ${s.messages} messages`);
      roles.push(s.role);
      await cacheRoles(env, user, roles);
      await log(env, "unlock", user, name, `Reached ${s.messages} messages: ${s.label} unlocked.`, c.dry);
    }
  }
}

async function firstTime(env, user, hash, kind) {
  const r = await env.DB.prepare("INSERT OR IGNORE INTO handled (user, hash, kind, at) VALUES (?, ?, ?, ?)").bind(user, hash, kind, now()).run();
  return r.meta.changes > 0;
}
