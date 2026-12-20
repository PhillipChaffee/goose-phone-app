use super::*;

/// The screen renders its three parts.
#[test]
fn the_home_screen_greets_and_offers_the_composer() {
    let html = crate::testkit::render(|| rsx! { Home { plane: Plane::Chat } });
    assert!(html.contains("home-greeting"), "no greeting");
    assert!(html.contains("home-compose"), "no composer");
    assert!(
        html.contains("Ask goose anything"),
        "the composer has no placeholder saying what it is for"
    );
    assert!(
        !html.contains("home-tiles"),
        "the chat half rendered the code half's count tiles"
    );
}

/// The code half gets the tiles and its own words.
#[test]
fn the_code_home_counts_and_says_branch() {
    let html = crate::testkit::render(|| rsx! { Home { plane: Plane::Code } });
    assert!(html.contains("home-tiles"), "the code half has no tiles");
    assert!(html.contains("working trees"));
    assert!(
        html.contains("branch"),
        "the composer does not say what it does"
    );
}

/// A CREATE THAT WAS REFUSED LEAVES THE TEXT WHERE THE READER CAN SEE IT.
///
/// This is `what_you_type_on_the_home_screen_reaches_the_new_chat`
/// re-pointed rather than a new test, and the old assertion had to go: it
/// read `ctx.chat_draft` and passed on a harness with no connection,
/// because `start()` wrote the sentence there and blanked the composer
/// whether or not a session was ever made. The name promised the
/// destination and the body checked the envelope.
///
/// The destination is asserted where a destination can be — `state`'s
/// `the_home_composers_first_message_is_sent_with_the_session`, against a
/// loopback goose, which is the only place a `session/prompt` really goes
/// out. What THIS harness has is the unhappy path, and it is the one that
/// silently destroyed what you typed: the seeded settings carry no working
/// directory, so `start_chat_and_send_prompt` refuses before a frame goes out and
/// the sentence has to come back to the field it was lifted from.
///
/// REPRODUCED: put `draft.set(String::new())` back at the end of `start()`
/// and the first assertion fails with an empty composer over a toast.
#[test]
fn a_refused_create_leaves_the_typed_text_on_the_home_screen() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(|_| {}, ChatHome);

    screen.type_into("Ask goose anything…", "rotate the tailscale cert");
    screen.settle();
    screen.press("Start a chat");
    screen.settle();

    assert!(
        screen.markup().contains("rotate the tailscale cert"),
        "the create was refused and the composer was blanked anyway, so the \
         sentence is gone with nothing to paste and no undo: {}",
        screen.markup()
    );
    assert_eq!(
        screen.with(|ctx| (ctx.chat_draft)()),
        "",
        "the sentence was parked in the chat's draft, which nothing on this \
         screen renders and the next `open_session` wipes"
    );
}

