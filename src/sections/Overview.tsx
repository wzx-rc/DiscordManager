import { useQuery, type Period, type ServerSummary } from "../data";
import { useApp } from "../lib/app-state";
import { fmt } from "../lib/format";
import { Skeleton } from "../components/Skeleton";

const TONE = { good: "#23A55A", neutral: "var(--muted)", warn: "#F0B232", bad: "#F23F43" } as const;

export function Header({ server }: { server?: ServerSummary }) {
  const { serverId, period, setPeriod } = useApp();
  const engine = useQuery((ds) => ds.engine(), []);
  const log = useQuery((ds) => ds.log(serverId), [serverId], true);
  const o = useQuery((ds) => ds.overview(serverId, period), [serverId, period], true);
  const last = log.data?.find((l) => l.ok);
  const demo = engine.data?.mode === "mock";

  return (
    <header id="overview" className="row between" style={{ alignItems: "flex-end", gap: 16 }}>
      <div className="col gap-8" style={{ minWidth: 0, flex: "1 1 420px" }}>
        <p className="eb">{server ? `${server.name} · Discord` : "…"}</p>
        <h1 className="h1">{server?.owner ? `Hello ${server.owner}` : "Hello"}</h1>
        {o.data ? <p className="mu" style={{ margin: 0, fontSize: 15, maxWidth: 720 }}>{o.data.headline} {o.data.summary}</p> : <Skeleton h={22} w={520} />}
        <div className="row small" style={{ marginTop: 2 }}>
          <span className="pill o">
            <span className="dot" style={{ background: demo ? "#F0B232" : "#5865F2", width: 8, height: 8 }} />
            {demo ? "Demo mode" : "Claude is piloting"}
          </span>
          {last && <span className="mu">Last action {last.meta.toLowerCase()}: {last.text}</span>}
        </div>
      </div>
      <div className="seg" role="group" aria-label="Period">
        {([7, 30, 90] as Period[]).map((p) => (
          <button key={p} aria-pressed={p === period} onClick={() => setPeriod(p)}>
            {p} days
          </button>
        ))}
      </div>
    </header>
  );
}

export function Kpis() {
  const { serverId, period } = useApp();
  const o = useQuery((ds) => ds.overview(serverId, period), [serverId, period], true);
  const plans = useQuery((ds) => ds.plans(serverId), [serverId], true);
  const waiting = plans.data?.filter((p) => p.status === "pending").length ?? 0;
  const done = plans.data?.filter((p) => p.status === "done").length ?? 0;

  return (
    <section aria-label="Key numbers" className="grid g-kpi">
      {o.data
        ? [
            ...o.data.kpis.map((k) => (
              <div className="panel tight kpi" key={k.id}>
                <p className="eb">{k.label}</p>
                <span className="num">{fmt(k.value)}</span>
                <span className="small" style={{ color: TONE[k.tone] }}>{k.delta}</span>
              </div>
            )),
            <div className="panel tight kpi" key="plans">
              <p className="eb">Waiting for you</p>
              <span className="num">{waiting}</span>
              <span className="small mu">{done ? `${done} plans run this session` : "Plans from Claude"}</span>
            </div>,
          ]
        : Array.from({ length: 5 }, (_, i) => <Skeleton key={i} h={130} />)}
    </section>
  );
}
