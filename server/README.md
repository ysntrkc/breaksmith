# Breaksmith sync server

A [Cloudflare Worker](https://developers.cloudflare.com/workers/) that passes encrypted items between the computers of one person. The free plan is enough: an item is a setting, the break counter or some records of the statistics, and rooms sleep while nobody talks.

- `npm install`, then `npm start` runs it on this computer and `npm test` tests it.
- `npx wrangler login` and `npm run deploy` put it on your own Cloudflare account. Set `workers_dev` to `true` in `wrangler.jsonc` first, or add a domain of your own to the Worker. Then set `"syncServer": "wss://breaksmith-sync.<your name>.workers.dev"` in the preferences file of Breaksmith on all computers.
- Pushes to `main` deploy it with `.github/workflows/sync-server.yml`, which needs the secrets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`.

## What the server knows

A sync code has 26 random characters (130 bits). The app derives four things from it with HKDF-SHA-256: the name of the room, its password, the key that encrypts every item (ChaCha20-Poly1305) and the key that turns the names of items into random looking ones (HMAC-SHA-256). The server only gets the first two. It sees when computers connect, their addresses and how big items are.

Rooms that nobody used for 180 days are deleted. The apps bring the data back if they are still used.

## Protocol

`GET /v1/<room>?device=<id>` opens a WebSocket, with the password in the `Authorization` header. `&create=1` makes the room if there is none. The answer is 404 for an unknown room, 403 for a wrong password, 410 for a replaced code and 429 for too many new rooms or computers. Messages are JSON:

| From the app | Answer |
| --- | --- |
| `pull`, `since` | `items` with a higher `seq` than `since`; `more` if there are further ones; `time` of the server |
| `put`, `id`, `key`, `base`, `data` | `done` with the new `seq`; or `conflict` with the current `item` if its `seq` is not `base` (0 for a new item); or `refused` |
| `tell`, `data` | none, the others get `told` |
| `replace` | deletes everything and closes all connections with code 4410, because the code was replaced |
| `ping` (plain text) | `pong` |

The server starts with `hello`, which has the `epoch` of its database and the connected `devices`. It sends `items` whenever another computer changed something, and `joined` and `left` for other computers.
