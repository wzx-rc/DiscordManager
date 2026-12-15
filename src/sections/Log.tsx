import { useQuery } from "../data";
import { useApp } from "../lib/app-state";
import { Icon } from "../components/Icon";

export function LogSection() {
  const { serverId } = useApp();
  const log = useQuery((ds) => ds.log(serverId), [serverId], true);

  return (
    <section id="log" className="grid" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(300px, 1fr))", alignItems: "start" }}>
      <div className="panel col" style={{ gap: 8 }}>
        <p className="eb" style={{ marginBottom: 8 }}>
          Flight log
        </p>
        {(log.data ?? []).slice(0, 8).map((l) => (
          <div className="chk" key={l.id}>
            <span className={l.ok ? "mark ok" : "mark ko"} aria-label={l.ok ? "Done" : "Problem"}>
              <Icon name={l.ok ? "check" : "bang"} size={11} width={2.6} />
            </span>
            <span className="grow">{l.text}</span>
            <span className="mu xs" style={{ whiteSpace: "nowrap" }}>
              {l.meta}
            </span>
          </div>
        ))}
      </div>
      <div className="panel col gap-16">
        <p className="eb">Snapshots</p>
        <p className="mu small" style={{ margin: 0, lineHeight: 1.5 }}>
          Before every plan, Claude saves the names, permissions and roles it will touch, so you can put them back in one click. Kicks and
          deleted messages cannot be restored.
        </p>
        <div className="row between foot-note" style={{ paddingTop: 12 }}>
          <span>Snapshots arrive with the bot connection.</span>
          <button className="btn" disabled>
            Restore…
          </button>
        </div>
      </div>
    </section>
  );
}
