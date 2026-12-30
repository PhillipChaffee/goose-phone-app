//! Mobile application and host test harness.
#![allow(unused_qualifications, reason = "Dioxus macro expansion")]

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

#[cfg(test)]
mod serverkit;

mod shell;

mod skills;

mod state;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;

#[cfg(test)]
mod testkit;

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
    let _ = app::App;
    eprintln!("Use dx build --ios or dx build --android to run Goose on a phone.");
    std::process::ExitCode::FAILURE
}
