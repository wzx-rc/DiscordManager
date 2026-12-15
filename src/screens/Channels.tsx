import { useQuery, type Category, type Channel } from "../data";
import { useApp } from "../lib/app-state";
import { smallCaps } from "../lib/format";
import { PermLegend, PermTable, riskyCount } from "../components/PermTable";
import { Skeleton } from "../components/Charts";

interface NamingStyle {
  label: string;
  cat: (name: string, emoji: string) => string;
  ch: (name: string, emoji: string) => string;
}

export const NAMING_STYLES: NamingStyle[] = [
  { label: "Plain", cat: (n) => n, ch: (n) => "# " + n },
  { label: "Icon and dot", cat: (n, e) => `${e} ${n}`, ch: (n, e) => `${e}・${n}` },
  { label: "Small caps", cat: (n, e) => `${e} ${smallCaps(n)}`, ch: (n, e) => `${e}│${smallCaps(n)}` },
  { label: "Framed", cat: (n) => `「 ${n} 」`, ch: (n) => `┊ ${n}` },
];

function DiscordSidebar({ cats, chans, style, selected, after }: { cats: Category[]; chans: Channel[]; style: NamingStyle; selected: string; after?: boolean }) {
  return (
    <div className={`dc${after ? " after" : ""}`}>
      {cats.map((c) => (
        <div key={c.id}>
          <div className="dc-cat">{style.cat(c.name, c.emoji)}</div>
          {chans
            .filter((ch) => ch.categoryId === c.id)
            .map((ch) => (
              <div key={ch.id} className={`dc-ch${ch.id === selected ? " sel" : ""}`}>
                {style.ch(ch.name, ch.emoji)}
              </div>
            ))}
        </div>
      ))}
    </div>
  );
}

export function ChannelsScreen() {
  const { serverId, channelStyle, setChannelStyle, permChannel, setPermChannel, go } = useApp();
  const tree = useQuery((ds) => ds.channels(serverId), [serverId]);
  const matrix = useQuery((ds) => ds.permissions(serverId, permChannel), [serverId, permChannel]);
  const style = NAMING_STYLES.find((s) => s.label === channelStyle) ?? NAMING_STYLES[2];
  const t = tree.data;
  const unsynced = t?.channels.filter((c) => !c.synced).length ?? 0;
  const risky = riskyCount(matrix.data);

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1 className="h1">Channels &amp; formatting</h1>
          <p className="lede">
            {t ? `${t.categories.length} categories, ${t.channels.length} channels, ${unsynced} out of sync with their category.` : "…"}
          </p>
        </div>
        <button className="btn">Take a snapshot</button>
      </header>

      <section className="sec">
        <div className="sec-head">
          <h2 className="h2">Naming style</h2>
          <div className="seg" role="radiogroup" aria-label="Naming style">
            {NAMING_STYLES.map((s) => (
              <button key={s.label} role="radio" aria-checked={s.label === style.label} onClick={() => setChannelStyle(s.label)}>
                {s.label}
              </button>
            ))}
          </div>
        </div>
        {t ? (
          <div className="preview">
            <div>
              <div className="cap">Now</div>
              <DiscordSidebar cats={t.categories} chans={t.channels} style={NAMING_STYLES[0]} selected={permChannel} />
            </div>
            <div>
              <div className="cap" style={{ color: "var(--accent-hi)" }}>
                After
              </div>
              <DiscordSidebar cats={t.categories} chans={t.channels} style={style} selected={permChannel} after />
            </div>
          </div>
        ) : (
          <Skeleton h={360} />
        )}
      </section>

      <section className="sec">
        <div className="sec-head">
          <div className="row">
            <h2 className="h2">Permissions in</h2>
            <label className="field" style={{ height: 28 }}>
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
          <div className="row">
            <span className={risky ? "warn" : "good"} style={{ fontSize: 12 }}>
              {risky ? `${risky} risky` : "No risk found"}
            </span>
            <button className="btn ghost" onClick={() => go("permissions")}>
              Full matrix →
            </button>
          </div>
        </div>
        {matrix.data ? <PermTable matrix={matrix.data} /> : <Skeleton h={220} />}
        <PermLegend />
      </section>
    </div>
  );
}
