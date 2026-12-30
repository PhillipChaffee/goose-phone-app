//! Mobile application and host test harness.
// Dioxus's rsx!/#[component] macros expand to fully-qualified paths, so
// unused_qualifications fires ~50 times on code no one here can edit. Scoped
// to this crate: the library crates have no macro expansion to excuse and
// keep the lint enforced (that is how the one real occurrence, a qualified
// CryptoProvider::get_default() in goose-acp-client, was found).
#![allow(unused_qualifications, reason = "Dioxus macro expansion")]

// One blank line between every declaration, so five branches each adding a
// module of their own land in five separate hunks instead of one contested
// list.

#[cfg(target_os = "android")]
mod android;

mod app;

mod ask_journal;

mod attach;

mod chats;

#[cfg(test)]
#[path = "../tests/behavior/mod.rs"]
mod behavior;

#[cfg(test)]
mod citations;

mod code;

mod cron;

mod css;

mod diff;

#[cfg(debug_assertions)]
mod domdump;

mod extensions;

mod external_links;

mod icons;

#[cfg(target_os = "ios")]
mod ios;

mod markdown;

mod nav;

mod recipes;

mod scheduler;

#[cfg(test)]
mod selfscan;

// Stands a JSON-RPC server up on a loopback port and connects a real
// `AcpClient` to it, so a feature module's with-a-client half can be driven at
// all. `cfg(test)` like `selfscan` above, so none of it is in any binary.
#[cfg(test)]
mod serverkit;

mod shell;

mod skills;

mod state;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;

// Mounts a view with a real `AppCtx` under it and hands back the markup.
// `cfg(test)` like `selfscan` above, so none of it is in any binary.
#[cfg(test)]
mod testkit;

// Times the three round trips the reader waits on, and prints them.
// `debug_assertions` like `domdump` above, and for its reason: an instrument
// is not something a shipped binary should carry as dead code.
#[cfg(debug_assertions)]
mod timing;

mod viewport;

mod views;

#[cfg(any(target_os = "ios", target_os = "android"))]
fn main() {
    #[cfg(target_os = "ios")]
    dioxus_sdk_storage::set_dir!();
    goose_acp_client::ensure_crypto_provider();
    #[cfg(target_os = "ios")]
    ios::launch();
    #[cfg(target_os = "android")]
    android::launch();
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[allow(
    clippy::print_stderr,
    reason = "Explain why a host build cannot launch the phone app"
)]
fn main() -> std::process::ExitCode {
    // Keep the complete component tree type-checked on build hosts.
    let _ = app::App;
    eprintln!("Use dx build --ios or dx build --android to run Goose on a phone.");
    std::process::ExitCode::FAILURE
}
