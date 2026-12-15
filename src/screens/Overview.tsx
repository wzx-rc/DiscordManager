import { useState } from "react";
import { useQuery, type Period } from "../data";
import { useApp } from "../lib/app-state";
import { fmt } from "../lib/format";
import { BarList, Heatmap, LineChart, Skeleton } from "../components/Charts";

const TONE = { good: "good", neutral: "", warn: "warn", bad: "bad" } as const;

export function OverviewScreen() {
  const { serverId } = useApp();
  const [period, setPeriod] = useState<Period>(30);
  const q = useQuery((ds) => ds.overview(serverId, period), [serverId, period]);
  const o = q.data;

  return (
    <div className="page">
      <header className="page-head">
        <div>
          {o ? <h1 className="headline">{o.headline}</h1> : <Skeleton h={32} w={480} />}
          {o ? <p className="lede">{o.summary}</p> : null}
        </div>
        <div className="seg" role="group" aria-label="Period">
          {([7, 30, 90] as Period[]).map((p) => (
            <button key={p} aria-pressed={p === period} onClick={() => setPeriod(p)}>
              {p}d
            </button>
          ))}
        </div>
      </header>

      <section className="kpis" aria-label="Key numbers">
        {o
          ? o.kpis.map((k) => (
              <div className="kpi" key={k.id}>
                <div className="kpi-label">{k.label}</div>
                <div className="kpi-value num">{fmt(k.value)}</div>
                <div className={`kpi-delta ${TONE[k.tone]}`}>{k.delta}</div>
              </div>
            ))
          : Array.from({ length: 4 }, (_, i) => (
              <div className="kpi" key={i}>
                <Skeleton h={58} />
              </div>
            ))}
      </section>

      {o ? (
        <>
          <Heatmap data={o.heatmap} />
          <div className="cols">
            <LineChart series={o.daily} />
            <BarList title="Loudest channels" items={o.topChannels} />
          </div>
        </>
      ) : (
        <Skeleton h={300} />
      )}
    </div>
  );
}
