import { useState, type FormEvent } from "react";
import { useDataSource, useQuery, type Plan } from "../data";
import { useApp } from "../lib/app-state";
import { Icon } from "../components/Icon";

const OP = {
  add: { cls: "mark add", icon: "plus", label: "Add" },
  remove: { cls: "mark ko", icon: "minus", label: "Remove" },
  change: { cls: "mark wait", icon: "tilde", label: "Change" },
} as const;

const STATUS: Record<Plan["status"], [string, string]> = {
  pending: ["Waiting for you", "pill r"],
  waiting: ["Sent to Claude", "pill o"],
  running: ["Running", "pill y"],
  done: ["Done", "pill g"],
  rejected: ["Rejected", "pill d"],
  failed: ["Failed", "pill r"],
};

function PlanCard({ plan, first }: { plan: Plan; first: boolean }) {
  const ds = useDataSource();
  const { serverId, channelStyle } = useApp();
  const [confirming, setConfirming] = useState(false);
  const [ack, setAck] = useState(false);
  const running = plan.status === "running";
  const [statusLabel, statusCls] = STATUS[plan.status];

  const [err, setErr] = useState("");
  const approve = () => {
    if (plan.irreversible && !confirming) return setConfirming(true);
    setErr("");
    ds.approvePlan(serverId, plan.id).catch((e: unknown) => setErr(e instanceof Error ? e.message : String(e)));
  };

  if (plan.status === "waiting") {
    return (
      <article className="panel col gap-14" aria-label="Request sent to Claude">
        <div className="row between" style={{ alignItems: "baseline" }}>
          <p className="eb">Pilot · {plan.eyebrow}</p>
          <span className={statusCls}>{statusLabel}</span>
        </div>
        {plan.request && <div className="quote">“{plan.request}”</div>}
        {plan.detail && <p className="mu small" style={{ margin: 0, lineHeight: 1.5 }}>{plan.detail}</p>}
        <div className="row">
          <button className="btn" onClick={() => void ds.rejectPlan(serverId, plan.id)}>
            Cancel
          </button>
        </div>
      </article>
    );
  }

  return (
    <article className={`panel col gap-16${plan.irreversible ? " danger" : first ? " hl" : ""}`} aria-label={plan.title}>
      <div className="row between" style={{ alignItems: "baseline" }}>
        <p className="eb">Pilot · {plan.eyebrow}</p>
        <span className={statusCls}>{plan.irreversible && plan.status === "pending" ? "Cannot be undone" : statusLabel}</span>
      </div>
      {plan.request && <div className="quote">“{plan.request}”</div>}
      <h2 className="h2">{plan.title}</h2>
      {plan.detail && <p className="mu small" style={{ margin: 0, lineHeight: 1.5 }}>{plan.detail}</p>}
      <ul className="ops">
        {plan.ops.map((op, i) => (
          <li className="chk" key={i}>
            <span className={OP[op.kind].cls} aria-label={OP[op.kind].label}>
              <Icon name={OP[op.kind].icon} size={11} width={2.6} />
            </span>
            <span className="grow">{op.text.replace("{style}", channelStyle.toLowerCase())}</span>
          </li>
        ))}
      </ul>
      <span className={`xs ${plan.irreversible ? "bad" : "mu"}`}>{plan.footnote}</span>

      {err && (
        <span className="small bad" role="alert">
          {err}
        </span>
      )}
      {confirming && (
        <label className="confirm">
          <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} style={{ accentColor: "#F23F43", marginTop: 2 }} />
          I reviewed the list. Run it, knowing it cannot be undone.
        </label>
      )}

      <div className="row">
        <button className={`btn lg ${confirming ? "r" : "y"}`} onClick={approve} disabled={running || (confirming && !ack)}>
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
        <button className="btn lg" disabled={running} onClick={() => (confirming ? setConfirming(false) : void ds.rejectPlan(serverId, plan.id))}>
          {confirming ? "Back" : plan.source === "request" ? "Reject" : "Ignore"}
        </button>
      </div>
    </article>
  );
}

function AskClaude({ onSend, thinking }: { onSend: (t: string) => void; thinking: boolean }) {
  const { serverId } = useApp();
  const suggestions = useQuery((d) => d.suggestions(serverId, "overview"), [serverId]);
  const [text, setText] = useState("");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!text.trim()) return;
    onSend(text.trim());
    setText("");
  };
  return (
    <form className="panel col gap-14" onSubmit={submit}>
      <p className="eb">Ask Claude</p>
      <label htmlFor="ask" className="mu small" style={{ lineHeight: 1.5 }}>
        Say what you want on the server. Claude prepares a plan, and nothing runs until you approve it.
      </label>
      <textarea
        id="ask"
        className="ask"
        rows={3}
        placeholder="Give every category an icon and lock #announcements to Staff"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) submit(e);
        }}
      />
      <div className="row gap-8">
        {suggestions.data?.map((s) => (
          <button type="button" key={s.id} className="btn sm" disabled={thinking} onClick={() => onSend(s.title)}>
            {s.title}
          </button>
        ))}
        <button type="submit" className="btn sm y" style={{ marginLeft: "auto" }} disabled={!text.trim() || thinking}>
          {thinking ? (
            <>
              <span className="spinner" /> Drafting
            </>
          ) : (
            "Send to Claude"
          )}
        </button>
      </div>
    </form>
  );
}

export function PilotSection() {
  const ds = useDataSource();
  const { serverId } = useApp();
  const plans = useQuery((d) => d.plans(serverId), [serverId], true);
  const [thinking, setThinking] = useState(false);
  const open = (plans.data ?? []).filter((p) => p.status === "pending" || p.status === "running" || p.status === "waiting");
  const pendingCount = open.filter((p) => p.status !== "waiting").length;

  const send = async (text: string) => {
    if (thinking) return;
    setThinking(true);
    try {
      await ds.ask(serverId, "overview", text);
    } finally {
      setThinking(false);
    }
  };

  return (
    <section id="pilot" className="col gap-16">
      <div className="sec-head">
        <div className="col gap-8">
          <p className="eb">Pilot</p>
          <h2 className="h2">{pendingCount ? `${pendingCount} plan${pendingCount > 1 ? "s" : ""} waiting for you` : open.length ? "Waiting for Claude" : "Nothing waiting"}</h2>
        </div>
      </div>
      <div className="grid g-2" style={{ alignItems: "start" }}>
        <div className="col gap-16">
          {open.length === 0 && (
            <div className="panel mu small">Nothing waiting. Ask for a change: Claude drafts a plan, and nothing runs until you approve it.</div>
          )}
          {open.map((p, i) => (
            <PlanCard key={p.id} plan={p} first={i === 0} />
          ))}
        </div>
        <div style={{ position: "sticky", top: 20 }}>
          <AskClaude onSend={(t) => void send(t)} thinking={thinking} />
        </div>
      </div>
    </section>
  );
}
