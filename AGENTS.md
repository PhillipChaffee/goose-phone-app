# Goose Mobile — project guide

Goose Mobile is a Rust client built with Dioxus 0.7 for iOS and Android.
The primary backend is a remote Goose server. Code connects independently to
a manager and per-chat OpenCode servers. Tailscale is one way to reach them.

- `src/` — the Dioxus app (`src/state/connection.rs` manages the Goose connection and `src/chats/transcript.rs` folds transcript updates)
- `crates/goose-acp-client/` — UI-independent ACP protocol library (tokio + tungstenite + rustls)
- `crates/opencode-client/` — the other backend: the code-agent manager and the per-chat `OpenCode` servers behind it (reqwest + rustls)
- `crates/mock-goose-server/` — protocol-faithful fake goose, for testing without an API key
- `crates/mock-opencode-server/` — the same for the other backend: the
  code-agent manager and the per-chat `OpenCode` servers behind it, so the
  whole Code destination runs with no container engine and no paid key
- `scripts/check-server.sh` — verifies a goose server is in the shape the app needs
- `docs/iphone-setup.md` — end-to-end iPhone deployment walkthrough

Use the [product vocabulary](CONTEXT.md) when naming code, tests, screens and documentation.

Common commands:

```bash
cargo clippy --workspace --all-targets -- -D warnings   # the CI lint gate
cargo test --locked --workspace      # host tests for the app, clients and mocks
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
cargo fmt --all -- --check           # formatting gate
cargo run -p mock-goose-server       # fake goose on :3285 (secret "mock-secret")
cargo run -p mock-opencode-server    # fake code agents on :4399 ("mock-code-secret")
dx build --ios                       # on a Mac with Xcode
dx build --android                   # with Android SDK and NDK
```

**Simulator schedule.** During the refactor, use [milestones only](docs/superpowers/plans/2026-12-12-goose-mobile-refactor.md#simulator-milestones). The owner waived physical iPhone measurements. Use the [Simulator reference](docs/refactor/performance.md#simulator-reference) for this refactor. Run the [two smoke cases](docs/refactor/device.md#phase-boundary-smoke-check) at each phase boundary and reserve the full suite for baseline freeze and release.

**Testing on iOS Simulator.** Run the mock servers in separate terminals on
the Mac. These debug seeds supply defaults on a fresh install. A saved URL or
working directory takes precedence, so check Settings before connecting.

```bash
GOOSE_DEV_SERVER_URL=http://127.0.0.1:3285 \
GOOSE_DEV_SECRET_KEY=mock-secret \
GOOSE_DEV_WORKING_DIR=$PWD \
GOOSE_DEV_CODE_URL=http://127.0.0.1:4399 \
GOOSE_DEV_CODE_PASSWORD=mock-code-secret \
  dx serve --ios
```

Only use mock credentials in build seeds. The compiler embeds them in the
binary when debug assertions are enabled, including the optimized `fast`
profile. Release builds ignore the seeds. For the standard Android emulator,
replace `127.0.0.1` with `10.0.2.2` to reach the host.

The app starts disconnected. Tap **Save & Connect**. `MOCK_FIXTURES=empty` on either fake
gives the connected-and-empty state every empty-list message is written for,
and the code fake takes `slow`, `ask`, `fail` and `notool` as prompt keywords
the way the goose one takes `slow`, `notool`, `diff` and `nokind`. `diff` adds a
file edit with both halves of its diff. Use `nokind` to check the fallback
glyph when the server omits the tool kind.

Lint policy: `[workspace.lints]` in the root `Cargo.toml` turns on clippy's
pedantic, nursery and cargo groups plus restriction picks (`unwrap_used`,
`expect_used`, `panic`, `print_stdout`, ...). Every blanket exception is
justified in that table; one-off exceptions go in the code as
`#[expect(lint, reason = "...")]` — `expect`, not `allow`, so an exception
that stops being needed fails the build instead of rotting. The doc lints do
not take that courtesy: `missing_docs` is deny and `[workspace.lints.rustdoc]`
denies the whole stable rustdoc group, in local builds as well as CI —
`cargo check` fails until the doc exists, and `RUSTDOCFLAGS='-D warnings'
cargo doc` fails on every broken link it carries.

Use comments for constraints that the code cannot express. Document wire and
storage names, defaults, fallback behavior, errors, safety and protocol
requirements. Prefer clear names to repeating signatures or narrating issue
history. Preserve public API docs, license notices and tool directives.

Keep domain spellings in `clippy.toml`'s `doc-valid-idents` when appropriate.
Only show values available from the server in product copy and examples.

Styling: [`docs/design.md`](docs/design.md) is the design guide — where the
look comes from and the rules that produce it (floating chrome, tiered
rounding, borders vs shadows, tap targets). Read it before changing
`assets/shared.css`, which is the whole design system: semantic tokens, light
and dark, with `data-theme` on the root element overriding the system
preference. Keep feature sheets in the cascade order defined by
`src/css.rs`. On iOS, `assets/platform/ios.css` sets the root size from
Dynamic Type. Express sizes in rem so they follow that setting.

**Navigation and testing.** The mobile shell in `src/shell/` uses the
seven destinations in `src/nav.rs`. Preserve the drawer, swipe actions and
pull-to-refresh. The host supports Rust tests and both mock servers.
`cargo run -p goose-mobile` exits with guidance for choosing a mobile target.
An empty `desktop` Cargo feature supports Dioxus CLI 0.7.10 discovery.
Verify both phone builds before changing that marker.

**Layout checks.** Run `node --test scripts/tests/mobile-actions.js` for routine
changes. For layout changes and release candidates use
`MOBILE_LAYOUT_MODE=full node --test scripts/tests/mobile-actions.js`.
See the [approved matrices](docs/refactor/test-scope-review.md#browser-layout-commands).
Run `node docs/audit.js both` and
`node docs/measure-composer.js` after a style change. The audit covers six
phone sizes, four text sizes and both themes. Check safe areas and keyboard
behavior on a simulator or device. Open `docs/style-gallery.html` locally
to review the captured states. Use
`python3 -B scripts/capture-gallery.py /tmp/applog.txt` with complete mock
phone logs to regenerate it and `docs/gallery-states.json` together. Never
edit the generated files by hand.


The toolchain is pinned in `rust-toolchain.toml` and rustup honours it
automatically, so a local `cargo clippy` sees exactly the lints CI sees.
Bumping the channel is a deliberate change: raise it, re-run the gate, and
fix what the newer lints found in the same commit.

This file is the canonical project guide.
