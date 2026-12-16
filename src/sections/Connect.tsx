import { useState, type FormEvent } from "react";
import { useDataSource, useQuery } from "../data";

/** Shown at the top of the dashboard in the desktop app until a server is connected. */
export function ConnectPanel() {
  const ds = useDataSource();
  const info = useQuery((d) => d.engine(), [], true);
  const guilds = useQuery((d) => d.guilds(), [info.data?.connected, info.data?.needsGuild], true);
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const i = info.data;

  if (!i?.desktop) return null;
  const live = i.connected && !!i.guildId && !i.needsGuild;
  if (live && !i.syncing && !i.error) return null;

  const connect = async (e: FormEvent) => {
    e.preventDefault();
    if (!token.trim()) return;
    setBusy(true);
    setErr("");
    try {
      await ds.connect(token.trim());
      setToken("");
    } catch (x) {
      setErr(x instanceof Error ? x.message : String(x));
    } finally {
      setBusy(false);
      info.reload();
    }
  };

  const pick = async (id: string) => {
    setBusy(true);
    try {
      await ds.selectGuild(id);
    } catch (x) {
      setErr(x instanceof Error ? x.message : String(x));
    } finally {
      setBusy(false);
      info.reload();
    }
  };

  if (live) {
    return (
      <div className={`panel tight row between${i.error ? " danger" : ""}`} role="status">
        <span className="row small">
          {i.syncing && <span className="spinner" />}
          {i.error ?? `Connected to ${i.guildName ?? "your server"}. Reading the message history, the numbers fill in as it goes.`}
        </span>
      </div>
    );
  }

  return (
    <section className="panel hl col gap-16" aria-label="Connect your server">
      <div className="col gap-8">
        <p className="eb">Connect your server</p>
        <h2 className="h2">{i.connected ? "Pick the server to pilot" : "Paste your bot token to go live"}</h2>
        <p className="mu small" style={{ margin: 0, lineHeight: 1.5, maxWidth: 680 }}>
          {i.connected
            ? `${i.botName ?? "The bot"} is connected. Choose which server Discord Pilot should manage.`
            : "Until then, the dashboard shows demo data. The token stays on this PC, in the Windows vault. Find it on the Bot page of the Discord Developer Portal (Reset Token)."}
        </p>
      </div>

      {!i.connected && (
        <form className="row" onSubmit={connect}>
          <label className="field" style={{ flex: "1 1 360px", maxWidth: 560 }}>
            <span className="sr-only">Bot token</span>
            <input type="password" autoComplete="off" spellCheck={false} placeholder="Bot token" value={token} onChange={(e) => setToken(e.target.value)} />
          </label>
          <button className="btn y lg" type="submit" disabled={busy || !token.trim()}>
            {busy ? (
              <>
                <span className="spinner" /> Connecting
              </>
            ) : (
              "Connect"
            )}
          </button>
        </form>
      )}

      {i.connected && (
        <div className="row">
          {(guilds.data ?? []).length === 0 && (
            <span className="mu small">The bot is in no server yet. Open the invite URL from OAuth2 › URL Generator and add it to your server.</span>
          )}
          {(guilds.data ?? []).map((g) => (
            <button key={g.id} className="btn lg" disabled={busy} onClick={() => void pick(g.id)}>
              {g.name || g.id}
            </button>
          ))}
        </div>
      )}

      {(err || i.error) && (
        <span className="small bad" role="alert">
          {err || i.error}
        </span>
      )}
    </section>
  );
}
