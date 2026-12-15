const nf = new Intl.NumberFormat("en-US");
export const fmt = (n: number) => nf.format(n);

export function shortDate(iso: string) {
  return new Date(iso + (iso.length === 10 ? "T12:00:00Z" : "")).toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" });
}

const TODAY = new Date("2026-12-12T12:00:00Z").getTime();

/** "Today", "3 days ago", "Feb 2025", or "None seen" */
export function lastSeen(iso?: string) {
  if (!iso) return "None seen";
  const d = new Date(iso + "T12:00:00Z");
  const days = Math.round((TODAY - d.getTime()) / 86400000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 30) return `${days} days ago`;
  return d.toLocaleDateString("en-US", { month: "short", year: "numeric", timeZone: "UTC" });
}

export const initials = (name: string) => name.replace(/[^a-z0-9]/gi, "").slice(0, 2).toUpperCase() || "??";

// Small caps used by the channel formatting styles.
const SC: Record<string, string> = { a: "ᴀ", b: "ʙ", c: "ᴄ", d: "ᴅ", e: "ᴇ", f: "ꜰ", g: "ɢ", h: "ʜ", i: "ɪ", j: "ᴊ", k: "ᴋ", l: "ʟ", m: "ᴍ", n: "ɴ", o: "ᴏ", p: "ᴘ", q: "ǫ", r: "ʀ", s: "ꜱ", t: "ᴛ", u: "ᴜ", v: "ᴠ", w: "ᴡ", y: "ʏ", z: "ᴢ" };
export const smallCaps = (t: string) => t.toLowerCase().split("").map((c) => SC[c] ?? c).join("");
