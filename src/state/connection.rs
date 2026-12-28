//! Goose connection setup, event-pump supervision, and reconnects.

use std::time::Duration;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use goose_acp_client::{AcpClient, AcpEvent, ConnectConfig, DisconnectCause, PermissionToken};
use serde_json::Value;
use tokio::sync::mpsc;

use super::ownership::{AccountChoice, Backend, Owner, RequestId};
use super::{now_secs, AppCtx, ChatState, ConfigRequests, ConnState, RemoteList, Settings};
use crate::ask_journal;
use crate::chats::permissions::{clear_after_disconnect, finish_permission, receive_permission};
use crate::chats::sessions::reload_chat;
use crate::chats::transcript::apply_update;

/// Both Settings actions must reject malformed input before starting a request.
/// Blank input preserves the client's default certificate verification.
pub(crate) fn connect_config(settings: &Settings) -> Result<ConnectConfig, String> {
    let fingerprint = goose_acp_client::parse_fingerprint(&settings.fingerprint)?;
    Ok(ConnectConfig {
        base_url: settings.server_url.clone(),
        secret: settings.secret_key.clone(),
        fingerprint,
    })
}

/// Automatic retries stay in the existing login and advance the transport.
pub(crate) async fn connect_goose(ctx: &AppCtx) -> bool {
    let saved = ctx.settings.peek().clone();
    dial(ctx, saved, false, AccountChoice::Reconnect).await
}

pub(crate) async fn establish_with_settings(
    ctx: &AppCtx,
    draft: Settings,
    choice: AccountChoice,
) -> bool {
    dial(ctx, draft, true, choice).await
}

fn invalidate_connection(ctx: &AppCtx) -> RequestId {
    ctx.chats
        .config_requests
        .clone()
        .set(ConfigRequests::default());
    let next = ctx.goose_attempt.peek().next();
    ctx.goose_attempt.clone().set(next);
    ctx.recipes.list.clone().write().retire();
    ctx.skills.list.clone().write().retire();
    ctx.scheduler.list.clone().write().retire();
    ctx.scheduler.history.clone().write().retire();
    ctx.extensions.list.clone().write().retire();
    ctx.recipes.scheduling_unsupported.clone().set(false);
    ctx.scheduler.started_here.clone().write().clear();
    ctx.extensions.toggle.clone().set(None);
    ctx.extensions.busy.clone().set(false);
    let previous = ctx.client.peek().clone();
    if let Some(client) = previous {
        client.close();
        ctx.client.clone().set(None);
        ctx.update_journal(|entries| ask_journal::forget_open(entries, now_secs()));
    }
    ctx.chats.replay_drain.clone().set(None);
    ctx.interrupt_turns();
    ctx.chats.running_sessions.clone().write().clear();
    ctx.chats.chat.clone().write().running = false;
    ctx.chats.goose_pending_permissions.clone().write().clear();
    ctx.chats.permission_tokens.clone().write().clear();
    ctx.chats.permission_writes.clone().write().clear();
    *ctx.chats.session_list_generation.clone().write() += 1;
    ctx.chats.sessions_loading.clone().set(false);
    next
}

fn end_goose_login(ctx: &AppCtx) {
    ctx.goose_login.clone().set(false);
    ctx.goose_owner.clone().set(Owner::fresh());
    ctx.chats.sessions.clone().write().clear();
    ctx.chats.sessions_next.clone().set(None);
    ctx.chats.sessions_query.clone().write().clear();
    ctx.chats.chat.clone().set(ChatState::default());
    ctx.chats.chat_draft.clone().write().clear();
    ctx.chats.unsent_prompts.clone().write().clear();
    ctx.chats.goose_turns.clone().write().clear();
    ctx.chats.session_creations.clone().write().clear();
    ctx.chats.draft_sessions.clone().write().clear();
    ctx.chats.chat_drafts.clone().write().clear();
    ctx.chats.goose_picker_generations.clone().write().clear();
    ctx.chats.attachments.clone().write().clear();
    ctx.chats.usage.clone().set(None);
    ctx.chats.config_options.clone().write().clear();
    ctx.active_journal.clone().set(None);
    ctx.permission_journal.clone().write().clear();
    crate::attach::clear_picks(ctx, crate::attach::AttachTarget::Goose);
    crate::recipes::close(ctx);
    crate::skills::close(ctx);
    crate::scheduler::close(ctx);
    *ctx.scheduler.poll.clone().write() += 1;
    ctx.extensions.open.clone().set(None);
    ctx.extensions.setup.clone().set(None);
    ctx.extensions
        .sheet
        .clone()
        .set(crate::extensions::Sheet::Closed);
    ctx.extensions
        .screen
        .clone()
        .set(crate::extensions::Screen::List);
    forget_server_lists(ctx);
}

