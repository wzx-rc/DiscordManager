import { useState } from "react";
import { fmt, shortDate } from "../lib/format";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const RAMP = ["var(--ramp-0)", "var(--ramp-1)", "var(--ramp-2)", "var(--ramp-3)", "var(--ramp-4)"];

export function Heatmap({ data }: { data: number[][] }) {
  const [hover, setHover] = useState<[number, number] | null>(null);
  const max = Math.max(1, ...data.flat());
  const tip = hover ? `${DAYS[hover[0]]} ${hover[1]}h · ${fmt(data[hover[0]][hover[1]])} messages` : "Busiest on weekday evenings";
  return (
    <section className="sec" aria-label="Messages by hour">
      <div className="sec-head">
        <h2 className="h2">When the server talks</h2>
        <span className="muted num" aria-live="polite">
          {tip}
        </span>
      </div>
      <div className="heat" onMouseLeave={() => setHover(null)} role="img" aria-label="Heatmap of messages per hour and weekday">
        {data.map((row, d) => (
          <div key={d} style={{ display: "contents" }}>
            <div className="heat-day">{DAYS[d]}</div>
            <div className="heat-row">
              {row.map((v, h) => (
                <div
                  key={h}
                  className="heat-cell"
                  style={{ background: RAMP[Math.min(4, Math.floor((v / max) * 5))] }}
                  onMouseEnter={() => setHover([d, h])}
                />
              ))}
            </div>
          </div>
        ))}
        <div />
        <div className="axis">
          <span>0h</span>
          <span>6h</span>
          <span>12h</span>
          <span>18h</span>
          <span>23h</span>
        </div>
      </div>
    </section>
  );
}

export function LineChart({ series }: { series: { date: string; messages: number }[] }) {
  const [hover, setHover] = useState<number | null>(null);
  const W = 600;
  const H = 140;
  const n = series.length;
  const step = W / n;
  const top = Math.max(...series.map((s) => s.messages)) * 1.1;
  const pts = series.map((s, i) => [i * step + step / 2, H - (s.messages / top) * H] as const);
  const line = pts.map((p) => p.join(",")).join(" ");
  const area = `M${pts.map((p) => p.join(",")).join(" L")} L${pts[n - 1][0]},${H} L${pts[0][0]},${H} Z`;
  const ticks = [0, Math.floor(n / 2), n - 1];

  return (
    <section className="sec" aria-label="Messages per day">
      <div className="sec-head">
        <h2 className="h2">Messages per day</h2>
        <span className="muted num">{hover !== null ? `${shortDate(series[hover].date)} · ${fmt(series[hover].messages)}` : ""}</span>
      </div>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        style={{ width: "100%", height: H, overflow: "visible", display: "block" }}
        role="img"
        aria-label={`Messages per day over ${n} days, from about ${fmt(series[0].messages)} to ${fmt(series[n - 1].messages)}`}
        onMouseLeave={() => setHover(null)}
      >
        <line x1="0" y1={H / 2} x2={W} y2={H / 2} stroke="#221F47" vectorEffect="non-scaling-stroke" />
        <line x1="0" y1={H - 0.5} x2={W} y2={H - 0.5} stroke="#312C66" vectorEffect="non-scaling-stroke" />
        <path d={area} fill="#8B7BFF" opacity="0.1" />
        <polyline points={line} fill="none" stroke="#8B7BFF" strokeWidth="1.75" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
        {hover !== null && (
          <>
            <line x1={pts[hover][0]} y1="0" x2={pts[hover][0]} y2={H} stroke="#CBC2FF" strokeOpacity=".5" vectorEffect="non-scaling-stroke" />
            <circle cx={pts[hover][0]} cy={pts[hover][1]} r="3.5" fill="#8B7BFF" stroke="#0F0D22" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />
          </>
        )}
        {series.map((_, i) => (
          <rect key={i} x={i * step} y="0" width={step} height={H} fill="transparent" onMouseEnter={() => setHover(i)} />
        ))}
      </svg>
      <div className="axis">
        {ticks.map((t) => (
          <span key={t}>{shortDate(series[t].date)}</span>
        ))}
      </div>
    </section>
  );
}

export function BarList({ title, items }: { title: string; items: { id: string; name: string; messages: number }[] }) {
  const max = Math.max(1, ...items.map((i) => i.messages));
  return (
    <section className="sec">
      <h2 className="h2">{title}</h2>
      <div className="bars">
        {items.map((c) => (
          <div key={c.id} className="bar-row">
            <span># {c.name}</span>
            <div className="bar" style={{ width: `${(c.messages / max) * 100}%` }} />
            <span className="num">{fmt(c.messages)}</span>
          </div>
        ))}
      </div>
    </section>
  );
}

export function Skeleton({ h = 20, w = "100%" }: { h?: number; w?: number | string }) {
  return <div className="skeleton" style={{ height: h, width: w }} />;
}
