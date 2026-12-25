use super::*;

/// The measured regression this rule exists for: a real ACP server sent
/// "always allow" FIRST, and a rule keyed off list position painted the
/// broadest possible grant as the solid default under the reader's thumb.
/// So the treatment is decided by what the option IS, and this pins that
/// — swap the two entries below and nothing here may change.
#[test]
fn the_narrowest_allow_is_the_default_whatever_order_the_server_sent() {
    assert_eq!(
        permission_button_class(None, Some("allow_always"), "0"),
        "btn secondary",
        "a blanket grant arriving first must stay the quiet option"
    );
    assert_eq!(
        permission_button_class(None, Some("allow_once"), "1"),
        "btn primary",
        "the one-shot grant is the one your thumb should land on"
    );
    assert_eq!(
        permission_button_class(None, Some("reject_once"), "2"),
        "btn danger-outline"
    );
    assert_eq!(
        permission_button_class(None, Some("reject_always"), "3"),
        "btn danger-outline"
    );
    // `kind` when there is no name, and the raw id when there is neither
    // — a server that sends only an id still gets a treatment that
    // matches the meaning of that id.
    assert_eq!(
        permission_button_class(Some("allow_once"), None, "opt-7"),
        "btn primary"
    );
    assert_eq!(
        permission_button_class(None, None, "allow_always"),
        "btn secondary"
    );
    assert_eq!(
        permission_button_class(None, None, "cancel"),
        "btn danger-outline"
    );
    // Name wins over kind: the two disagree on a real server only when
    // the name is the more specific of the pair.
    assert_eq!(
        permission_button_class(Some("allow_always"), Some("allow_once"), "x"),
        "btn primary"
    );
    // Anything not an allow is treated as the destructive answer, which
    // is the safe direction for an option this app has never seen.
    assert_eq!(
        permission_button_class(None, Some("defer"), "x"),
        "btn danger-outline"
    );
}

/// A permission button is the one control in the app pressed under time
/// pressure, so it may never read as a wire identifier. The four goose
/// sends get real copy; anything else is at least de-underscored rather
/// than shown raw.
#[test]
fn a_permission_button_never_reads_as_a_wire_identifier() {
    assert_eq!(permission_label(Some("allow_once"), "0"), "Allow once");
    assert_eq!(permission_label(Some("allow_always"), "0"), "Always allow");
    assert_eq!(permission_label(Some("reject_once"), "0"), "Reject");
    assert_eq!(
        permission_label(Some("reject_always"), "0"),
        "Always reject"
    );
    assert_eq!(
        permission_label(Some("allow_for_repo"), "0"),
        "allow for repo"
    );
    // No name at all: the id is what there is, and it is still tidied.
    assert_eq!(permission_label(None, "reject_once"), "Reject");
    assert_eq!(permission_label(None, "grant_scope"), "grant scope");
}

/// The notice comes from the journal so it can appear even if
/// `session/load` replays an empty transcript.
#[test]
fn an_ask_lost_with_the_connection_is_narrated_in_the_chat_it_belonged_to() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                title: "Rotate the certificate".to_owned(),
                ..ChatState::default()
            });
            let mut journal = ctx.permission_journal;
            journal.set(vec![
                lost("s-1", "shell · uname -a"),
                lost("s-2", "git push"),
            ]);
        },
        chat(),
    );
    assert!(
        html.contains(
            "shell · uname -a was waiting on your answer when the \
             connection dropped."
        ),
        "the notice must identify the tool and connection interruption: {html}"
    );
    assert!(
        html.contains("Review the chat before trying again."),
        "the notice must prompt the reader to review the chat: {html}"
    );
    assert!(
        html.contains("<div class=\"error-box warn\"><div class=\"lost-ask\">")
            && html.contains(">Dismiss</button>"),
        "the narration is not a dismissable warning card: {html}"
    );
    assert!(
        !html.contains("git push"),
        "another chat's lost ask is being narrated in this one: {html}"
    );
}

/// A chat that has never been opened has no session to attribute a loss
/// to, and the journal is keyed by session. Narrating anything here would
/// mean showing one chat's loss on a blank New Chat screen.
#[test]
fn a_chat_with_no_session_narrates_nobodys_loss() {
    let html = render_seeded(
        |ctx| {
            let mut journal = ctx.permission_journal;
            journal.set(vec![lost("s-1", "shell · uname -a")]);
        },
        chat(),
    );
    assert!(
        !html.contains("shell · uname -a"),
        "a chat with no session of its own is narrating a loss from \
         another one: {html}"
    );
    assert!(
        !html.contains("lost-ask"),
        "an empty new chat is rendering a loss card: {html}"
    );
}

/// The modal renders the FRONT of the queue and nothing else. With an
/// empty queue it must put no backdrop on screen at all — a
/// `.modal-backdrop` with nothing in it is a transparent sheet over the
/// whole app that swallows every tap.
#[test]
fn an_empty_permission_queue_puts_no_backdrop_over_the_app() {
    let html = render(modal());
    assert_eq!(
        html, "",
        "the permission modal rendered chrome with no request behind it, \
         which is an invisible sheet over the entire app"
    );
}