fn begin_connection_attempt(ctx: &AppCtx, draft: &Settings, choice: AccountChoice) -> RequestId {
    let changed = *ctx.goose_login.peek()
        && (choice != AccountChoice::Reconnect || !draft.same_goose_login(&ctx.settings.peek()));
    let attempt = invalidate_connection(ctx);
    if changed {
        end_goose_login(ctx);
    } else {
        let next = ctx.goose_owner.peek().reconnected();
        ctx.goose_owner.clone().set(next);
    }
    attempt
}

async fn dial(ctx: &AppCtx, draft: Settings, manual: bool, choice: AccountChoice) -> bool {
    let mut conn = ctx.conn;
    let mut client_slot = ctx.client;
    let mut want = ctx.want_connected;
    let attempt = begin_connection_attempt(ctx, &draft, choice);
    let cfg = match connect_config(&draft) {
        Ok(cfg) => cfg,
        Err(e) => {
            conn.set(ConnState::Failed(e));
            return false;
        }
    };

    conn.set(ConnState::Connecting);

    // Around the connect rather than around the function, so the number is
    // TLS + the WebSocket upgrade + `initialize` and not the signal writes
    // either side of it. The failure arm is marked too: a refused or timed-out
    // connect is the wait a reader is most likely to complain about.
    #[cfg(debug_assertions)]
    let t = crate::timing::start();
    let result = AcpClient::connect_tracked(&cfg).await;
    if *ctx.goose_attempt.peek() != attempt {
        if let Ok((stale, _, _)) = result {
            stale.close();
        }
        return false;
    }
    match result {
        Ok((client, events, info)) => {
            #[cfg(debug_assertions)]
            crate::timing::done("establish", t);
            if let Err(error) = ctx.bind_account(Backend::Goose, &draft, choice) {
                client.close();
                conn.set(ConnState::Failed(error));
                return false;
            }
            if manual {
                let mut settings = ctx.settings;
                let mut saved = settings.write();
                saved.server_url = draft.server_url;
                saved.secret_key = draft.secret_key;
                saved.fingerprint = draft.fingerprint;
                saved.working_dir = draft.working_dir;
            }
            ctx.goose_login.clone().set(true);
            client_slot.set(Some(client));
            want.set(true);
            // Before the state says Connected, because every one of the four
            // mount effects that refills these is keyed on exactly that
            // signal: they must see the emptied list, not the last server's.
            forget_server_lists(ctx);
            let agent = if info.agent_version.is_empty() {
                info.agent_name
            } else {
                format!("{} {}", info.agent_name, info.agent_version)
            };
            conn.set(ConnState::Connected { agent });
            let ctx = *ctx;
            let owner = ctx.goose_owner.peek().clone();
            let drain = ReplayDrain::new(&ctx);
            spawn_forever(async move { pump_for(&ctx, events, &owner, drain).await });
            true
        }
        Err(e) => {
            #[cfg(debug_assertions)]
            crate::timing::done("establish.failed", t);
            conn.set(ConnState::Failed(e.to_string()));
            false
        }
    }
}

