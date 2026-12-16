# Discord Pilot

Windows desktop app (Tauri 2 + React 19 + TypeScript) to pilot a Discord server with Claude:
stats, channels and formatting, permissions, members and roles. Claude proposes plans,
you approve them here. Cleanup is one feature among others.

**Status: UI/UX build on demo data.** No bot, no engine yet. Everything you see comes from
`src/data/mock/`, behind a data layer that the real engine will replace.

## Run it

Prerequisites on Windows: Node 22+, Rust (stable, via rustup), and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) (Microsoft C++ Build Tools, WebView2, already on Windows 11).

```powershell
npm install
npm run app:dev      # desktop window with hot reload
npm run app:build    # installer in src-tauri/target/release/bundle/ (nsis .exe and .msi)
```

UI only, in a browser: `npm run dev` then open http://localhost:1420.

## Layout

```
src/
  data/
    types.ts            domain types (overview, channels, permissions, members, plans…)
    DataSource.ts       the only contract the UI depends on
    mock/               MockDataSource + fixtures (fictional "WZX Community")
    index.ts            createDataSource(): the single switch mock → engine
  components/           Sidebar, PermTable, Icon, Skeleton
  sections/             the dashboard sections: Overview, Pilot, Activity, Channels, Members, Log
  styles/app.css        theme tokens (Discord colours, Michroma + Hanken Grotesk) and components
src-tauri/              Rust shell, window config, Windows bundle (NSIS + MSI)
.github/workflows/      Windows build on GitHub Actions, uploads the installers
```

## Dashboard

One long scrolling page, the sidebar jumps between sections:

- **Overview**: Claude-written headline, key numbers, 7/30/90 days.
- **Pilot**: plans from Claude with their steps (+ / − / ~), Approve / Reject, a second confirmation for anything that cannot be undone, and a box to ask Claude.
- **Activity**: messages per day, busiest channels, when people talk, hour × weekday heatmap.
- **Channels**: naming styles with a Discord-like before/after preview, a check-up, and who can do what per channel.
- **Members & roles**: activity breakdown (a quiet member is not a suspect), role ladder, searchable member list. Actions on members become plans to approve.
- **Flight log** and Snapshots.

## Builds

Every push builds the Windows installers on GitHub Actions (`.github/workflows/windows-build.yml`).
Pushes to the default branch publish the release **Discord Pilot (latest)** with the installer and `latest.json`.

**Auto-update:** the installed app checks `latest.json` at launch, installs a newer build on its own and restarts.
Updates are signed: the private key lives only on Wzx's PC (`%USERPROFILE%\.discord-pilot\updater.key`) and in the
repo secret `TAURI_SIGNING_PRIVATE_KEY`; the public key is in `src-tauri/tauri.conf.json`. Each build is versioned
`0.3.<run number>`. Other branches publish a pre-release "Latest build (branch)" for testing.

## The engine (real Discord server)

`src-tauri/src/engine/` runs the bot inside the app (serenity):

- **Connect**: paste the bot token in the app once. It is stored in the Windows vault (Credential Manager), never in files.
  The bot needs the Server Members and Message Content intents, and the Administrator permission for full control.
- **Data**: channels, roles and permissions come from the gateway cache; members are listed once then kept up to date;
  message stats are counts only (no text stored), built live plus a one-time read of the last 90 days (3,000 messages per channel max).
  Files live in `%APPDATA%\com.wzxlabs.discordpilot\guilds\<server id>\`.
- **Plans**: lists of actions (`actions.rs`: permissions, renames, topics, slowmode, channels, roles, members, messages).
  They come from Claude (MCP) or from the app, and run only after **Approve** in the app. A snapshot is taken first;
  `Snapshots › Restore` puts names, topics, categories, permissions and roles back.
- **Claude**: a local MCP server on `http://127.0.0.1:47823/mcp` (bearer token shown in Settings). Settings gives the
  one-line command for Claude Code and the config for Claude Desktop. Requests typed in the app's Ask box wait there until
  Claude picks them up with `get_requests` and answers with `propose_plan`.

In the browser (`npm run dev`) the app keeps using the demo data in `src/data/mock/`.
