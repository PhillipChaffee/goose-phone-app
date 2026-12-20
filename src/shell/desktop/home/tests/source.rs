/// THIS SCREEN ASKS FOR THE SCHEDULER, and until now it did not.
///
/// The dashed row at the foot of this column reads `ctx.scheduler.list`,
/// and the only writer of that signal was `views::scheduler`'s own mount —
/// so the block rendered nothing until the reader had been to
/// Library -> Scheduler in that process, which is the click it exists to
/// save.
///
/// ASSERTED ON THE CALL SITE, and that is a limitation stated rather than
/// hidden. The fetch itself needs a live `AcpClient`, which arrives from a
/// loopback goose in `serverkit::Harness` — and that harness mounts its own
/// probe component rather than a caller's, so there is no way in this tree
/// to mount `Home` in front of a server and count the request. What CAN be
/// checked is that the mount effect names the scheduler at all, which is
/// the thing that was missing and the thing a future edit to this list
/// would drop. `code_of` strips the comments, so the paragraph beside the
/// effect explaining this cannot satisfy it.
///
/// AND IT PINS NAMES, NOT POLICY, which is the gap #317 was about: two of
/// these four revalidate on every arrival and two are a cache, so half of
/// the one grid this screen draws could be as old as the process. The
/// half that is missing here is asserted where it now lives — a new
/// connection empties all four (`state::forget_server_lists`), so
/// `ensure_loaded` means once per connection rather than once per launch.
/// `state::tests::a_new_connection_forgets_the_last_servers_lists` and the
/// two-server test under it are that half; this one deliberately stays a
/// scan of the source, because a scan is all this file can do.
#[test]
fn the_chat_home_fetches_every_list_it_draws() {
    let code = crate::selfscan::code_of("home.rs", include_str!("../../home.rs"));
    for fetch in [
        "recipes::refresh",
        "skills::ensure_loaded",
        "scheduler::ensure_loaded",
        "extensions::refresh",
    ] {
        assert!(
            code.contains(fetch),
            "the chat home's mount effect does not call `{fetch}`, so the \
             block that reads its signal renders only for a reader who has \
             already been to the Library screen that fetches it"
        );
    }
}

/// …AND IT SUBSCRIBES TO THE CONNECTION WHICHEVER HALF IS ON SCREEN.
///
/// `use_effect` re-runs for the signals it READ. `plane` is a prop, so
/// `plane == Plane::Chat && (ctx.conn)()…` short-circuits on the code half
/// and subscribes to nothing at all — the closure can then never run again
/// for any reason, including the reader switching to Chat, because `Home`
/// is one component for both halves and a prop change is not a signal
/// change. `CodeDial` two hundred lines up carries the same lesson, and it
/// was measured there: the Code plane sat at "Not connected" with the
/// gateway answering and not one request in the server's log.
#[test]
fn the_mount_fetch_reads_the_connection_before_it_reads_the_prop() {
    let code = crate::selfscan::code_of("home.rs", include_str!("../../home.rs"));
    let effect = code
        .split("use_effect(move || {")
        .nth(1)
        .expect("the chat home still has a mount effect");
    let conn = effect
        .find("ctx.conn")
        .expect("the effect still reads conn");
    let prop = effect
        .find("plane == Plane::Chat")
        .expect("the effect is still scoped to the chat half");
    assert!(
        conn < prop,
        "the mount effect tests the `plane` prop before it reads `conn`, \
         so on the code half it short-circuits, subscribes to no signal at \
         all and can never re-run — including after the reader switches to \
         Chat"
    );
}
