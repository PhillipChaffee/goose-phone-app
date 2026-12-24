# Goose ACP mock compatibility

**Pass for probe, initialization and the first page of user sessions.**
This Linux loopback check covers the local pin only. Repeat it when the ACP
client or mock protocol changes.

| Input | Revision or SHA-256 |
| --- | --- |
| [Goose 1.46.0 Linux x86-64 archive](https://github.com/block/goose/releases/download/v1.46.0/goose-x86_64-unknown-linux-gnu.tar.gz) | `23f0f37717406cc13bb55232f68932e152eec596643d26a92f9b21410bce4331` verified before extraction |
| Extracted `goose` reporting `1.46.0` | `29b3340ef3d80fd146bf01f752667549c212a09cfd1035acd7ac16457a2e4a89` |
| `goose-acp-client` and `mock-goose-server` | Both at `a34d3134fca047e3d045559e08da7f2673dfebec`, built with `--locked` |

| Check | Goose on 127.0.0.1 port 3284 | Fresh mock on 127.0.0.1 port 3285 |
| --- | --- | --- |
| Wrong synthetic key | Unrun by design | `AuthFailed`, HTTP 401 on probe and upgrade, no ACP calls |
| Valid probe and WebSocket upgrade | `Ok` (406), then 101 | `Ok` (406), then 101 |
| `initialize` | `goose 1.46.0`, ACP 1 | `goose-mock 1.47.0`, ACP 1 |
| Advertised session capabilities | List, close | List, close, delete |
| `session/list` with `types: ["user"]` and snippets | One user row, no cursor | Three user rows, string `nextCursor` |
| `session/new` and `session/prompt` | Zero each | Zero each |

Every row decoded with a nonempty string `sessionId`, string `cwd`, `title`
and `updatedAt`, and `_meta.sessionType` equal to `user`. Both services sent
integer `messageCount`, string `lastMessageSnippet`, `createdAt` and
`lastMessageAt`, and boolean `hasRecipe` and `userSetName` in `_meta`.
The mock also sent `additionalDirectories: []`, which the client ignores.
The mock caps pages at three rows. Its cursor reflects the larger fixture.
Neither pagination nor deletion was exercised. The mock's advertised delete
capability cannot establish support on the pin.

The check used a clean environment, disposable home and Goose profile,
disabled telemetry and synthetic keys. After `goose session list` initialized
the empty database, the fixture inserted one user session and one text
message directly into SQLite. Both counts stayed at one. Goose ran with
`serve --platform desktop --enable-scheduler --host 127.0.0.1 --port 3284`.

The same [ACP smoke example](../../crates/goose-acp-client/examples/goose_smoke.rs)
received only the loopback URL and key on each run. With no mode flag the
example skips configuration and prompts. Local WebSocket traces confirmed
that each successful run sent only `initialize` followed by `session/list`.

## Workload producer recheck

At `16f9dbd` the extracted 1.46.0 binary and archive matched both SHA-256 values above. After resetting the fixtures, the no-mode smoke example reported a successful probe, initialization and user list on both loopback ports. The pin returned the single inserted synthetic row with its title, snippet and one message. The fresh default mock reported 1.47.0 and three first-page user rows including Seeded example chat. The disposable SQLite profile retained one session and one message. This recheck covered the decoded results. It did not repeat the earlier raw frame trace.

## Phase 4 example rename

Both renamed examples built with `cargo build --locked --workspace --examples`.
The workspace previously reported a collision for the two `smoke` binaries.
With separate target names, Cargo produced both binaries without that warning.

The renamed Goose example, with no mode flag, connected to the checksum-verified
1.46.0 release and the fresh mock on separate loopback ports. The release
returned the synthetic chat with its one message. After the check its disposable
database still contained one session and one message. The mock identified itself
as 1.47.0 and returned three user rows. No prompt was sent to either server.