/// What the reader has to decide on, under time pressure: which tool,
/// with what arguments, and how many more are behind it. The button
/// treatments are the other half — the narrow allow is the solid one even
/// though the server sent the blanket grant first.
#[test]
fn the_permission_modal_names_the_tool_its_input_and_the_queue_behind_it() {
    let html = render_seeded(
        |ctx| {
            let mut queue = ctx.chats.goose_pending_permissions;
            let mut first = permission_ask("s-1", Some("shell · uname -a"));
            first.tool_call.raw_input = Some(serde_json::json!({ "command": "uname -a" }));
            queue.set(vec![
                first,
                permission_ask("s-1", Some("write")),
                permission_ask("s-1", Some("read")),
            ]);
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                ..ChatState::default()
            });
        },
        modal(),
    );
    assert!(
        html.contains("<h2>Permission request</h2>")
            && html.contains("<p class=\"modal-tool\">shell · uname -a</p>"),
        "the modal does not say which tool is asking: {html}"
    );
    assert!(
        html.contains("<summary>Details</summary><pre>") && html.contains("uname -a"),
        "the arguments the reader is approving are not on screen: {html}"
    );
    assert!(
        html.contains("<button class=\"btn secondary\">Always allow</button>"),
        "the blanket grant is not the quiet option, even though the \
         server sent it first: {html}"
    );
    assert!(
        html.contains("<button class=\"btn primary\">Allow once</button>"),
        "the one-shot grant is not the solid default: {html}"
    );
    assert!(
        html.contains("<button class=\"btn danger-outline\">Reject</button>"),
        "the refusal is not styled as one: {html}"
    );
    assert!(
        html.contains("<p class=\"modal-pending\">+2 more waiting</p>"),
        "the two asks behind this one are invisible, so answering looks \
         like the end of it: {html}"
    );
    assert!(
        !html.contains("modal-session"),
        "the modal is naming the session it is already on top of: {html}"
    );
}

/// An ask can arrive for a session that is not the one on screen, and
/// answering the wrong agent's shell command is the mistake this line
/// exists to prevent. The name comes from the chats list when it is
/// there and falls back to the id when it is not — an unnamed session is
/// still better identified by its id than by nothing.
#[test]
fn an_ask_from_another_session_says_which_one() {
    let named = render_seeded(
        |ctx| {
            let mut sessions = ctx.chats.sessions;
            sessions.set(vec![SessionInfo {
                session_id: "s-2".to_owned(),
                cwd: None,
                title: Some("Nightly deploy".to_owned()),
                updated_at: None,
                meta: None,
            }]);
            let mut queue = ctx.chats.goose_pending_permissions;
            queue.set(vec![permission_ask("s-2", Some("shell · rm -rf /"))]);
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                ..ChatState::default()
            });
        },
        modal(),
    );
    assert!(
        named.contains("<p class=\"modal-session\">Session: Nightly deploy</p>"),
        "an ask from a session other than the open one does not say so, \
         so the reader approves a command they think belongs to the chat \
         in front of them: {named}"
    );

    let unnamed = render_seeded(
        |ctx| {
            let mut queue = ctx.chats.goose_pending_permissions;
            queue.set(vec![permission_ask("s-2", Some("shell · rm -rf /"))]);
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                ..ChatState::default()
            });
        },
        modal(),
    );
    assert!(
        unnamed.contains("<p class=\"modal-session\">Session: s-2</p>"),
        "a session the chats list has never seen is identified by nothing \
         at all: {unnamed}"
    );
}

/// ACP lets a tool call arrive with no title. The fallback chain is
/// goose's own tool name, then a generic sentence — because "Permission
/// request" over a blank line is a dialog asking the reader to approve
/// they-know-not-what.
#[test]
fn an_untitled_tool_call_is_still_named_in_the_modal() {
    let from_meta = render_seeded(
        |ctx| {
            let mut queue = ctx.chats.goose_pending_permissions;
            let mut request = permission_ask("s-1", None);
            request.tool_call.meta = Some(serde_json::json!({
                "goose": { "toolCall": { "toolName": "developer__shell" } }
            }));
            queue.set(vec![request]);
        },
        modal(),
    );
    assert!(
        from_meta.contains("<p class=\"modal-tool\">developer__shell</p>"),
        "a titleless call did not fall back to the tool goose named: {from_meta}"
    );

    let nameless = render_seeded(
        |ctx| {
            let mut queue = ctx.chats.goose_pending_permissions;
            queue.set(vec![permission_ask("s-1", None)]);
        },
        modal(),
    );
    assert!(
        nameless.contains("<p class=\"modal-tool\">Run a tool</p>"),
        "a call with neither title nor tool name left the modal asking \
         about a blank line: {nameless}"
    );
    assert!(
        !nameless.contains("tool-output"),
        "a call with no arguments offered an empty Details block: {nameless}"
    );
}
