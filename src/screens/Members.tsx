import { useEffect, useState } from "react";
import { useDataSource, useQuery, type Activity, type Member, type MemberStatus } from "../data";
import { useApp } from "../lib/app-state";
import { fmt, initials, lastSeen } from "../lib/format";
import { Icon } from "../components/Icon";
import { Skeleton } from "../components/Charts";

const SEG_COLOR: Record<Activity, string> = { active: "#8B7BFF", quiet: "#2BAA9E", unseen: "#3E3A72", flagged: "#FF7A93" };
const STATUS: Record<MemberStatus, [string, string]> = {
  active: ["Active", ""],
  quiet: ["Quiet", ""],
  unseen: ["Unknown", "muted"],
  flagged: ["Flagged", "bad"],
  protected: ["Protected", "good"],
};
const PAGE = 50;

export function MembersScreen() {
  const ds = useDataSource();
  const { serverId } = useApp();
  const [seg, setSeg] = useState<Activity | "all">("all");
  const [search, setSearch] = useState("");
  const [rows, setRows] = useState<Member[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [selected, setSelected] = useState<Set<string>>(new Set());

  const breakdown = useQuery((d) => d.activity(serverId), [serverId]);
  const roles = useQuery((d) => d.roles(serverId), [serverId]);
  const roleById = new Map(roles.data?.map((r) => [r.id, r]) ?? []);

  useEffect(() => {
    let alive = true;
    setLoading(true);
    const t = setTimeout(() => {
      ds.members(serverId, { activity: seg, search, offset: 0, limit: PAGE }).then((p) => {
        if (!alive) return;
        setRows(p.items);
        setTotal(p.total);
        setLoading(false);
      });
    }, 150);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [ds, serverId, seg, search]);

  const more = async () => {
    const p = await ds.members(serverId, { activity: seg, search, offset: rows.length, limit: PAGE });
    setRows((r) => [...r, ...p.items]);
  };

  const toggle = (id: string) =>
    setSelected((s) => {
      const n = new Set(s);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });

  const b = breakdown.data;
  const coverage = b ? new Date(b.coverageSince).toLocaleDateString("en-US", { month: "short", year: "numeric" }) : "…";

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1 className="h1">Members &amp; roles</h1>
          <p className="lede">
            {b ? `${fmt(b.total)} members. ` : ""}Activity is what the bot has seen since {coverage}: quiet does not mean suspect.
          </p>
        </div>
      </header>

      <section className="sec" aria-label="Members by activity">
        {b ? (
          <>
            <div className="stackbar">
              {b.segments.map((s) => (
                <button
                  key={s.id}
                  aria-label={`${s.label}: ${fmt(s.count)}`}
                  onClick={() => setSeg(s.id)}
                  style={{ flex: Math.max(s.count, 900), background: SEG_COLOR[s.id], opacity: seg === "all" || seg === s.id ? 1 : 0.3 }}
                />
              ))}
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div className="seg" role="tablist" aria-label="Filter members">
                {[{ id: "all" as const, label: "All", count: b.total }, ...b.segments].map((s) => (
                  <button key={s.id} role="tab" aria-selected={seg === s.id} onClick={() => setSeg(s.id)}>
                    {s.id !== "all" && <span className="dot" style={{ background: SEG_COLOR[s.id] }} />}
                    {s.label}
                    <span className="num muted">{fmt(s.count)}</span>
                  </button>
                ))}
              </div>
            </div>
          </>
        ) : (
          <Skeleton h={50} />
        )}
      </section>

      <section className="sec">
        <div className="row">
          <label className="field" style={{ flex: "1 1 200px", maxWidth: 280 }}>
            <Icon name="search" size={13} stroke="#9A94C9" />
            <input aria-label="Find a member" placeholder="Find a member" value={search} onChange={(e) => setSearch(e.target.value)} />
          </label>
          <span style={{ flex: 1 }} />
          {selected.size > 0 && <span className="muted">{selected.size} selected</span>}
          <button className="btn" disabled={!selected.size}>
            Add role
          </button>
          <button className="btn" disabled={!selected.size}>
            Time out
          </button>
          <button className="btn danger" disabled={!selected.size}>
            Kick
          </button>
        </div>
        <div className="table-wrap" style={{ maxHeight: 460 }}>
          <table className="t">
            <thead>
              <tr>
                <th scope="col" style={{ width: 36 }}>
                  <span className="sr-only">Select</span>
                </th>
                <th scope="col">Member</th>
                <th scope="col">Top role</th>
                <th scope="col">Joined</th>
                <th scope="col">Last message</th>
                <th scope="col">Status</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((m) => {
                const role = roleById.get(m.topRoleId);
                const [label, tone] = STATUS[m.status];
                return (
                  <tr key={m.id}>
                    <td>
                      <input
                        type="checkbox"
                        aria-label={`Select ${m.name}`}
                        checked={selected.has(m.id)}
                        onChange={() => toggle(m.id)}
                        disabled={m.status === "protected"}
                        style={{ width: 14, height: 14, accentColor: "#8B7BFF", display: "block" }}
                      />
                    </td>
                    <th scope="row">
                      <span className="who">
                        <span className="avatar" style={{ background: m.avatarColor }}>
                          {initials(m.name)}
                        </span>
                        {m.name}
                      </span>
                    </th>
                    <td>
                      <span className="who" style={{ gap: 6 }}>
                        <span className="dot" style={{ background: role?.color }} />
                        {role?.name}
                      </span>
                    </td>
                    <td className="num muted">{m.joinedAt.slice(0, 4)}</td>
                    <td className="muted">{lastSeen(m.lastMessageAt)}</td>
                    <td className={tone}>
                      {label}
                      {m.flagReason ? ` · ${m.flagReason}` : ""}
                    </td>
                  </tr>
                );
              })}
              {!loading && rows.length === 0 && (
                <tr>
                  <td colSpan={6} className="muted">
                    Nobody matches.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        <div className="row" style={{ justifyContent: "space-between" }}>
          <span className="muted num" style={{ fontSize: 12 }}>
            {loading ? "Loading…" : `${fmt(rows.length)} of ${fmt(total)} (demo sample)`}
          </span>
          {rows.length < total && (
            <button className="btn ghost" onClick={() => void more()}>
              Load more
            </button>
          )}
        </div>
      </section>

      <section className="sec">
        <div className="sec-head">
          <h2 className="h2">Role ladder</h2>
          <span className="muted">Higher roles manage the ones below</span>
        </div>
        <ol className="ladder">
          {roles.data?.map((r) => (
            <li key={r.id} style={r.isBot ? { boxShadow: "inset 0 0 0 1px var(--line-2)" } : undefined}>
              <span className="n num">{r.position}</span>
              <span className="dot" style={{ background: r.color }} />
              <span style={{ flex: 1 }}>{r.name}</span>
              <span className="num muted">{fmt(r.members)}</span>
            </li>
          ))}
        </ol>
      </section>
    </div>
  );
}
