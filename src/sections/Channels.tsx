import { useEffect, useState } from "react";
import { useDataSource, useQuery, type Action, type Category, type Channel } from "../data";
import { useApp } from "../lib/app-state";
import { smallCaps } from "../lib/format";
import { Icon } from "../components/Icon";
import { PermTable, riskyCount } from "../components/PermTable";
import { Skeleton } from "../components/Skeleton";

interface NamingStyle {
  label: string;
  cat: (name: string, emoji: string) => string;
  ch: (name: string, emoji: string) => string;
}

export const NAMING_STYLES: NamingStyle[] = [
  { label: "Plain", cat: (n) => n, ch: (n) => "# " + n },
  { label: "Icon", cat: (n, e) => `${e} ${n}`, ch: (n, e) => `${e}・${n}` },
  { label: "Small caps", cat: (n, e) => `${e} ${smallCaps(n)}`, ch: (n, e) => `${e}│${smallCaps(n)}` },
  { label: "Framed", cat: (n) => `「 ${n} 」`, ch: (n) => `┊ ${n}` },
];

/** Name without leading emoji, symbols or separators, so a style is not applied twice. */
export const baseName = (n: string) => n.replace(/^[^\p{L}\p{N}]+/u, "") || n;

function DiscordSidebar({ cats, chans, style, selected, after }: { cats: Category[]; chans: Channel[]; style: NamingStyle; selected: string; after?: boolean }) {
  return (
    <div className={`dc${after ? " after" : ""}`}>
      {cats.map((c) => (
        <div key={c.id} style={{ display: "contents" }}>
          <div className="dc-cat">{after ? style.cat(baseName(c.name), c.emoji) : c.name}</div>
          {chans
            .filter((ch) => ch.categoryId === c.id)
            .map((ch) => (
              <div key={ch.id} className="dc-ch" style={ch.id === selected ? { background: "#404249" } : undefined}>
                {after ? style.ch(baseName(ch.name), ch.emoji) : `${ch.kind === "voice" ? "🔊" : "#"} ${ch.name}`}
              </div>
            ))}
        </div>
      ))}
    </div>
  );
}

function Check({ ok, label, note }: { ok: boolean; label: string; note: string }) {
  return (
    <div className="chk">
      <span className={ok ? "mark ok" : "mark ko"} aria-label={ok ? "OK" : "To fix"}>
        <Icon name={ok ? "check" : "x"} size={11} width={2.6} />
      </span>
      <span className="grow">{label}</span>
      <span className="mu xs" style={{ textAlign: "right" }}>
        {note}
      </span>
    </div>
  );
}