/// Forget what the last connection said, so "fetched once" means once per
/// CONNECTION rather than once per process.
///
/// Skills and Scheduler only load on demand. Keeping the previous rows
/// across a server switch would skip the request to the new server (#317).
///
/// A RECONNECT TO THE SAME SERVER PAYS FOR THIS, one GET per list per screen
/// that is up. That is the price `use_arrival_refresh` already names for the
/// same trade — "a duplicate GET over Tailscale is cheaper than a hand-kept
/// list of exceptions" — and the alternative is a policy that cannot tell a
/// reconnect from a different server, because at this point nothing can: an
/// `AcpClient` is built fresh here every time and carries no identity from the
/// last one.
///
/// THE WHOLE `RemoteList` GOES, not just `items`. `unsupported` and `inline_error` are
/// statements about a server too, and `RemoteList::settle` already says so in as
/// many words — *"a phone that reconnected to a different one must be able to
/// say so"*. Leaving `unsupported` behind would hide a feature the new server
/// has; leaving `inline_error` behind would keep the last server's failure on screen
/// under the new one's list.
fn forget_server_lists(ctx: &AppCtx) {
    let (mut recipes, mut skills) = (ctx.recipes.list, ctx.skills.list);
    let (mut scheduler, mut extensions) = (ctx.scheduler.list, ctx.extensions.list);
    *recipes.write() = RemoteList::new();
    *skills.write() = RemoteList::new();
    *scheduler.write() = RemoteList::new();
    *extensions.write() = RemoteList::new();
    ctx.extensions.warnings.clone().write().clear();
    ctx.scheduler.history.clone().write().clear();
}

pub(crate) fn disconnect(ctx: &AppCtx) {
    let mut want = ctx.want_connected;
    want.set(false);
    invalidate_connection(ctx);
    end_goose_login(ctx);
    ctx.conn.clone().set(ConnState::Disconnected);
}

// ACP sends history notifications before the load reply, but the actor
// delivers them on a different channel from the RPC result. Acknowledge
// only after folding the queue present when this pump receives the fence.
// Later traffic cannot extend the snapshot or starve the load.
pub(super) struct ReplayDrain {
    requests: mpsc::UnboundedReceiver<tokio::sync::oneshot::Sender<()>>,
    pending: Option<(usize, tokio::sync::oneshot::Sender<()>)>,
}

impl ReplayDrain {
    pub(super) fn new(ctx: &AppCtx) -> Self {
        let (tx, requests) = mpsc::unbounded_channel();
        ctx.chats.replay_drain.clone().set(Some(tx));
        Self {
            requests,
            pending: None,
        }
    }

    async fn next<T>(&mut self, events: &mut mpsc::Receiver<T>) -> Option<T> {
        loop {
            if let Some((remaining, done)) = self.pending.take() {
                if remaining > 0 {
                    self.pending = Some((remaining - 1, done));
                    return events.recv().await;
                }
                let _ = done.send(());
            }
            tokio::select! {
                biased;
                request = self.requests.recv() => {
                    self.pending = Some((events.len(),request?));
                }
                event = events.recv() => return event,
            }
        }
    }
}

pub(crate) async fn drain_replay(ctx: &AppCtx, owner: &Owner) {
    if !ctx.owns_goose(owner) {
        return;
    }
    let (tx, done) = tokio::sync::oneshot::channel();
    if ctx
        .chats
        .replay_drain
        .peek()
        .as_ref()
        .is_some_and(|requests| requests.send(tx).is_ok())
    {
        let _ = done.await;
    }
}

/// Read events off the connection and fold them into UI state.
pub(super) async fn pump_for(
    ctx: &AppCtx,
    mut events: mpsc::Receiver<(AcpEvent, Option<PermissionToken>)>,
    owner: &Owner,
    mut drain: ReplayDrain,
) {
    while let Some((event, token)) = drain.next(&mut events).await {
        if !ctx.owns_goose(owner) {
            break;
        }
        match event {
            AcpEvent::Update { session_id, update } => {
                apply_update(ctx, &session_id, update);
            }
            AcpEvent::GooseUpdate { session_id, update } => {
                update_usage(ctx, &session_id, &update);
            }
            AcpEvent::Permission(request) => receive_permission(ctx, request, token),
            AcpEvent::RequestCancelled { request_id } => {
                finish_permission(ctx, &request_id, &Ok(()));
            }
            AcpEvent::Disconnected { reason, cause } => {
                handle_disconnect(ctx, owner, cause, &reason);
                break;
            }
        }
    }
}

