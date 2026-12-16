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

## Plugging in the real engine

1. Write `src/data/engine/EngineDataSource.ts` implementing `DataSource` (Tauri `invoke` to a Node sidecar, or a local HTTP port).
2. Return it from `createDataSource()` in `src/data/index.ts`.
3. Keep approval in the app: the engine must refuse to run a plan that `approvePlan` did not approve (see the manifest, section 6).

`src-tauri/src/lib.rs` already exposes an `engine_status` command as the first bridge point.
