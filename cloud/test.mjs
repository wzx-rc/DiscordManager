import { DatabaseSync } from "node:sqlite";
import fs from "node:fs";
import worker from "./worker.js";
const db = new DatabaseSync(":memory:");
db.exec(fs.readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
const D1 = { prepare(sql) { let args = []; const st = { bind(...a) { args = a; return st; },
  async first() { return db.prepare(sql).get(...args) ?? null; },
  async all() { return { results: db.prepare(sql).all(...args) }; },
  async run() { const r = db.prepare(sql).run(...args); return { meta: { changes: Number(r.changes) } }; } }; return st; },
  async batch(list) { for (const s of list) await s.run(); } };
let calls = [];
let msgs = { "10": [], "11": [], "12": [] };
globalThis.fetch = async (url, init) => {
  const u = url.replace("https://discord.com/api/v10", ""); calls.push(init.method + " " + u);
  const j = (x) => new Response(JSON.stringify(x), { status: 200 });
  if (u.includes("/threads/active")) return j({ threads: [] });
  let m = u.match(/^\/channels\/(\d+)\/messages\?limit=1/); if (m) return j([{ id: "1000" }]);
  m = u.match(/^\/channels\/(\d+)\/messages\?after=(\d+)/); if (m) return j(msgs[m[1]].filter(x => BigInt(x.id) > BigInt(m[2])).reverse());
  if (u.match(/^\/guilds\/\d+\/members\/\d+$/) && init.method === "GET") return j({ roles: u.endsWith("/2") ? ["TRUST"] : [] });
  return new Response(null, { status: 204 });
};
const env = { DB: D1, DISCORD_TOKEN: "x", GUILD_ID: "1", WATCH_CHANNELS: "10,11,12", TRUSTED_ROLES: "TRUST", EXEMPT_ROLES: "ADMIN", NO_BAN_ROLES: "TRUST", STEP1_ROLE: "R5", STEP2_ROLE: "R15", DRY_RUN: process.argv[2] || "true" };
const run = async () => { let p; await worker.scheduled({}, env, { waitUntil: (x) => (p = x) }); await p; };
await run(); // init cursors
const t0 = Date.parse("2026-12-18T14:00:00Z"); let id = 2000;
const post = (ch, user, content, s) => msgs[ch].push({ id: String(id++), type: 0, author: { id: user, username: "u" + user }, content, attachments: [], timestamp: new Date(t0 + s * 1000).toISOString(), channel_id: ch });
for (let i = 0; i < 6; i++) post("10", "7", "hello there " + i, i * 70);
post("10", "9", "Check my channel https://youtube.com/@x", 1000); post("11", "9", "Check my channel https://youtube.com/@x", 1002); post("12", "9", "Check my channel https://youtube.com/@x", 1004);
post("10", "2", "same news for all of you", 1100); post("11", "2", "same news for all of you", 1101); post("12", "2", "same news for all of you", 1102);
await run();
console.log(db.prepare("SELECT kind, user, detail, dry FROM log").all());
console.log(calls.filter(c => !c.startsWith("GET")));
console.log(db.prepare("SELECT k, v FROM state").all());
