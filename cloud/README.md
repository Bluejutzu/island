# The cloud

Keeps the encrypted backups of islands at `cloud.islandapp.dev`. It's a Cloudflare Worker with an R2 bucket.
There are no accounts: an island shows a secret made from its recovery key, and gets the one file that
belongs to it. Nobody can open a backup here, or tell whose it is.

```
bun install
bun run check
bun run dev
```

## Putting it online

`islandapp.dev` has to be a zone in the same Cloudflare account. Once:

```
bunx wrangler@4 login
bunx wrangler@4 r2 bucket create island-backups --jurisdiction eu
bunx wrangler@4 r2 bucket lifecycle add island-backups unused --expire-days 365 --jurisdiction eu
```

The last one deletes what nobody has saved again for a year. The privacy page says so, so don't leave it out.
Then, and after every change: `bun run deploy`.
