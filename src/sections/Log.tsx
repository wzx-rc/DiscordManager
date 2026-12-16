import { useState } from "react";
import { useDataSource, useQuery } from "../data";
import { useApp } from "../lib/app-state";
import { Icon } from "../components/Icon";

const when = (iso: string) =>
  new Date(iso).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

export function LogSection() {
  const ds = useDataSource();
  const { serverId } = useApp();
  const log = useQuery((d) => d.log(serverId), [serverId], true);
  const snaps = useQuery((d) => d.snapshots(serverId), [serverId], true);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");

  const take = async () => {
    setBusy(true);
    try {
      await ds.snapshot("Taken by hand");
      setNote("Snapshot saved.");
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
      snaps.reload();
    }
  };
  const restore = async (id: string) => {
    setBusy(true);
    try {
      setNote(await ds.restore(id));
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
      setConfirm(null);
      snaps.reload();
    }
  };

  return (
    <section id="log" className="grid" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(300px, 1fr))", alignItems: "start" }}>
      <div className="panel col" style={{ gap: 8 }}>
        <p className="eb" style={{ marginBottom: 8 }}>
          Flight log
        </p>
        {(log.data ?? []).length === 0 && <span className="mu small">Nothing done yet.</span>}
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
      <div className="panel col gap-14">
        <div className="row between">
          <p className="eb">Snapshots</p>
          <button className="btn sm" disabled={busy} onClick={() => void take()}>
            Take a snapshot
          </button>
        </div>
        <p className="mu small" style={{ margin: 0, lineHeight: 1.5 }}>
          Before every plan, Pilot saves channel names, topics, categories, permissions and roles, so you can put them back. Kicks, bans,
          deletions and sent messages cannot be restored.
        </p>
        {(snaps.data ?? []).length === 0 && <span className="mu small">No snapshot yet.</span>}
        {(snaps.data ?? []).slice(0, 6).map((s) => (
          <div className="chk" key={s.id} style={{ flexWrap: "wrap" }}>
            <span className="grow">
              {s.reason}
              <span className="mu xs" style={{ display: "block" }}>
                {when(s.at)} · {s.channels} channels, {s.roles} roles
              </span>
            </span>
            {confirm === s.id ? (
              <span className="row gap-8">
                <button className="btn sm r" disabled={busy} onClick={() => void restore(s.id)}>
                  {busy ? "Restoring…" : "Restore now"}
                </button>
                <button className="btn sm" disabled={busy} onClick={() => setConfirm(null)}>
                  Back
                </button>
              </span>
            ) : (
              <button className="btn sm" disabled={busy} onClick={() => setConfirm(s.id)}>
                Restore…
              </button>
            )}
          </div>
        ))}
        {note && (
          <span role="status" className="small" style={{ color: "#7983F5" }}>
            {note}
          </span>
        )}
      </div>
    </section>
  );
}
