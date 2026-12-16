import { useState } from "react";
import { useQuery } from "../data";
import { useApp } from "../lib/app-state";
import { fmt, shortDate } from "../lib/format";
import { Skeleton } from "../components/Skeleton";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const RAMP = ["#232428", "#2E3466", "#3C45A5", "#5865F2", "#A5ACF8"];
const BUCKETS: [string, (h: number) => boolean][] = [
  ["Evenings, 18h to 23h", (h) => h >= 18 && h < 23],
  ["Afternoons, 12h to 18h", (h) => h >= 12 && h < 18],
  ["Mornings, 7h to 12h", (h) => h >= 7 && h < 12],
  ["Nights, 23h to 7h", (h) => h >= 23 || h < 7],
];

function Meter({ name, value, w, gray }: { name: string; value: string; w: number; gray?: boolean }) {
  return (
    <div>
      <div className="meter-row">
        <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{name}</span>
        <span className="num xs" style={{ textAlign: "right" }}>
          {value}
        </span>
      </div>
      <div className="track">
        <div className={`fill${gray ? " g" : ""}`} style={{ width: `${Math.max(2, w)}%` }} />
      </div>
    </div>
  );
}

export function ActivitySection() {
  const { serverId, period } = useApp();
  const q = useQuery((ds) => ds.overview(serverId, period), [serverId, period], true);
  const [hover, setHover] = useState<number | null>(null);
  const [cell, setCell] = useState<[number, number] | null>(null);
  const o = q.data;

  if (!o) return <Skeleton h={420} />;

  const daily = o.daily;
  const max = Math.max(1, ...daily.map((d) => d.messages));
  const total = daily.reduce((a, d) => a + d.messages, 0);
  const avg = Math.round(total / daily.length);
  const peak = daily.reduce((a, d) => (d.messages > a.messages ? d : a), daily[0]);
  const isWeekend = (iso: string) => [0, 6].includes(new Date(iso + "T12:00:00Z").getUTCDay());

  const all = o.heatmap.flat().reduce((a, b) => a + b, 0) || 1;
  const buckets = BUCKETS.map(([name, f]) => ({
    name,
    pct: Math.round((o.heatmap.reduce((a, row) => a + row.reduce((s, v, h) => s + (f(h) ? v : 0), 0), 0) / all) * 100),
  }));
  const topBucket = Math.max(...buckets.map((b) => b.pct));
  const topChan = Math.max(1, ...o.topChannels.map((c) => c.messages));
  const heatMax = Math.max(1, ...o.heatmap.flat());

  const info =
    hover !== null
      ? `${shortDate(daily[hover].date)}: ${fmt(daily[hover].messages)} messages`
      : `Last ${period} days · average ${fmt(avg)} a day · peak ${fmt(peak.messages)} on ${shortDate(peak.date)}`;

  return (
    <section id="activity" className="col gap-16">
      <div className="panel col gap-20">
        <div className="row between" style={{ alignItems: "baseline", gap: 12 }}>
          <div className="col gap-8">
            <p className="eb">Activity</p>
            <h2 className="h2">Messages per day</h2>
          </div>
          <span className="mu small" aria-live="polite">
            {info}
          </span>
        </div>
        <div
          className="bars"
          style={{ gap: period > 40 ? 2 : 5 }}
          onMouseLeave={() => setHover(null)}
          role="img"
          aria-label={`Messages per day over ${period} days, average ${fmt(avg)}`}
        >
          <div className="avg" style={{ bottom: `${(avg / max) * 100}%` }} />
          {daily.map((d, i) => (
            <div
              key={d.date}
              className={`b${isWeekend(d.date) ? " wk" : ""}${hover === i ? " on" : ""}`}
              style={{ height: `${Math.max(2, (d.messages / max) * 100)}%` }}
              onMouseEnter={() => setHover(i)}
            />
          ))}
        </div>
        <div className="axis">
          <span>{shortDate(daily[0].date)}</span>
          <span>{shortDate(daily[Math.floor(daily.length / 2)].date)}</span>
          <span>today</span>
        </div>
      </div>

      <div className="grid g-3">
        <div className="panel col gap-16">
          <p className="eb">Busiest channels</p>
          {o.topChannels.map((c) => (
            <Meter key={c.id} name={`# ${c.name}`} value={fmt(c.messages)} w={(c.messages / topChan) * 100} />
          ))}
        </div>
        <div className="panel col gap-16">
          <p className="eb">When people talk</p>
          {buckets.map((b) => (
            <Meter key={b.name} name={b.name} value={`${b.pct} %`} w={(b.pct / topBucket) * 100} gray />
          ))}
        </div>
        <div className="panel col gap-14">
          <div className="row between">
            <p className="eb">Hour by weekday</p>
            <span className="mu xs" aria-live="polite">
              {cell ? `${DAYS[cell[0]]} ${cell[1]}h · ${fmt(o.heatmap[cell[0]][cell[1]])}` : ""}
            </span>
          </div>
          <div className="heat" onMouseLeave={() => setCell(null)} role="img" aria-label="Messages per hour and weekday">
            {o.heatmap.map((row, d) => (
              <div key={d} style={{ display: "contents" }}>
                <div className="heat-day">{DAYS[d]}</div>
                <div className="heat-row" style={{ gap: 2 }}>
                  {row.map((v, h) => (
                    <div
                      key={h}
                      className="heat-cell"
                      style={{ background: RAMP[Math.min(4, Math.floor((v / heatMax) * 5))], height: 14, borderRadius: 2 }}
                      onMouseEnter={() => setCell([d, h])}
                    />
                  ))}
                </div>
              </div>
            ))}
            <div />
            <div className="axis">
              <span>0h</span>
              <span>12h</span>
              <span>23h</span>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