fn update_usage(ctx: &AppCtx, session_id: &str, update: &Value) {
    if ctx.chats.chat.peek().session_id.as_deref() != Some(session_id)
        || update.get("sessionUpdate").and_then(Value::as_str) != Some("usage_update")
    {
        return;
    }
    let used = update.get("used").and_then(Value::as_u64);
    let limit = update.get("contextLimit").and_then(Value::as_u64);
    if let (Some(used), Some(limit)) = (used, limit) {
        let mut usage = ctx.chats.usage;
        usage.set(Some((used, limit)));
    }
}

fn handle_disconnect(ctx: &AppCtx, owner: &Owner, cause: DisconnectCause, reason: &str) {
    // A SOCKET THIS SIDE CLOSED IS NOT A CONNECTION THAT WAS LOST,
    // and this arm used to read `want_connected` without asking
    // which. `close()` has exactly two callers: [`disconnect`],
    // which drops the flag first, and [`connect_goose`], which closes
    // the old client in the middle of opening its replacement — so
    // `Local` with the flag still set means a reconnect is already
    // in flight, or has already finished. `DisconnectCause` exists
    // for precisely this distinction and says so at its
    // declaration: "reconnecting from Settings closes the live
    // client while that flag is still true, so 'we wanted to be
    // connected and are not' covers both a dropped tailnet and a
    // deliberate press of Connect".
    //
    // Without the guard this event wiped `ctx.client`, painted
    // "Connection lost" over a connection that was already up, and
    // armed a dialler against it. Measured: two calls to `connect_goose` in a
    // row left the app holding no client and reporting Failed with
    // a live socket open. With the ramp's sleep still in front of
    // that dialler the damage was one extra reconnect a couple of
    // seconds later, which is why it went unnoticed; with the sleep
    // moved behind the attempt (#319) the same probe made 149
    // requests before the test gave up, because each replacement
    // closed the one before it. Bounded rather than merely slowed:
    // every connection the storm opened was closed by an
    // `connect_goose`, so every one of those closes is now `Local` and
    // says nothing.
    let superseded = cause == DisconnectCause::Local && *ctx.want_connected.peek();
    if !superseded {
        ctx.client.clone().set(None);
    }
    ctx.chats.chat.clone().write().running = false;
    ctx.chats.running_sessions.clone().write().clear();

    clear_after_disconnect(ctx, cause);
    // The turns, the asks and the journal above are all statements
    // about the socket that died, and they are true whichever kind
    // of death it was. The badge and the dialler are statements
    // about the app's connection, and a superseded socket does not
    // get to make those: `connect_goose` owns both from the moment it
    // closed this one, and will report its own success or failure.
    //
    // A reconnect from Settings that FAILS therefore no longer
    // arms a retry. It never should have: the retry came from this
    // event wiping a connection that had just been replaced, and a
    // first-ever connect that fails has never had one either. The
    // reader is left on Settings, with the failure on screen and
    // the button that produced it under their thumb.
    if !superseded {
        if *ctx.want_connected.peek() {
            ctx.conn
                .clone()
                .set(ConnState::Failed(format!("Connection lost: {reason}")));
            let ctx = *ctx;
            let lost = owner.clone();
            spawn_forever(async move {
                if ctx.owns_goose(&lost) {
                    reconnect_loop(&ctx).await;
                }
            });
        } else {
            ctx.conn.clone().set(ConnState::Disconnected);
        }
    }
}

