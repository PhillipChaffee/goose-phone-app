# Goose Mobile

[![CI](https://github.com/PhillipChaffee/goose-phone-app/actions/workflows/ci.yml/badge.svg)](https://github.com/PhillipChaffee/goose-phone-app/actions/workflows/ci.yml)
[![Coverage Status](https://coveralls.io/repos/github/PhillipChaffee/goose-phone-app/badge.svg?branch=main)](https://coveralls.io/github/PhillipChaffee/goose-phone-app?branch=main)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Chat with your private Goose server from your iPhone.** Send messages and
attachments, see tool results as they arrive, and answer permission requests.
Follow the [iPhone setup guide](docs/iphone-setup.md) to connect over your tailnet.

Goose Mobile also runs on Android. If you use OpenCode, the **Code** destination
connects independently to your code-agent manager. You can use either backend on its own.

<p align="center">
  <img src="docs/images/code-list.png" alt="The Code screen: two session cards. The first is waiting on you, with an inset panel reading Approve or deny Run: git push origin HEAD and Deny and Approve buttons inside the card" width="32%">
  <img src="docs/images/code-chat.png" alt="A code-agent chat with a file attached to a message, a row of Diff and Pull requests chips above the composer, and attach, model and mode controls inside it" width="32%">
  <img src="docs/images/pull-requests.png" alt="The Pull requests screen: five cards showing open, draft and merged states with their check status, one of which offers a Merge button" width="32%">
</p>

<sub>These screenshots come from an iPhone 17 Pro simulator.
The [style gallery](docs/style-gallery.html) shows the phone screens captured
for layout and contrast checks.</sub>

## Features

- **Full agent chat** — streamed responses rendered as markdown (code blocks, tables, lists), with the agent's reasoning in collapsible sections.
- **Tool visibility and control** — every tool call appears as a card with live status and output, and the agent's permission requests become an approval sheet: allow once, always allow, or reject. A run of two or more settled calls folds to one line, and stays open when anything in it failed or is still running. A code agent blocked on a permission says so on the list, and can be answered from there.
- **Sessions** — browse and resume your server-side sessions. Swipe a saved Goose chat left to rename or delete it. History replays through the same rendering path as live output, so a resumed chat looks identical.
- **Attachments** — send a photo, a screenshot or a file with your message, on either tab. The picker is iOS's own (photo library, camera, Files); images are downscaled on the phone so a 12-megapixel camera file does not become a multi-megabyte request over the tailnet, and anything too large or of a type neither agent can read is refused by name rather than dropped.
- **Model, effort and mode, per session** — two chips on the composer, on one line with the send button. One opens a sheet holding whatever that backend can actually change (provider, model, thinking effort); the other picks the mode a turn runs in — goose's own, or an OpenCode agent. Both state a resolved value rather than naming themselves. What cannot change — the context window on either — is stated as a fact instead of being offered as a control that does nothing.
- **Starting a code session** — a composer, not a form: you write the task and the placeholder names what it will run against. Repository, base branch, model and mode are pills above the keyboard, each opening a sheet that filters once the list is long enough to need it. The model is required.
- **Pull requests** — the work a code agent has pushed, listed with its state and check status, and mergeable from the phone when GitHub says it can be.
- **Built for a phone on a flaky network** — Stop cancels a running turn, dropped connections reconnect automatically and replay history, and half-open sockets (the classic "connected but nothing happens" after switching networks) are detected and recovered.
- **Private by default** — reaches your server over your tailnet, authenticated with a shared secret, with optional certificate pinning.
- **Light and dark** — both follow the system, and `node docs/audit.js both` walks every captured screen in each of them for contrast and geometry.
- **Chats and Code** — the drawer opens Chats, Code, Recipes, Skills, Scheduler, Extensions and Settings. Alongside the goose chats (Chats), Code manages code-agent sessions: per-chat OpenCode containers on your server (one container per chat, spun down when idle, woken when you open them). Start a session against an allowlisted repo with any model, watch it stream, approve its permission asks (including `git push`), review the diff in-app — one collapsible card per file, re-hunked on the device, with reviewed marks — and merge the pull requests its branch has open. Opened chats are cached on-device, so a sleeping chat's transcript appears instantly while its container boots. Server side: [personal-ai-setup `docs/code-agents.md`](https://github.com/PhillipChaffee/personal-ai-setup); client side: issue #2. The protocol layer is [`crates/opencode-client`](crates/opencode-client) (HTTP + SSE via reqwest).

## How it works

```
                    Tailscale (WireGuard)      ┌──────────────────────┐
┌──────────────┐  wss://goose-box.tailnet…/acp │  goose serve (ACP)   │
│ Your device  │ ─────────────────────────────▶│  + tailscaled        │
│ Goose Mobile │                               └──────────────────────┘
│  + Tailscale │  https://brain.tailnet…/chat/ ┌──────────────────────┐
└──────────────┘ ─────────────────────────────▶│  session manager     │
                    HTTP + SSE                 │  → OpenCode per chat │
                                               └──────────────────────┘
```

goose (≥ 1.42) exposes one API: the [Agent Client Protocol](https://agentclientprotocol.com)
— JSON-RPC 2.0 served by `goose serve` at `/acp`. This app speaks it over a
WebSocket.

Code uses one base URL for both the session
manager (`/api/…`, chat lifecycle) and each chat's own `opencode serve` HTTP API
(`/chat/<id>/…`, with events on SSE). The gateway wakes a stopped chat on the
next request to it.

Each protocol layer is a crate of its own, UI-independent and reusable:
[`crates/goose-acp-client`](crates/goose-acp-client) (tokio + tungstenite +
rustls) and [`crates/opencode-client`](crates/opencode-client) (reqwest +
rustls). Neither one knows Dioxus exists.

## Requirements

- A machine to run goose on (any always-on Linux or macOS box) with an AI provider configured
- [Tailscale](https://tailscale.com) on that machine and on your phone — the free tier is plenty
- To build for iOS: a Mac with Xcode. For Android: Android Studio with the NDK
- Only for the Code destination: the code-agent manager on that same box
  ([personal-ai-setup `docs/code-agents.md`](https://github.com/PhillipChaffee/personal-ai-setup)).
  The goose side does not need it

## Quick start

### 1. Run goose as a server

```bash
# Install goose and configure your AI provider once
curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh | bash
goose configure

# Start the server. The secret key is the app's password.
GOOSE_SERVER__SECRET_KEY='pick-a-long-random-secret' \
  goose serve --platform desktop --enable-scheduler --host 127.0.0.1 --port 3284
```

### 2. Put it on your tailnet

With Tailscale running on that machine, and **MagicDNS** + **HTTPS Certificates**
enabled in the [admin console](https://login.tailscale.com/admin/dns):

```bash
sudo tailscale serve --bg 3284
```

Your server is now at `https://<machine>.<tailnet>.ts.net` with a real certificate,
reachable only from your tailnet, with goose still bound to localhost.

Verify everything is in the shape the app needs:

```bash
./scripts/check-server.sh
```

It checks the goose process and version, the secret, what address it listens on,
`tailscale serve`, and the HTTP signals that matter — then prints the exact values
to enter in the app.

### 3. Build and install

Install the Dioxus CLI version used for mobile verification.

```bash
cargo install dioxus-cli@0.7.10 --locked
```

Use an explicit phone target. Host builds support tests and mock servers.
The `--platform desktop` flag above applies only to the Goose server.

**iOS** — see [`docs/iphone-setup.md`](docs/iphone-setup.md) for the full walkthrough
(signing is the fiddly part):

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
dx serve --ios              # simulator
dx serve --ios --device     # your iPhone
dx bundle --ios --release --codesign
```

**Android**:

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi \
                  i686-linux-android x86_64-linux-android
dx serve --android          # emulator
dx serve --android --device # your phone
dx bundle --android         # .aab (--package-types apk for an APK)
```

### 4. Connect

Install Tailscale on your phone, sign in to the same tailnet, turn it on. Then in
the app's settings:

| Field | Value |
| --- | --- |
| **Server URL** | `https://<machine>.<tailnet>.ts.net` |
| **Secret key** | your `GOOSE_SERVER__SECRET_KEY` |
| **TLS certificate fingerprint** | leave empty unless you use `goose serve --tls` (see below) |
| **Working directory on the server** | an absolute path, e.g. `/home/you/projects` |

Tap **Test connection**, then **Save & Connect**.

The **Code agents** section below it is independent: fill it in only if you run
the code-agent manager. The goose side works without it, and vice versa.

| Field | Value |
| --- | --- |
| **Code server URL** | `https://<machine>.<tailnet>.ts.net:4300` |
| **Code server password** | your `OPENCODE_SERVER_PASSWORD` |

<p align="center">
  <img src="docs/images/code-chat.png" alt="A connected code-agent chat in light mode, titled with the repo and its session branch: a message carrying an attached PNG, the agent's replies, and a row of Diff and Pull requests chips above the composer" width="45%">
</p>

## Connection options

| Setup | Server URL | Notes |
| --- | --- | --- |
| `tailscale serve` (recommended) | `https://<machine>.<tailnet>.ts.net` | Real Let's Encrypt certificate, goose stays on localhost |
| goose's own TLS | `https://<host>:3284` | Run `goose serve --tls`; paste the `GOOSED_CERT_FINGERPRINT` it prints into the fingerprint field to pin the self-signed certificate |
| Plain HTTP over the tailnet | `http://<host>:3284` | Works — Tailscale already encrypts the path, and the app's networking is pure Rust so iOS ATS doesn't block it |

## Try both backends with local mocks

Run either command in its own terminal. Neither mock needs an API key.

```bash
cargo run -p mock-goose-server      # http://127.0.0.1:3285, secret mock-secret
cargo run -p mock-opencode-server   # http://127.0.0.1:4399, password mock-code-secret
```

Use the addresses above in iOS Simulator. On the standard Android emulator,
replace `127.0.0.1` with `10.0.2.2`. Use `/home/demo` for the Goose working
directory. Try `slow` to test Stop, `notool` to skip tool calls, `diff` for a
file edit or `nokind` for a tool without a kind. On Code, try `ask` for a
permission request or `fail` for a failed turn.

## Development

The workspace contains the mobile app, two protocol clients and two mock servers.
See the [project guide](AGENTS.md) and the [product vocabulary](CONTEXT.md).

```bash
cargo check --workspace          # must be warning-free
cargo clippy --workspace --all-targets -- -D warnings
cargo test --locked --workspace  # host tests, including mounted phone views
cargo llvm-cov --workspace --fail-under-lines 95 --lcov --output-path lcov.info
cargo llvm-cov report --workspace --summary-only
dx build --ios                  # on macOS with Xcode
dx build --android              # with the Android SDK and NDK
node docs/audit.js both         # UI geometry + contrast in both themes
python3 -B scripts/capture-gallery.py /tmp/applog.txt  # complete mock phone logs
scripts/shoot-simulator.sh chat  # regenerate a README image from the simulator
node scripts/make-og-card.js     # regenerate the project page's social preview
```

The `fast` profile inherits `dev` and sets `opt-level = 2`. Debug builds,
including `fast`, embed `GOOSE_DEV_*` seeds in the binary. Use mock credentials
for development. Release builds ignore the seeds.

`docs/audit.js` rebuilds every captured state as a standalone document, at six
phone sizes from 320×568 to 440×956 — five iPhones and Android's modal 360×800
— and at four text sizes, and checks each for overflow, clipped text, text
spilling a box that never clips, square-cornered surfaces, undersized tap
targets, radius-nesting mistakes and, at the reference size, text below the
WCAG AA contrast threshold. It exits non-zero on a finding. Refresh the
gallery after changing the views. See the [design guide](docs/design.md)
for capture instructions and the rules behind each check.

```
├── src/                     # Dioxus app
│   ├── state/               #   app state and Goose connections
│   ├── chats/               #   Goose sessions, transcripts and permission prompts
│   ├── code/                #   Code chat lifecycle, stream events, cache and review
│   ├── diff.rs              #   re-hunking whole-file patches for a phone screen
│   └── views/               #   Settings / Sessions / Chat / Code / Diff + modals
├── crates/goose-acp-client/ # ACP protocol library (reusable, UI-independent)
├── crates/opencode-client/  # code-agent plane: manager API + OpenCode HTTP/SSE
├── crates/mock-goose-server/    # local Goose server
├── crates/mock-opencode-server/ # local manager and OpenCode servers
├── scripts/check-server.sh  # verify a server is app-ready
├── docs/design.md           # the design rules, and why they are the rules
├── docs/style-gallery.html  # the captured screen states, against the real stylesheet
├── docs/index.html          # the project page, for GitHub Pages from /docs
└── docs/iphone-setup.md     # iPhone deployment walkthrough
```

CI enforces 95% workspace line coverage and reports coverage to Coveralls
using the built-in `GITHUB_TOKEN`.

## Security

- Prefer `tailscale serve`: tailnet-only exposure, real certificates, goose bound to loopback.
- Use a long random `GOOSE_SERVER__SECRET_KEY`. Saved settings omit both the Goose secret key and the Code password.
- Restrict which devices can reach the goose port with [Tailscale ACLs](https://tailscale.com/kb/1018/acls). Note that `tailscale serve` means peers connect on port **443**, not 3284.
- Tool permission prompts are your last line of defense — leave goose in an approval mode for remote use.

## Status

The [mobile release checks](https://github.com/PhillipChaffee/goose-phone-app/pull/348)
record the tested iOS and Android builds and remaining device checks.

## License

MIT — see [LICENSE](LICENSE).
