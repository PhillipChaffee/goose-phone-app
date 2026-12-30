use dioxus::prelude::*;

use crate::state::AppCtx;

#[derive(Clone, Copy)]
pub(crate) struct Mount {
    seed: fn(&AppCtx),
    view: fn() -> Element,
}

impl PartialEq for Mount {
    fn eq(&self, _other: &Self) -> bool {
        false
    }
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component, not like a fn"
)]
fn Harness(props: Mount) -> Element {
    let ctx = crate::state::use_app_ctx_provider();
    use_hook(|| (props.seed)(&ctx));
    (props.view)()
}

pub(crate) fn mounted_view(seed: fn(&AppCtx), view: fn() -> Element) -> VirtualDom {
    let _ = storage_dir();
    VirtualDom::new_with_props(Harness, Mount { seed, view })
}

pub(crate) fn render(view: fn() -> Element) -> String {
    render_seeded(|_| {}, view)
}

pub(crate) fn render_seeded(seed: fn(&AppCtx), view: fn() -> Element) -> String {
    let mut dom = mounted_view(seed, view);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

pub(crate) fn render_settled(seed: fn(&AppCtx), view: fn() -> Element) -> String {
    const SETTLE_PASSES: usize = 8;
    const SETTLE_SLICE: std::time::Duration = std::time::Duration::from_millis(20);

    let mut dom = mounted_view(seed, view);
    dom.rebuild_in_place();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build();
    if let Ok(runtime) = runtime {
        runtime.block_on(async {
            for _ in 0..SETTLE_PASSES {
                let _ = tokio::time::timeout(SETTLE_SLICE, dom.wait_for_work()).await;
                dom.render_immediate_to_vec();
            }
        });
    }
    dioxus_ssr::render(&dom)
}

#[expect(
    clippy::expect_used,
    reason = "a probe that rendered without publishing its context is a broken \
              harness, and every test built on it would assert against nothing \
              — failing loudly here is the whole point"
)]
pub(crate) fn with_ctx<T>(seed: fn(&AppCtx), f: impl FnOnce(&AppCtx) -> T) -> T {
    let _ = storage_dir();
    let captured: std::rc::Rc<std::cell::RefCell<Option<AppCtx>>> = std::rc::Rc::default();
    let sink = std::rc::Rc::clone(&captured);
    let mut dom = VirtualDom::new_with_props(
        Probe,
        ProbeProps {
            seed,
            sink: SinkCell(sink),
        },
    );
    dom.rebuild_in_place();
    let ctx = captured
        .borrow_mut()
        .take()
        .expect("the probe rendered, so it published its context");
    dom.in_runtime(|| f(&ctx))
}

#[derive(Clone)]
struct SinkCell(std::rc::Rc<std::cell::RefCell<Option<AppCtx>>>);

impl PartialEq for SinkCell {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone)]
struct ProbeProps {
    seed: fn(&AppCtx),
    sink: SinkCell,
}

impl PartialEq for ProbeProps {
    fn eq(&self, _other: &Self) -> bool {
        false
    }
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component, not like a fn"
)]
fn Probe(props: ProbeProps) -> Element {
    let ProbeProps { seed, sink } = props;
    let ctx = crate::state::use_app_ctx_provider();
    use_hook(move || {
        seed(&ctx);
        *sink.0.borrow_mut() = Some(ctx);
    });
    rsx! {}
}

pub(crate) fn storage_dir() -> std::path::PathBuf {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("goose-mobile-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dioxus_sdk_storage::set_directory(dir.clone());
        anchor_subscriptions();
        dir
    })
    .clone()
}

pub(crate) fn discard_staged_writes(
    target: &std::path::Path,
) -> std::io::Result<std::path::PathBuf> {
    let marker = target.with_added_extension("discard-staged");
    std::fs::write(&marker, [])?;
    Ok(marker)
}

pub(crate) fn discard_staged_if_marked(target: &std::path::Path, source: &std::path::Path) {
    if target.with_added_extension("discard-staged").is_file() {
        let _ = std::fs::remove_file(source);
    }
}

thread_local! {
    static SCOPE: std::cell::RefCell<Option<String>> = const {
        std::cell::RefCell::new(None)
    };
}

pub(crate) struct StorageScope(Option<String>);

impl StorageScope {
    pub(crate) fn pinned(prefix: &str) -> Self {
        let _ = storage_dir();
        Self(SCOPE.with(|slot| slot.replace(Some(prefix.to_owned()))))
    }

    pub(crate) fn fresh() -> Self {
        Self::pinned(&next_prefix())
    }
}

impl Drop for StorageScope {
    fn drop(&mut self) {
        SCOPE.with(|slot| *slot.borrow_mut() = self.0.take());
    }
}

pub(crate) fn in_storage_scope<T>(prefix: &str, f: impl FnOnce() -> T) -> T {
    let _scope = StorageScope::pinned(prefix);
    f()
}

pub(crate) fn storage_key(key: &str) -> String {
    SCOPE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map_or_else(|| key.to_owned(), |prefix| format!("{prefix}{key}"))
    })
}

pub(crate) fn mount_prefix() -> String {
    let _ = storage_dir();
    SCOPE
        .with(|slot| slot.borrow().clone())
        .unwrap_or_else(next_prefix)
}

fn next_prefix() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    format!(
        "mount{}-",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}

fn anchor_subscriptions() {
    use dioxus_sdk_storage::StorageSubscriber;
    let held =
        <crate::ask_journal::Backing as StorageSubscriber<crate::ask_journal::Backing>>::subscribe::<
            Vec<crate::ask_journal::AskRecord>,
        >(&"lost_asks".to_owned());
    std::mem::forget(held);
}