/// Retry until connected or the user disconnects: try at once, then a quick
/// ramp, then a steady 30-second cadence (which covers long VPN outages).
///
/// EVERY ATTEMPT IS PRECEDED BY ITS GUARDS RATHER THAN BY A SLEEP (#319), and
/// that is the whole shape of this loop. It used to sleep first and ask
/// afterwards, which put a two-second floor under every reconnect — paid in
/// full by a blip that would have re-dialled instantly, and paid while the
/// screen says "Connection lost". The two questions are still asked
/// immediately before each attempt, so what the old order was protecting is
/// protected: a user who presses Disconnect during the ramp is not dialled
/// back out, and a phone that came back some other way does not get a second
/// connection hung off it. Those are properties of where the guards sit
/// RELATIVE TO THE ATTEMPT; the sleep was never what enforced them.
///
/// WHAT THIS DOES NOT FIX, and the comment that used to stand here got wrong.
/// It said the cadence "covers … phone sleep — suspended timers resume on
/// wake", which reads as reassurance and is not: they resume with the
/// REMAINDER. `std::time::Instant` on Apple targets is `CLOCK_UPTIME_RAW` —
/// "a clock that increments monotonically … but that does not increment while
/// the system is asleep" (the pinned toolchain quotes the man page at
/// `library/std/src/sys/time/unix.rs:55-67`, rust 1.98.0; the platform table
/// at `library/std/src/time.rs:116` says the same) — and tokio's `Instant`
/// wraps `std::time::Instant`. So a `sleep(30)` in flight when the lid closes
/// still has almost thirty seconds to serve when it opens, and this reorder
/// does not shorten it. What the reorder fixes is every reconnect that STARTS
/// after the wake, which is the ordinary lid case: sleeping kills the socket,
/// the transport reports it, and the loop spawned off that report now dials
/// immediately instead of two seconds later.
///
/// AND THERE IS NO LIFECYCLE EVENT TO SHORT-CIRCUIT THE OTHER CASE WITH. tao
/// emits `Resumed`/`Suspended` only from its iOS and Android backends
/// (`platform_impl/ios/view.rs:615,619`, `platform_impl/android/mod.rs:130,140`
/// in tao 0.34.8); macOS, where closing a lid is the actual gesture, raises
/// neither, and dioxus-desktop's loop has no arm for either anyway. iOS is
/// reachable through `use_wry_event_handler` — `use_fullscreen` already uses
/// that hook — but `docs/permission-durability.md` argues against acting on
/// tao's iOS lifecycle events at all, because `will_resign_active` false-fires
/// on a Control Center pull. This reorder needs none of them and helps all
/// three platforms.
pub(super) async fn reconnect_loop(ctx: &AppCtx) {
    let mut ramp = [2u64, 4, 8, 15].into_iter();
    let mut expected = *ctx.goose_attempt.peek();
    loop {
        if !*ctx.want_connected.peek() || *ctx.goose_attempt.peek() != expected {
            return;
        }
        if ctx.conn.peek().is_connected() {
            return;
        }
        expected = expected.next();
        if connect_goose(ctx).await {
            // Replay the open chat so the transcript is rebuilt.
            let (session_id, cwd) = {
                let chat = ctx.chats.chat.peek();
                (chat.session_id.clone(), chat.cwd.clone())
            };
            // Reloaded whatever screen is showing, and the guard that used to
            // be here — only when `Screen::Chat` — is gone deliberately. A
            // phone coming back is usually locked on the Chats list, and
            // `session/load` is the ONE channel through which goose could
            // ever re-raise an ask it still holds
            // (`resend_pending_tool_permissions`). Skipping it there closed
            // the only door that could ever let a parked round be recovered.
            // It buys nothing today, because today the round is already gone
            // (docs/permission-durability.md section 0), and it costs one
            // request; the day an upstream fix makes goose hold the ask, it
            // is the difference between recovering the turn and not.
            if let Some(session_id) = session_id {
                reload_chat(ctx, session_id, cwd).await;
            }
            return;
        }
        tokio::time::sleep(Duration::from_secs(ramp.next().unwrap_or(30))).await;
    }
}
