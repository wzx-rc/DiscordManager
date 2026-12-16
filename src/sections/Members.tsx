import { useEffect, useState } from "react";
import { useDataSource, useQuery, type Activity, type Member, type MemberStatus } from "../data";
import { useApp } from "../lib/app-state";
import { fmt, initials, lastSeen } from "../lib/format";
import { Icon } from "../components/Icon";
import { Skeleton } from "../components/Skeleton";

const SEG_COLOR: Record<Activity, string> = { active: "#5865F2", quiet: "#80848E", unseen: "#4E5058", flagged: "#F23F43" };
const STATUS: Record<MemberStatus, [string, string]> = {
  active: ["Active", "pill o"],
  quiet: ["Quiet", "pill d"],
  unseen: ["Unknown", "pill d"],
  flagged: ["Flagged", "pill r"],
  protected: ["Protected", "pill y"],
};
const PAGE = 50;

export function MembersSection() {
  const ds = useDataSource();
  const { serverId } = useApp();
  const [seg, setSeg] = useState<Activity | "all">("all");
  const [search, setSearch] = useState("");
  const [rows, setRows] = useState<Member[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [toast, setToast] = useState("");

  const breakdown = useQuery((d) => d.activity(serverId), [serverId], true);
  const roles = useQuery((d) => d.roles(serverId), [serverId], true);
  const roleById = new Map(roles.data?.map((r) => [r.id, r]) ?? []);

  useEffect(() => {
    let alive = true;
    setLoading(true);
    const t = setTimeout(() => {
      void ds.members(serverId, { activity: seg, search, offset: 0, limit: PAGE }).then((p) => {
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

  // Member actions never run directly: they become a plan to approve in Pilot.
  const chosen = () => rows.filter((m) => selected.has(m.id));
  const plural = (n: number) => `${n} member${n > 1 ? "s" : ""}`;
  const planFor = async (kind: "kick" | "timeout") => {
    const list = chosen();
    if (!list.length) return;
    const actions = list.map((m) => (kind === "kick" ? { type: "kick", user_id: m.id } : { type: "timeout", user_id: m.id, minutes: 60 }));
    setSelected(new Set());
    await ds.createPlan(serverId, {
      title: kind === "kick" ? `Kick ${plural(list.length)}` : `Time out ${plural(list.length)} for 1 hour`,
      scope: "members",
      actions,
    });
    setToast("Plan ready in Pilot, approve it there.");
  };
  const askRole = async () => {
    const names = chosen().map((m) => `${m.name} (${m.id})`);
    const listText = names.length > 10 ? `${names.slice(0, 10).join(", ")} and ${names.length - 10} more` : names.join(", ");
    setSelected(new Set());
    setToast("Sent to Claude: which role to give.");
    await ds.ask(serverId, "members", `Give a role to ${listText}. Ask me which role if it is not obvious.`);
  };

  const b = breakdown.data;
  const coverage = b ? new Date(b.coverageSince).toLocaleDateString("en-US", { month: "long", year: "numeric" }) : "…";

  return (
    <section id="members" className="col gap-16">
      <div className="sec-head">
        <div className="col gap-8">
          <p className="eb">Members &amp; roles</p>
          <h2 className="h2">{b ? `${fmt(b.total)} members` : "Members"}</h2>
        </div>
      </div>

      <div className="grid" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(300px, 1fr))" }}>
        <div className="panel col gap-16">
          <p className="eb">By activity seen</p>
          {b ? (
            <>
              <div className="stack">
                {b.segments.map((s) => (
                  <button
                    key={s.id}
                    aria-label={`Show ${s.label}: ${fmt(s.count)}`}
                    onClick={() => setSeg(seg === s.id ? "all" : s.id)}
                    style={{ flex: Math.max(s.count, 900), background: SEG_COLOR[s.id], opacity: seg === "all" || seg === s.id ? 1 : 0.35 }}
                  />
                ))}
              </div>
              <div className="grid small" style={{ gridTemplateColumns: "repeat(2, minmax(0, 1fr))", gap: "12px 16px" }}>
                {b.segments.map((s) => (
                  <span key={s.id} className="row gap-8" style={{ flexWrap: "nowrap" }}>
                    <span className="dot" style={{ background: SEG_COLOR[s.id], borderRadius: 3 }} />
                    {s.label}
                    <span className="num xs" style={{ marginLeft: "auto" }}>
                      {fmt(s.count)}
                    </span>
                  </span>
                ))}
              </div>
            </>
          ) : (
            <Skeleton h={60} />
          )}
          <span className="foot-note">Activity covers what the bot has seen since {coverage}. A quiet member is not a suspect.</span>
        </div>

        <div className="panel col" style={{ gap: 6 }}>
          <div className="row between" style={{ marginBottom: 8 }}>
            <p className="eb">Role ladder</p>
            <span className="mu xs">Higher roles manage the ones below</span>
          </div>
          {roles.data?.map((r) => (
            <div className="chk" key={r.id} style={{ padding: "8px 0" }}>
              <span className="num mu" style={{ fontSize: 11, width: 18 }}>
                {r.position}
              </span>
              <span className="dot" style={{ background: r.color }} />
              <span className="grow">{r.name}</span>
              <span className="num xs">{fmt(r.members)}</span>
            </div>
          ))}
        </div>
      </div>

      <div className="panel col gap-14">
        <div className="row between">
          <div className="seg" role="group" aria-label="Filter members">
            {[{ id: "all" as const, label: "Everyone" }, ...(b?.segments.map((s) => ({ id: s.id, label: s.id === "active" ? "Active" : s.id === "quiet" ? "Quiet" : s.id === "unseen" ? "Unseen" : "Flagged" })) ?? [])].map(
              (s) => (
                <button key={s.id} aria-pressed={seg === s.id} onClick={() => setSeg(s.id)}>
                  {s.label}
                </button>
              ),
            )}
          </div>
          <label className="field" style={{ flex: "0 1 260px" }}>
            <Icon name="search" size={14} />
            <input aria-label="Find a member" placeholder="Find a member" value={search} onChange={(e) => setSearch(e.target.value)} />
          </label>
        </div>

        <div className="row">
          <span className="mu small">{selected.size ? `${selected.size} selected` : "Select members to act on them"}</span>
          {toast && (
            <span role="status" className="small" style={{ color: "#7983F5" }}>
              {toast}
            </span>
          )}
          <span style={{ flex: 1 }} />
          <button className="btn sm" disabled={!selected.size} onClick={() => void askRole()}>
            Add role
          </button>
          <button className="btn sm" disabled={!selected.size} onClick={() => void planFor("timeout")}>
            Time out
          </button>
          <button className="btn sm r" disabled={!selected.size} onClick={() => void planFor("kick")}>
            Kick
          </button>
        </div>

        <div className="t-wrap" style={{ maxHeight: 480 }}>
          <table className="t">
            <thead>
              <tr>
                <th scope="col" style={{ width: 40 }}>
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
                const [label, cls] = STATUS[m.status];
                return (
                  <tr key={m.id}>
                    <td>
                      <input
                        type="checkbox"
                        aria-label={`Select ${m.name}`}
                        checked={selected.has(m.id)}
                        onChange={() => toggle(m.id)}
                        disabled={m.status === "protected"}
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
                      <span className="who" style={{ gap: 8 }}>
                        <span className="dot" style={{ background: role?.color }} />
                        <span className="mu">{role?.name}</span>
                      </span>
                    </td>
                    <td className="mu">{m.joinedAt.slice(0, 4)}</td>
                    <td className="mu">{lastSeen(m.lastMessageAt)}</td>
                    <td>
                      <span className={cls}>
                        {label}
                        {m.flagReason ? ` · ${m.flagReason}` : ""}
                      </span>
                    </td>
                  </tr>
                );
              })}
              {!loading && rows.length === 0 && (
                <tr>
                  <td colSpan={6} className="mu">
                    Nobody matches.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        <div className="row between">
          <span className="mu xs">{loading ? "Loading…" : `${fmt(rows.length)} of ${fmt(total)} (demo sample)`}</span>
          {rows.length < total && (
            <button className="btn sm" onClick={() => void more()}>
              Load more
            </button>
          )}
        </div>
      </div>
    </section>
  );
}