export function ChannelsSection() {
  const ds = useDataSource();
  const { serverId, channelStyle, setChannelStyle, permChannel, setPermChannel, goTo } = useApp();
  const tree = useQuery((d) => d.channels(serverId), [serverId], true);
  const matrix = useQuery((d) => d.permissions(serverId, permChannel), [serverId, permChannel], true);
  const style = NAMING_STYLES.find((s) => s.label === channelStyle) ?? NAMING_STYLES[1];
  const t = tree.data;
  const risky = riskyCount(matrix.data);

  const n = t?.channels.length ?? 0;
  const inCat = t ? t.channels.filter((c) => t.categories.some((k) => k.id === c.categoryId)).length : 0;
  const synced = t?.channels.filter((c) => c.synced).length ?? 0;
  const topics = t?.channels.filter((c) => c.topic).length ?? 0;
  const chanName = t?.channels.find((c) => c.id === permChannel)?.name ?? permChannel;

  const [note, setNote] = useState("");

  // Keep the permission table on a channel that exists (demo ids differ from real ones).
  useEffect(() => {
    if (t && t.channels.length && !t.channels.some((c) => c.id === permChannel)) setPermChannel(t.channels[0].id);
  }, [t, permChannel, setPermChannel]);

  const applyStyle = async () => {
    if (!t) return;
    const actions: Action[] = [];
    for (const c of t.categories) {
      if (c.id === "none") continue;
      const name = style.cat(baseName(c.name), c.emoji);
      if (name !== c.name) actions.push({ type: "rename_channel", channel_id: c.id, name });
    }
    for (const c of t.channels) {
      // Discord lowercases text channel names and turns spaces into dashes.
      const raw = style.ch(baseName(c.name), c.emoji).replace(/^#\s*/, "");
      const name = c.kind === "voice" ? raw : raw.toLowerCase().replace(/\s+/g, "-");
      if (name !== c.name) actions.push({ type: "rename_channel", channel_id: c.id, name });
    }
    if (!actions.length) return setNote("Everything already follows this style.");
    await ds.createPlan(serverId, { title: `Rename the sidebar in the ${style.label.toLowerCase()} style`, detail: `${actions.length} names change. Discord allows about 2 renames per channel every 10 minutes, so a big plan can take a while.`, scope: "channels", actions });
    setNote("Plan ready in Pilot, approve it there.");
    goTo("pilot");
  };
  const snapshot = async () => {
    try {
      await ds.snapshot("Taken from Channels");
      setNote("Snapshot saved. Find it under Snapshots.");
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <section id="channels" className="col gap-16">
      <div className="sec-head">
        <div className="col gap-8">
          <p className="eb">Channels</p>
          <h2 className="h2">{t ? `${t.categories.length} categories, ${n} channels` : "Structure and formatting"}</h2>
        </div>
        <div className="row">
          {note && (
            <span role="status" className="small" style={{ color: "#7983F5" }}>
              {note}
            </span>
          )}
          <button className="btn" onClick={() => void snapshot()}>
            Take a snapshot
          </button>
          <button className="btn y" onClick={() => void applyStyle()} disabled={style.label === "Plain" || !t}>
            Apply this style
          </button>
        </div>
      </div>

      <div className="grid" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(320px, 1fr))" }}>
        <div className="panel col gap-16">
          <div className="row between">
            <p className="eb">Naming style</p>
            <div className="seg" role="group" aria-label="Naming style">
              {NAMING_STYLES.map((s) => (
                <button key={s.label} aria-pressed={s.label === style.label} onClick={() => setChannelStyle(s.label)}>
                  {s.label}
                </button>
              ))}
            </div>
          </div>
          {t ? (
            <div className="grid" style={{ gridTemplateColumns: "repeat(2, minmax(0, 1fr))", gap: 12 }}>
              <div className="col gap-8">
                <span className="mu xs">Now</span>
                <DiscordSidebar cats={t.categories} chans={t.channels} style={NAMING_STYLES[0]} selected={permChannel} />
              </div>
              <div className="col gap-8">
                <span className="xs" style={{ color: "#7983F5" }}>
                  After Claude
                </span>
                <DiscordSidebar cats={t.categories} chans={t.channels} style={style} selected={permChannel} after />
              </div>
            </div>
          ) : (
            <Skeleton h={360} />
          )}
        </div>

        <div className="panel col" style={{ gap: 8 }}>
          <p className="eb" style={{ marginBottom: 8 }}>
            Channel check-up
          </p>
          {t ? (
            <>
              <Check ok={inCat === n} label="Every channel has a category" note={`${inCat} / ${n}`} />
              <Check ok={synced === n} label="Permissions synced with category" note={synced === n ? "All synced" : `${n - synced} drifted`} />
              <Check ok={topics === n} label="Channels with a topic" note={`${topics} / ${n}`} />
              <Check ok={risky === 0} label={`No risky override in #${chanName}`} note={risky ? `${risky} found` : "Clean"} />
            </>
          ) : (
            <Skeleton h={200} />
          )}
        </div>
      </div>

      <div className="panel col gap-14">
        <div className="row between" style={{ alignItems: "center" }}>
          <div className="row">
            <p className="eb">Who can do what in</p>
            <label className="field" style={{ minHeight: 32, paddingLeft: 12 }}>
              <span className="sr-only">Channel</span>#
              <select value={permChannel} onChange={(e) => setPermChannel(e.target.value)}>
                {t?.channels.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <span className="small" style={{ color: risky ? "#F23F43" : "#23A55A" }}>
            {risky ? `${risky} risky override${risky > 1 ? "s" : ""}` : "No risk found"}
          </span>
        </div>
        {matrix.data ? <PermTable matrix={matrix.data} /> : <Skeleton h={220} />}
      </div>
    </section>
  );
}