#[cfg(test)]
mod tests {
    use super::{render, render_seeded, render_settled, with_ctx};

    use dioxus::prelude::*;

    #[test]
    fn a_view_renders_with_a_real_context_under_it() {
        let html = render(|| rsx! { crate::views::settings::SettingsView {} });
        assert!(
            html.contains("Server"),
            "the settings view rendered {} bytes and none of them are its \
             server card — the harness is mounting something that is not the \
             view: {}",
            html.len(),
            &html[..html.len().min(400)]
        );
    }

    #[test]
    fn the_seed_is_visible_to_the_view_it_mounts() {
        let empty = render(|| rsx! { crate::views::sessions::SessionsView {} });
        assert!(
            empty.contains("No sessions yet"),
            "an unseeded mount should be on the empty arm: {}",
            &empty[..empty.len().min(300)]
        );

        let seeded = render_seeded(
            |ctx| {
                let mut sessions = ctx.chats.sessions;
                sessions.set(vec![goose_acp_client::SessionInfo {
                    session_id: "s-1".to_owned(),
                    cwd: None,
                    title: Some("Tailscale certificate rotation".to_owned()),
                    updated_at: None,
                    meta: None,
                }]);
            },
            || rsx! { crate::views::sessions::SessionsView {} },
        );
        assert!(
            seeded.contains("Tailscale certificate rotation"),
            "the seeded session's title never reached the markup, so the seed \
             is not visible to the view it mounts: {}",
            &seeded[..seeded.len().min(400)]
        );
        assert!(
            !seeded.contains("No sessions yet"),
            "the view rendered rows AND the empty state at once"
        );
    }

    #[test]
    fn a_write_after_the_last_mount_is_dropped_does_not_panic() {
        use dioxus_sdk_storage::StorageBacking;

        super::in_storage_scope("", || {
            drop(render(|| rsx! { crate::views::settings::SettingsView {} }));

            <crate::ask_journal::Backing as StorageBacking>::set(
                "lost_asks".to_owned(),
                &Vec::<crate::ask_journal::AskRecord>::new(),
            );
        });
    }

    #[test]
    fn a_saved_setting_survives_the_mount_that_saved_it() {
        use crate::state::Settings;

        const SAVED: &str = "/srv/kept-across-a-launch";

        fn nothing() -> Element {
            rsx! {}
        }

        assert_eq!(
            with_ctx(|_| {}, |ctx| ctx.settings.peek().working_dir.clone()),
            String::new(),
            "an unpinned mount inherited a working directory from somewhere, so \
             mounts are not isolated and every test's result depends on the \
             order the suite happened to run in"
        );

        super::in_storage_scope("survives-", || {
            let _ = render_settled(
                |ctx| {
                    let mut settings = ctx.settings;
                    settings.set(Settings {
                        working_dir: SAVED.to_owned(),
                        ..Settings::default()
                    });
                },
                nothing,
            );
            assert_eq!(
                with_ctx(|_| {}, |ctx| ctx.settings.peek().working_dir.clone()),
                SAVED,
                "a second mount in the same namespace did not see what the first \
                 one saved, so `settings` is not reaching the disk — which is \
                 the whole of #220"
            );
        });
    }

    #[test]
    fn the_saved_settings_file_holds_no_credential() {
        use crate::state::Settings;
        use dioxus_sdk_storage::StorageBacking as _;

        let dir = super::storage_dir();
        crate::ask_journal::Backing::set(
            "settings_credential_probe".to_owned(),
            &Settings {
                server_url: "http://brain:3285".to_owned(),
                secret_key: "s3cr3t-goose".to_owned(),
                fingerprint: "ab:cd".to_owned(),
                working_dir: "/srv/work".to_owned(),
                code_server_url: "http://brain:4399".to_owned(),
                code_password: "s3cr3t-code".to_owned(),
            },
        );

        let path = dir.join("settings_credential_probe");
        assert!(
            path.is_file(),
            "no settings file was written at all, so this check is about \
             nothing: {}",
            path.display()
        );

        let read: Settings =
            crate::ask_journal::Backing::get(&"settings_credential_probe".to_owned())
                .unwrap_or_else(Settings::default);
        assert_eq!(
            (read.server_url.as_str(), read.working_dir.as_str()),
            ("http://brain:3285", "/srv/work"),
            "the four non-secret fields did not survive the round trip, so \
             skipping the other two cost the ones that were meant to persist"
        );
        assert_eq!(
            (read.secret_key, read.code_password),
            (
                Settings::default().secret_key,
                Settings::default().code_password
            ),
            "a secret came back off the disk, so it went to the disk"
        );
    }

    #[test]
    fn one_mount_does_not_leak_into_the_next() {
        let seeded = render_seeded(
            |ctx| {
                let mut sessions = ctx.chats.sessions;
                sessions.set(vec![goose_acp_client::SessionInfo {
                    session_id: "s-1".to_owned(),
                    cwd: None,
                    title: Some("Leaky session".to_owned()),
                    updated_at: None,
                    meta: None,
                }]);
            },
            || rsx! { crate::views::sessions::SessionsView {} },
        );
        assert!(
            seeded.contains("Leaky session"),
            "the seeded mount lost its own state before the comparison"
        );

        let fresh = render(|| rsx! { crate::views::sessions::SessionsView {} });
        assert!(
            !fresh.contains("Leaky session"),
            "a second mount inherited the first one's seeded session, so the \
             signals are process-global and every test's result depends on the \
             order the suite happened to run in"
        );
        assert!(
            fresh.contains("No sessions yet"),
            "a fresh mount is not on the empty arm: {}",
            &fresh[..fresh.len().min(300)]
        );
    }
}
