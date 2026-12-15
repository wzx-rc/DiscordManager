import { useQuery } from "../data";
import { useApp } from "../lib/app-state";
import { PermLegend, PermTable, riskyCount } from "../components/PermTable";
import { Skeleton } from "../components/Charts";

export function PermissionsScreen() {
  const { serverId, permChannel, setPermChannel } = useApp();
  const tree = useQuery((ds) => ds.channels(serverId), [serverId]);
  const matrix = useQuery((ds) => ds.permissions(serverId, permChannel), [serverId, permChannel]);
  const t = tree.data;
  const current = t?.channels.find((c) => c.id === permChannel);
  const risky = riskyCount(matrix.data);

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1 className="h1">Permissions</h1>
          <p className="lede">Rights per role, channel by channel. A channel override beats its category; a deny beats an allow.</p>
        </div>
      </header>

      <div className="perm-layout">
        <nav aria-label="Channels" className="chan-list">
          {t
            ? t.categories.map((cat) => (
                <div key={cat.id}>
                  <div className="chan-cat">{cat.name}</div>
                  {t.channels
                    .filter((c) => c.categoryId === cat.id)
                    .map((c) => (
                      <button key={c.id} className="side-link" aria-current={c.id === permChannel ? "page" : undefined} onClick={() => setPermChannel(c.id)}>
                        # {c.name}
                        {!c.synced && <span className="dot" title="Out of sync with its category" aria-label="out of sync" style={{ marginLeft: "auto", background: "var(--warn)" }} />}
                      </button>
                    ))}
                </div>
              ))
            : <Skeleton h={360} />}
        </nav>

        <section className="sec">
          <div className="sec-head">
            <h2 className="h2" style={{ fontSize: 15 }}>
              # {current?.name ?? "…"}
            </h2>
            <span className={risky ? "warn" : "good"} style={{ fontSize: 12 }}>
              {risky ? `${risky} risky override${risky > 1 ? "s" : ""}` : "Looks safe"}
            </span>
          </div>
          {current && !current.synced && <div className="muted" style={{ fontSize: 12 }}>Out of sync with its category.</div>}
          {matrix.data ? <PermTable matrix={matrix.data} /> : <Skeleton h={220} />}
          <PermLegend />
        </section>
      </div>
    </div>
  );
}
