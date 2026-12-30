# Goose Mobile

Chat with [Goose](https://github.com/aaif-goose/goose) from your phone.
Goose runs on your server and saves your chats there.

[Server setup](#set-up-goose) · [iPhone and Android](#build-the-app) · [Local demo](#try-it-locally)

<p align="center">
  <a href="docs/images/goose-chats.png"><img src="docs/images/goose-chats.png" alt="Chats with a search box and saved conversations about a picnic, gardening, and a book club" width="31%"></a>
  <a href="docs/images/goose-chat.png"><img src="docs/images/goose-chat.png" alt="A Goose chat in dark mode planning a picnic for six people with two backpacks" width="31%"></a>
  <a href="docs/images/goose-recipes.png"><img src="docs/images/goose-recipes.png" alt="Recipes with a morning brief scheduled for weekdays and a meal plan for Saturdays" width="31%"></a>
</p>

<sub>These screens show sample data. Select an image to enlarge it.</sub>

## Goose on mobile

You can resume chats, switch models, and use skills from your Goose server.

| On your phone | Limits |
| --- | --- |
| Attach images, text files, or PDFs. | Goose cannot browse folders on your phone. |
| Approve or reject tool requests. | Shell commands run on the server. |
| Run or schedule saved recipes. | If a recipe asks for input at launch, start it in Goose Desktop. |
| Turn extensions on or off. | The app cannot complete browser sign-in for extensions. |

## Set up Goose

You need a Goose server (version 1.42 or later) and an AI provider.
Goose sends your requests to that provider.
If your phone already has access to the server, [build the app](#build-the-app).

<details>
<summary>Start Goose on Linux or macOS and connect over Tailscale</summary>

### Start the server

[Install the Goose command-line tool](https://goose-docs.ai/docs/getting-started/installation) on the server.
Choose an AI provider during setup or run `goose configure` afterward.

Create a long, random secret key in a password manager.
On the server, run these commands in Bash. Paste the key at the prompt.

```bash
read -rs -p 'Goose secret key: ' GOOSE_SERVER__SECRET_KEY
echo
export GOOSE_SERVER__SECRET_KEY
goose serve --platform desktop --enable-scheduler --host 127.0.0.1 --port 3284
```

Leave this terminal open. The `--platform desktop` flag applies to the server.
With `--enable-scheduler`, Goose can run recipes even when your phone is off.

### Connect over Tailscale

This setup uses [Tailscale](https://tailscale.com) to connect your devices over a private network called a tailnet.

1. Install Tailscale on the server and your phone.
2. Connect both devices to the same tailnet.
3. In the [Tailscale DNS settings](https://login.tailscale.com/admin/dns), turn on MagicDNS and HTTPS Certificates.
4. In a second terminal on the server, run these commands.

```bash
sudo tailscale serve --bg 3284
tailscale serve status
```

Copy the HTTPS address that forwards to `127.0.0.1:3284`.
It looks like `https://<machine>.<tailnet>.ts.net`.
Use [Tailscale access rules](https://tailscale.com/kb/1018/acls) to limit access to port 443 on the server.

</details>

<details>
<summary>Server diagnostics and other connection options</summary>

If you have this repository on the server, run `./scripts/check-server.sh` from its root.
It reports the Goose version, listening address, and Tailscale status.
The second terminal does not inherit the secret key. To test the key, tap Test connection on your phone.

For direct access on port 3284, Goose must listen on an address that the phone can reach.
If you use `goose serve --tls` with a self-signed certificate, enter `https://<host>:3284` in Settings.
Copy the `GOOSED_CERT_FINGERPRINT` value from the server terminal into the fingerprint field.

Use plain HTTP only over a trusted, encrypted connection. HTTP sends the key without encryption.

</details>

## Build the app

Install [Rust with rustup](https://rustup.rs/) on your build computer.

For iPhone, use a Mac with Xcode. The [iPhone setup guide](docs/iphone-setup.md) covers signing and installation. If your server is ready, start at step 2.

<details>
<summary>Build and install on Android</summary>

Install Android Studio with the Android SDK and NDK.
Enable USB debugging on your phone. Connect it to your computer.
Run these commands on the computer.

```bash
git clone https://github.com/PhillipChaffee/goose-phone-app.git
cd goose-phone-app
cargo install dioxus-cli@0.7.10 --locked
rustup target add aarch64-linux-android armv7-linux-androideabi \
                  i686-linux-android x86_64-linux-android
dx serve --android --device
```

For an emulator, run `dx serve --android`.
To create an Android App Bundle, run `dx bundle --android`.
For an APK, run `dx bundle --android --package-types apk`.

</details>

The [release tests](https://github.com/PhillipChaffee/goose-phone-app/pull/348) passed on the iOS Simulator.
The Android build passed. On the Android emulator, WebView crashed before Settings opened. Android chat still needs testing.

## Connect your phone

Open Settings in Goose Mobile. If you use Tailscale Serve, enter these values.

| Field | Value |
| --- | --- |
| Server URL | The HTTPS address from `tailscale serve status` |
| Secret key | The key you gave Goose at startup |
| TLS certificate fingerprint | Leave this blank. |
| Working directory on the server | The full path to an existing folder, such as `/home/you/projects` |

1. Tap Test connection.
2. When you see “Server reachable, secret accepted ✓”, tap Save & Connect.
3. In Chats, tap New chat. You can choose a model for each chat.
4. Choose a [mode that asks for approval](docs/permission-durability.md#choosing-a-goose-approval-mode) before Goose runs tools.

The phone [saves the server address](docs/where-state-lives.md). It does not save the Goose key or Code password.
After you restart the app, enter your key or password again.

## Use Code

Code is optional and works without Goose. It needs a [manager](crates/opencode-client/src/manager.rs) that runs an OpenCode server for each chat.
Running `opencode serve` alone does not provide that manager.

1. In Settings, find Code agents. Test connection only tests Goose.
2. Enter the Code server URL and Code server password (`OPENCODE_SERVER_PASSWORD`).
3. If Goose is connected, tap Reconnect. Otherwise, tap Save & Connect.
4. Open Code to start a chat.

## Try it locally

The mock servers simulate Goose and Code with sample chats and scripted replies.
You can run either one without an API key.

<details>
<summary>Try Goose in the iOS Simulator</summary>

On an Apple silicon Mac, install Xcode and [Rust](https://rustup.rs/).
In a terminal, download the source and start the mock server.

```bash
git clone https://github.com/PhillipChaffee/goose-phone-app.git
cd goose-phone-app
cargo run -p mock-goose-server
```

In a second terminal, open the same `goose-phone-app` directory. Start the app in the iOS Simulator.

```bash
cargo install dioxus-cli@0.7.10 --locked
rustup target add aarch64-apple-ios-sim
dx serve --ios
```

In Settings, enter `http://127.0.0.1:3285` as the Server URL.
Use `mock-secret` for the Secret key and `/home/demo` for the working directory.
Tap Save & Connect. Send `slow` in a new chat to try Stop.

</details>

<details>
<summary>Try Code or use the Android emulator</summary>

For Code, run `cargo run -p mock-opencode-server` from the repository root in a separate terminal.
Use `http://127.0.0.1:4399` as the Code server URL and `mock-code-secret` as the password.
Send `ask` to see a permission request.

On the standard Android emulator, replace `127.0.0.1` with `10.0.2.2` for either server.

</details>

## Development

The [project guide](AGENTS.md) lists build and test commands. The [design guide](docs/design.md) explains the layout tests.
See the [product vocabulary](CONTEXT.md) for the difference between a chat and a session.

The [Goose client](crates/goose-acp-client) uses the [Agent Client Protocol](https://agentclientprotocol.com) over a WebSocket at `/acp`.
The [Code client](crates/opencode-client) uses `/api/` for the manager and `/chat/<id>/` for each OpenCode server.

Use only mock credentials in `GOOSE_DEV_*` variables.
Debug builds, including the `fast` profile, embed these values in the app.
Release builds ignore them.

[![CI](https://github.com/PhillipChaffee/goose-phone-app/actions/workflows/ci.yml/badge.svg)](https://github.com/PhillipChaffee/goose-phone-app/actions/workflows/ci.yml)
[![Coverage Status](https://coveralls.io/repos/github/PhillipChaffee/goose-phone-app/badge.svg?branch=main)](https://coveralls.io/github/PhillipChaffee/goose-phone-app?branch=main)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
