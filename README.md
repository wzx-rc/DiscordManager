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
  components/           Shell (server rail, sidebar), PilotPanel, Charts, PermTable, Icon
  screens/              Overview, Channels, Permissions, Members, Placeholder (later screens)
  styles/app.css        theme tokens (indigo night, violet accent) and components
src-tauri/              Rust shell, window config, Windows bundle (NSIS + MSI)
.github/workflows/      Windows build on GitHub Actions, uploads the installers
```

## Screens

- **Overview**: Claude-written headline, key numbers, hour × weekday heatmap, messages per day, loudest channels. 7/30/90 days.
- **Channels & formatting**: naming styles with a Discord-like before/after preview, permission table per channel.
- **Permissions**: matrix per channel, risky overrides highlighted, channels out of sync with their category.
- **Members & roles**: activity breakdown (with data coverage, a quiet member is not a suspect), search, selection, role ladder.
- **Pilot panel** (every screen): plans with a diff (+ / − / ~), Approve / Reject, a second confirmation for anything that cannot be undone, suggestions, flight log, and a box to ask Claude.
- Analytics, Moderation, Cleanup, Snapshots, Settings: planned, placeholder screens.

## Plugging in the real engine

1. Write `src/data/engine/EngineDataSource.ts` implementing `DataSource` (Tauri `invoke` to a Node sidecar, or a local HTTP port).
2. Return it from `createDataSource()` in `src/data/index.ts`.
3. Keep approval in the app: the engine must refuse to run a plan that `approvePlan` did not approve (see the manifest, section 6).

`src-tauri/src/lib.rs` already exposes an `engine_status` command as the first bridge point.
