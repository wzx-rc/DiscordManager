import { useDataSource, useQuery, type Category, type Channel } from "../data";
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

function DiscordSidebar({ cats, chans, style, selected, after }: { cats: Category[]; chans: Channel[]; style: NamingStyle; selected: string; after?: boolean }) {
  return (
    <div className={`dc${after ? " after" : ""}`}>
      {cats.map((c) => (
        <div key={c.id} style={{ display: "contents" }}>
          <div className="dc-cat">{style.cat(c.name, c.emoji)}</div>
          {chans
            .filter((ch) => ch.categoryId === c.id)
            .map((ch) => (
              <div key={ch.id} className="dc-ch" style={ch.id === selected ? { background: "#404249" } : undefined}>
                {style.ch(ch.name, ch.emoji)}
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
  const { serverId, channelStyle, setChannelStyle, permChannel, setPermChannel } = useApp();
  const tree = useQuery((d) => d.channels(serverId), [serverId]);
  const matrix = useQuery((d) => d.permissions(serverId, permChannel), [serverId, permChannel]);
  const style = NAMING_STYLES.find((s) => s.label === channelStyle) ?? NAMING_STYLES[1];
  const t = tree.data;
  const risky = riskyCount(matrix.data);

  const n = t?.channels.length ?? 0;
  const inCat = t ? t.channels.filter((c) => t.categories.some((k) => k.id === c.categoryId)).length : 0;
  const synced = t?.channels.filter((c) => c.synced).length ?? 0;
  const topics = t?.channels.filter((c) => c.topic).length ?? 0;
  const chanName = t?.channels.find((c) => c.id === permChannel)?.name ?? permChannel;

  const applyStyle = () =>
    void ds.ask(serverId, "channels", `Rename every category and channel in the ${style.label.toLowerCase()} style, snapshot first.`);
  const snapshot = () => void ds.ask(serverId, "channels", "Take a snapshot of every channel, role and permission now.");

  return (
    <section id="channels" className="col gap-16">
      <div className="sec-head">
        <div className="col gap-8">
          <p className="eb">Channels</p>
          <h2 className="h2">{t ? `${t.categories.length} categories, ${n} channels` : "Structure and formatting"}</h2>
        </div>
        <div className="row">
          <button className="btn" onClick={snapshot}>
            Take a snapshot
          </button>
          <button className="btn y" onClick={applyStyle} disabled={style.label === "Plain"}>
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
