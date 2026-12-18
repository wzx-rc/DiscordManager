# WZX Studio spam watch (Cloudflare Worker)

Runs every minute on Cloudflare (cron `* * * * *`), 24/7, independent of the Discord Pilot app.

- Reads new messages in the watched channels (and their active threads) through the Discord REST API.
- Counts each member's messages (min 3 characters, at most 1 per minute) and gives the unlock roles:
  5 messages -> Rookie (pictures), 15 -> Member (links).
- Same text, link or picture from one member in several channels within 60 s:
  2 channels = copies deleted + muted 1 h, 3 channels = banned + last 24 h of messages deleted.
  Admin is never touched; SPECIAL UNIT, CG SOLDIER and BrickIt roles are only muted.
- Only ids, counts and hashes are stored in D1 (`wzx-spam-watch`), never message text.

Deployed as Worker `wzx-spam-watch` with D1 binding `DB` and plain-text vars (ids, see `worker.js` `cfg()`).
`DRY_RUN = "true"` logs what would be done (table `log`, `dry = 1`) without acting.
The bot token is the `DISCORD_TOKEN` secret, entered by the owner in the Cloudflare dashboard. It never goes through Claude or this repo.

Local test with a fake Discord and SQLite: `node test.mjs true` (dry run) / `node test.mjs false`.
