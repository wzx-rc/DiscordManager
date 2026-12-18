import { useState } from "react";
import { useDataSource, useQuery } from "../data";

function Copy({ text, label }: { text: string; label: string }) {
  const [done, setDone] = useState(false);
  return (
    <button
      className="btn sm"
      onClick={() => {
        void navigator.clipboard.writeText(text).then(() => {
          setDone(true);
          setTimeout(() => setDone(false), 1500);
        });
      }}
    >
      {done ? "Copied" : label}
    </button>
  );
}

function Code({ children }: { children: string }) {
  return (
    <pre className="code" tabIndex={0}>
      {children}
    </pre>
  );
}

export function SettingsSection() {
  const ds = useDataSource();
  const info = useQuery((d) => d.engine(), [], true);
  const mcp = useQuery((d) => d.mcp(), []);
  const guard = useQuery((d) => d.spamGuard(), [], true);
  const [busy, setBusy] = useState(false);
  const i = info.data;
  if (!i?.desktop) return null;
  const m = mcp.data;

  const codeCmd = m ? `claude mcp add --transport http discord-pilot ${m.url} --header "Authorization: Bearer ${m.token}"` : "";
  const desktopJson = m
    ? JSON.stringify(
        { mcpServers: { "discord-pilot": { command: "npx", args: ["-y", "mcp-remote", m.url, "--header", `Authorization:Bearer ${m.token}`] } } },
        null,
        2,
      )
    : "";

  return (
    <section id="settings" className="col gap-16">
      <div className="sec-head">
        <div className="col gap-8">
          <p className="eb">Settings</p>
          <h2 className="h2">Connection and Claude access</h2>
        </div>
      </div>
      <div className="grid g-2" style={{ alignItems: "start" }}>
        <div className="panel col gap-14">
          <p className="eb">Discord</p>
          <div className="chk">
            <span className="grow">Bot</span>
            <span className="mu small">{i.botName ?? "Not connected"}</span>
          </div>
          <div className="chk">
            <span className="grow">Server</span>
            <span className="mu small">{i.guildName ?? "None"}</span>
          </div>
          <div className="chk">
            <span className="grow">Status</span>
            <span className="small" style={{ color: i.error ? "#F23F43" : i.connected ? "#23A55A" : "var(--muted)" }}>
              {i.error ?? i.label}
            </span>
          </div>
          {i.connected && (
            <div className="row">
              <button
                className="btn r"
                disabled={busy}
                onClick={async () => {
                  setBusy(true);
                  await ds.disconnect().catch(() => undefined);
                  setBusy(false);
                  info.reload();
                }}
              >
                Disconnect and forget the token
              </button>
            </div>
          )}
        </div>

        {i.connected && guard.data && (
          <div className="panel col gap-14">
            <p className="eb">Spam guard</p>
            <p className="mu small" style={{ margin: 0, lineHeight: 1.5 }}>
              Catches a member posting the same text, link or picture in several channels within {guard.data.windowSecs} s. In{" "}
              {guard.data.timeoutChannels} channels: the copies are deleted and the member is muted {guard.data.timeoutMinutes} min. With a
              link or a picture in {guard.data.linkBanChannels} channels, or any message in {guard.data.banChannels}: banned, and their last
              24 h of messages deleted. It acts on its own, without a plan to approve, while this app is open. Everything goes to the flight log.
            </p>
            <div className="chk">
              <span className="grow">{guard.data.enabled ? "On" : "Off"}</span>
              <button
                className={guard.data.enabled ? "btn r" : "btn y"}
                disabled={busy}
                onClick={async () => {
                  setBusy(true);
                  await ds.setSpamGuard(!guard.data!.enabled).catch(() => undefined);
                  setBusy(false);
                  guard.reload();
                }}
              >
                {guard.data.enabled ? "Turn off" : "Turn on"}
              </button>
            </div>
          </div>
        )}

        <div className="panel col gap-14">
          <p className="eb">Let Claude pilot the server</p>
          {m?.running ? (
            <>
              <p className="mu small" style={{ margin: 0, lineHeight: 1.5 }}>
                Discord Pilot runs a local MCP server on this PC. Claude can read the server and propose plans, and every plan waits for
                your approval here. Keep the app open while Claude works.
              </p>
              <div className="row between">
                <span className="small">Claude Desktop: Settings › Developer › Edit Config, add this, then quit and reopen Claude (needs Node.js)</span>
                <Copy text={desktopJson} label="Copy config" />
              </div>
              <Code>{desktopJson}</Code>
              <div className="row between">
                <span className="small">Claude Code (if installed): run once in a terminal</span>
                <Copy text={codeCmd} label="Copy command" />
              </div>
              <Code>{codeCmd}</Code>
              <span className="mu xs">The token in these lines lets a program on this PC use the bot through the app. Do not share it.</span>
            </>
          ) : (
            <span className="mu small">The local Claude access starts with the desktop app.</span>
          )}
        </div>
      </div>
    </section>
  );
}