/// …AND THE CODE HALF'S ARROW CREATES THE SESSION — #281, which reverses
/// #79 and takes the intermediate screen out.
///
/// The owner: *"after you select the options and type your text and click
/// enter or the arrow, it actually starts the code session, and doesn't
/// take you to a weird intermediate screen."*
///
/// What this asserts in order is the whole of the change: a sentence
/// expands the composer, the expanded row carries the model picker with
/// the amber mark on it, the arrow refuses until that picker has an answer,
/// and the press then reaches `new_code_chat` rather than
/// `CodeScreen::New`. The last one is checked by what the create does with
/// no client — it toasts and leaves the sentence where it is — because a
/// test cannot make a working tree.
///
/// REPRODUCED: put `screen.set(CodeScreen::New)` back in the Code arm and
/// the last two assertions fail together.
#[test]
fn the_code_home_creates_the_session_instead_of_opening_a_screen() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut repos = ctx.code_repos;
            repos.set(vec![allowed("acme/infra")]);
            let mut models = ctx.code_models;
            models.set(vec![model_info("opencode", "claude-sonnet-4-5")]);
        },
        CodeHome,
    );
    screen.settle();
    assert!(
        screen.markup().contains(r#"data-open="false""#)
            && !screen.markup().contains(r#"aria-label="Mode""#),
        "the resting composer is already carrying the controls it is \
         supposed to expand into: {}",
        screen.markup()
    );

    screen.type_into(
        "Describe a change — it runs on its own branch…",
        "add a retry to the poll",
    );
    screen.settle();
    let open = screen.markup();
    assert!(
        open.contains(r#"data-open="true""#),
        "a sentence in the field did not hold the composer open, so the \
         pickers the arrow is waiting on are off screen: {open}"
    );
    assert!(
        open.contains(r#"aria-label="Model" data-needed="true""#),
        "no amber mark on the one control `can_start` refuses without, so \
         a disabled arrow says nothing about which chip is why: {open}"
    );
    assert!(
        open.contains(r#"aria-label="Mode""#)
            && open.contains(r#"class="home-chip picker attach""#),
        "the mode picker and the attach button did not move onto the \
         composer, so this shell lost both when it stopped routing to \
         `CodeNewView`: {open}"
    );
    assert!(
        open.contains(r#"aria-label="Start a session" disabled=true"#),
        "the arrow offered to start a session with no model chosen: {open}"
    );

    screen.press("Model");
    screen.settle();
    screen.press(r#"class="choice""#);
    screen.settle();
    let picked = screen.markup();
    assert!(
        !picked.contains("data-needed"),
        "the model was chosen and the chip is still asking for it: {picked}"
    );
    assert!(
        !picked.contains(r#"aria-label="Start a session" disabled=true"#),
        "the arrow is still refusing with every parameter answered: {picked}"
    );

    screen.press("Start a session");
    screen.settle();
    assert!(
        screen.with(|ctx| (ctx.code_screen)() == crate::code::CodeScreen::List),
        "the press pushed the screen this issue exists to remove"
    );
    assert!(
        screen.markup().contains("add a retry to the poll"),
        "the create was refused — there is no client in a test — and the \
         composer was blanked anyway, so the sentence is gone with nothing \
         to paste and no undo: {}",
        screen.markup()
    );
    assert!(
        screen.with(|ctx| (ctx.toast)()).is_some(),
        "the create went nowhere and said nothing"
    );
}

/// THE `+` ON THIS ROW IS THE ONE THE PICKER'S JAVASCRIPT LOOKS FOR.
///
/// `home.rs` writes its own attach button rather than mounting
/// `views::attach::AttachButton`, because that component wears the phone's
/// 36px filled pill and this row is 32px outlines — the argument is at the
/// markup. What it may not do is drift from the CONTRACT: `PICK_FILES`
/// installs one capture-phase listener on the document and finds the
/// button with `closest('.attach')`, then reads `data-attach` and
/// `data-conversation` off it. Nothing in Rust connects the two, and a
/// rename on either side would leave a `+` that opens nothing at all —
/// silently, because the button carries no `onclick` to fail.
///
/// So the component is rendered here and its own attributes are the
/// needles: rename one there and this fails, rather than passing against a
/// literal copied out of it.
///
/// REPRODUCED: change either `data-` name in `views/attach.rs` and this
/// fails naming it.
#[test]
fn the_home_composers_attach_button_is_the_one_the_picker_js_looks_for() {
    let component = crate::testkit::render(|| {
        rsx! {
            crate::views::attach::AttachButton {
                target: crate::attach::AttachTarget::Code,
                conversation: crate::code::NEW_CONVERSATION.to_owned(),
            }
        }
    });
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut repos = ctx.code_repos;
            repos.set(vec![allowed("acme/infra")]);
        },
        CodeHome,
    );
    screen.type_into(
        "Describe a change — it runs on its own branch…",
        "add a retry to the poll",
    );
    screen.settle();
    let home = screen.markup();

    // Every `data-` attribute the component carries, as `name="value"`,
    // taken from its markup rather than written down again here.
    let wanted: Vec<String> = component
        .split(' ')
        .filter(|part| part.starts_with("data-"))
        .map(|part| part.trim_end_matches('>').to_owned())
        .collect();
    assert_eq!(
        wanted.len(),
        2,
        "`AttachButton` no longer carries exactly the two data attributes \
         `PICK_FILES` reads, so this test has stopped checking what it \
         says it checks: {component}"
    );
    for want in &wanted {
        assert!(
            home.contains(want.as_str()),
            "the home composer's attach button is missing {want}, which \
             `attach::PICK_FILES` reads off whatever it finds with \
             `closest('.attach')`: {home}"
        );
    }
    assert!(
        component.contains("attach") && home.contains("home-chip picker attach"),
        "the class the picker's `closest('.attach')` selects on is not on \
         both buttons: {home}"
    );
}

/// THE RULE FOR WHEN IT IS EXPANDED, in all six states it has.
///
/// Escape clears the focus half and cannot clear the other, which is the
/// decision worth checking rather than describing: a sentence sitting in
/// the field keeps its pickers, because the arrow refuses without them and
/// the reader would have nothing on screen saying so. Emptying the field
/// after Escape is what collapses it.
#[test]
fn a_sentence_holds_the_code_composer_open_and_escape_alone_does_not() {
    assert!(!composer_open(Plane::Code, false, ""));
    assert!(!composer_open(Plane::Code, false, "   \n "));
    assert!(composer_open(Plane::Code, true, ""));
    assert!(
        composer_open(Plane::Code, false, "add a retry"),
        "Escape collapsed a composer holding an unsent sentence, taking \
         the model picker away from an arrow that refuses without it"
    );
    assert!(
        !composer_open(Plane::Chat, true, "rotate the cert"),
        "the chat composer expanded, and it has nothing to expand into — \
         one parameter, and its chip is on the row unconditionally"
    );
}

/// An empty composer starts nothing, and says so before it is pressed.
///
/// Without the guard a stray press makes a session on the server — a real
/// object, with a real id, that nobody asked for and someone now has to
/// delete. Asserted as `disabled` in the markup rather than by pressing:
/// a disabled button is the state a reader can SEE, and a test that
/// pressed it would be asserting the browser honours `disabled` rather
/// than that this screen sets it.
#[test]
fn an_empty_composer_offers_nothing_to_press() {
    let empty = crate::testkit::render(|| rsx! { Home { plane: Plane::Chat } });
    assert!(
        empty.contains("disabled=true"),
        "the start button is live over an empty composer, so a stray press \
         makes a session nobody asked for: {}",
        &empty[..empty.len().min(600)]
    );

    let typed = crate::testkit::render_seeded(
        |ctx| {
            let mut draft = ctx.chat_draft;
            draft.set("something".to_owned());
        },
        || rsx! { Home { plane: Plane::Chat } },
    );
    // The home composer holds its own draft, so seeding `chat_draft` must
    // NOT enable it — that signal belongs to the conversation, and a home
    // screen lit up by whatever was last typed in a chat would be lying
    // about what it is about to send.
    assert!(
        typed.contains("disabled=true"),
        "the home composer is driven by the chat's draft rather than its \
         own, so it lights up over text the reader cannot see"
    );
}

/// THE RESTING COMPOSER IS TWO LINES TALL, and it is pinned because
/// nothing else in the repo can see it.
///
/// `rows` is the only thing that sets a textarea's height here — there is
/// no auto-grow in this app — so this one attribute is 22px of the column,
/// and `docs/audit.js` cannot notice it changing: the audit measures the
/// markup in `docs/gallery-states.json`, which still holds the `rows="3"`
/// this screen shipped with, and reports Clean either way.
///
/// Measured against the captured `desktop-chats` at 1440x860 with the
/// attribute patched to 2: `.home-compose` 712x148 -> 712x126, and
/// `.home-inner` 815px -> 792px inside an 808px pane — which is the
/// difference between the footnote being on the screen and being 19px
/// below it.
#[test]
fn the_home_composer_rests_at_two_lines() {
    let html = crate::testkit::render(|| rsx! { Home { plane: Plane::Chat } });
    assert!(
        html.contains("rows=2"),
        "the home composer is not two rows tall. Three is 148px at rest \
         against the mockups' 100, and one cannot ship: nothing in this \
         app grows a textarea, so a second line would scroll inside a \
         box one line high. Markup: {}",
        &html[..html.len().min(600)]
    );
}

/// THE TWO HOME SCREENS TAKE TWO DIFFERENT MEASURES, and they may not be
/// told apart by which file sorts first.
///
/// `--measure` is declared on `.pane-main` (`80-measure.css`) and
/// `--gutter` substitutes there, so both overrides have to be written on
/// that element — which means both match the SAME `.pane-main` whenever a
/// home screen is up. Written the obvious way they would be two rules at
/// equal specificity resolved by `40-` sorting before `97-`: a cascade
/// decided by a filename, which no gate in this repo measures and which
/// #76 is about to make worse by putting a second class on the element
/// `:has(.home)` already matches.
///
/// So they are made mutually exclusive instead, and this is the assertion
/// that keeps them that way. It is not a style check — delete the `:not()`
/// and the code home silently takes the chat home's 712px column, 64px
/// narrower than the board was derived for, with nothing failing and the
/// audit still Clean.
#[test]
fn the_two_home_screens_cannot_take_each_others_measure() {
    let chat = sheet("40-home-chat.css");
    let code = sheet("97-home-code.css");

    assert!(
        chat.contains(".pane-main:has(.home):not(:has(.home-tiles)) {\n  --measure: 44.5rem;"),
        "the chat home's measure is not 44.5rem on `.pane-main`, excluding \
         the code half. 44.5rem is 712px at this shell's 16px root, which \
         is the mockups' own column, and it must be set on `.pane-main` \
         because that is where `--gutter` substitutes it"
    );
    assert!(
        code.contains(".pane-main:has(.home-tiles) {\n  --measure: 48.5rem;"),
        "the code home's measure is not 48.5rem on `.pane-main`. 48.5rem \
         is 776px, the mockups' board inside a 26px gutter"
    );
    // The needle carries the newline and the two-space indent a DECLARATION
    // has, so the write-up of this trap in the same file — which quotes the
    // dead value inside backticks — cannot satisfy the check that the value
    // is gone.
    assert!(
        !code.contains("\n  --measure: 64rem;"),
        "`.home.home-code` has its `--measure: 64rem` back. That rule is a \
         no-op wherever it is emitted: a custom property in another \
         property's value substitutes at the element that DECLARES it, and \
         `--gutter` is declared on `.pane-main`"
    );
}

/// …AND THE EFFECT ACTUALLY FIRES on a connected chat home.
///
/// The source check above says the fetches are written down; this says the
/// closure they are written in runs. Nothing observable comes back —
/// `refresh` peeks `ctx.client`, which is `None` without a loopback goose —
/// so what is asserted is the guard: the screen branches on the same
/// `connected` the effect does, so a rendering that differs between the two
/// fixtures is that boolean being read. `render_settled` rather than
/// `render`, because an effect has not run when the first pass ends.
///
/// RE-POINTED FOR #200, and it is the load-bearing half of that change.
/// The needle was `html.contains("home-lede")` and the lede is gone, so the
/// assertion would have passed over an effect that never ran — the only
/// guard on four fetches, and the fix for #91.
///
/// BOTH FIXTURES ARE RENDERED, which the old test did not do and which is
/// what keeps the new needle from being vacuous. `.home-standing` is absent
/// on a screen that rendered nothing at all, so its absence proves nothing
/// on its own; the disconnected render is the control that says this
/// component emits it whenever the flag is false, and the greeting is what
/// says a chat home was drawn at all.
#[test]
fn a_connected_chat_home_runs_its_mount_fetch() {
    let connected = crate::testkit::render_settled(
        |ctx| {
            let mut conn = ctx.conn;
            conn.set(crate::state::ConnState::Connected {
                agent: "goose".to_owned(),
            });
        },
        || rsx! { Home { plane: Plane::Chat } },
    );
    let offline = crate::testkit::render_settled(|_| {}, || rsx! { Home { plane: Plane::Chat } });

    assert!(
        offline.contains("home-standing"),
        "the disconnected home does not say why it is empty, so the \
         assertion below has no control and proves nothing: {}",
        &offline[..offline.len().min(400)]
    );
    assert!(
        connected.contains("home-greeting"),
        "the connected home rendered nothing at all, so the absence below \
         is vacuous: {}",
        &connected[..connected.len().min(400)]
    );
    assert!(
        !connected.contains("home-standing"),
        "the connected home is still showing the disconnected sentence, so \
         the effect's own guard was false and nothing in it ran: {}",
        &connected[..connected.len().min(400)]
    );
}

/// AND THE CHAT HOME WEARS NONE OF IT.
///
/// The two screens share a shape and not an order — the chat column is one
/// scroller with the composer third, and the code half is a board over a
/// dock. A `home-board` on the chat half would put `overflow-y: auto` round
/// a greeting.
#[test]
fn chat_home_renders_composer_without_code_layout_classes() {
    let html = crate::testkit::render(|| rsx! { Home { plane: Plane::Chat } });
    for class in ["home-code", "home-board", "home-dock"] {
        assert!(
            !html.contains(class),
            "the chat home rendered the code half's `{class}`, so it takes \
             that half's geometry: {html}"
        );
    }
    assert!(
        html.contains("home-compose"),
        "no composer on the chat home"
    );
}
