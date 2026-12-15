import { useState, type FormEvent } from "react";
import { useDataSource, useQuery, type Plan, type Scope } from "../data";
import { useApp } from "../lib/app-state";
import { Icon } from "./Icon";

const OP_MARK = { add: "+", remove: "−", change: "~" } as const;

function PlanCard({ plan }: { plan: Plan }) {
  const ds = useDataSource();
  const { serverId, channelStyle } = useApp();
  const [confirming, setConfirming] = useState(false);
  const [ack, setAck] = useState(false);
  const running = plan.status === "running";

  if (plan.status === "done") {
    return (
      <article className="plan done" aria-label={plan.title}>
        <div className="plan-kicker good">
          <Icon name="check" size={12} width={2.6} /> Done
        </div>
        <div className="plan-title" style={{ fontWeight: 500 }}>
          {plan.title}
        </div>
      </article>
    );
  }

  const approve = () => {
    if (plan.irreversible && !confirming) return setConfirming(true);
    void ds.approvePlan(serverId, plan.id);
  };

  return (
    <article className={`plan${plan.irreversible ? " irrev" : ""}`} aria-label={plan.title}>
      <div className={`plan-kicker${plan.irreversible ? " bad" : plan.source === "proactive" ? " warn" : ""}`}>{plan.eyebrow}</div>
      {plan.request && <div className="plan-quote">“{plan.request}”</div>}
      <div className="plan-title">{plan.title}</div>
      {plan.detail && <div className="plan-detail">{plan.detail}</div>}
      <ul className="ops">
        {plan.ops.map((op, i) => (
          <li key={i}>
            <b className={`op-${op.kind}`} aria-label={op.kind}>
              {OP_MARK[op.kind]}
            </b>
            <span>{op.text.replace("{style}", channelStyle.toLowerCase())}</span>
          </li>
        ))}
      </ul>
      <div className={`plan-foot${plan.irreversible ? " irrev" : ""}`}>{plan.footnote}</div>

      {confirming && (
        <label className="confirm">
          <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} style={{ accentColor: "#FF98AB", marginTop: 3 }} />
          I reviewed the list. Run it, knowing it cannot be undone.
        </label>
      )}

      <div className="plan-actions">
        <button className="btn primary" onClick={approve} disabled={running || (confirming && !ack)}>
          {running ? (
            <>
              <span className="spinner" /> Running
            </>
          ) : confirming ? (
            "Run it"
          ) : (
            plan.approveLabel
          )}
        </button>
        <button className="btn ghost" disabled={running} onClick={() => (confirming ? setConfirming(false) : void ds.rejectPlan(serverId, plan.id))}>
          {confirming ? "Back" : plan.source === "request" ? "Reject" : "Ignore"}
        </button>
      </div>
    </article>
  );
}

function FlightLog() {
  const { serverId } = useApp();
  const log = useQuery((ds) => ds.log(serverId), [serverId], true);
  return (
    <>
      <div className="label">Flight log</div>
      <ol className="log">
        {(log.data ?? []).slice(0, 6).map((l) => (
          <li key={l.id}>
            <span className={`mark ${l.ok ? "good" : "bad"}`} aria-label={l.ok ? "Done" : "Problem"}>
              {l.ok ? "✓" : "!"}
            </span>
            <div>
              <div>{l.text}</div>
              <div className="meta">{l.meta}</div>
            </div>
          </li>
        ))}
      </ol>
    </>
  );
}

export function PilotPanel({ scope }: { scope: Scope }) {
  const ds = useDataSource();
  const { serverId } = useApp();
  const engine = useQuery((d) => d.engine(), []);
  const plans = useQuery((d) => d.plans(serverId), [serverId], true);
  const suggestions = useQuery((d) => d.suggestions(serverId, scope), [serverId, scope]);
  const [text, setText] = useState("");
  const [thinking, setThinking] = useState(false);

  const visible = (plans.data ?? []).filter((p) => p.scope === scope && p.status !== "rejected");
  const pending = visible.filter((p) => p.status !== "done");
  const done = visible.filter((p) => p.status === "done");
  const demo = engine.data?.mode === "mock";

  const send = async (value: string) => {
    const v = value.trim();
    if (!v || thinking) return;
    setThinking(true);
    setText("");
    try {
      await ds.ask(serverId, scope, v);
    } finally {
      setThinking(false);
    }
  };
  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    void send(text);
  };

  return (
    <aside className="pilot" aria-label="Pilot">
      <div className="pilot-head">
        <h2 className="h2">Pilot</h2>
        <span className="status">
          <span className="dot" style={{ background: demo ? "var(--warn)" : "var(--good)" }} />
          {demo ? "Demo" : "Connected"}
        </span>
      </div>

      <div className="pilot-body">
        {thinking && (
          <div className="plan" aria-live="polite">
            <div className="plan-kicker">
              <span className="spinner" /> Drafting a plan…
            </div>
          </div>
        )}
        {pending.map((p) => (
          <PlanCard key={p.id} plan={p} />
        ))}
        {!thinking && pending.length === 0 && (
          <div className="plan empty-plan">
            <div className="plan-detail">Nothing waiting. Ask for a change below: Claude drafts a plan, and nothing runs until you approve it.</div>
          </div>
        )}
        {done.map((p) => (
          <PlanCard key={p.id} plan={p} />
        ))}

        {(suggestions.data?.length ?? 0) > 0 && (
          <>
            <div className="label">Suggestions</div>
            <div className="links">
              {suggestions.data!.map((s) => (
                <button key={s.id} onClick={() => void send(s.title)}>
                  {s.title}
                  {s.hint && <small>{s.hint}</small>}
                </button>
              ))}
            </div>
          </>
        )}

        {scope === "overview" && <FlightLog />}
      </div>

      <form className="composer" onSubmit={onSubmit}>
        <div className="ask">
          <input aria-label="Message Claude" placeholder="Ask Claude…" value={text} onChange={(e) => setText(e.target.value)} />
          <button type="submit" aria-label="Send" disabled={!text.trim() || thinking}>
            <Icon name="send" size={14} stroke="#0F0D22" width={2.4} />
          </button>
        </div>
      </form>
    </aside>
  );
}
