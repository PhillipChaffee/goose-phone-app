use super::*;

// -----------------------------------------------------------------------
// What the controls do when they are tapped.

/// The FAB is the only way into the add flow, and it clears the last
/// failure on the way in — a sticky error about the previous attempt would
/// otherwise greet the next one from the top of a fresh sheet.
#[test]
fn the_add_button_opens_the_catalogue_and_clears_the_last_failure() {
    fn screen() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            connect(&ctx);
            let mut setup = crate::extensions::Setup::new(0);
            setup.error = "Could not add Todoist: timed out".to_owned();
            ctx.extensions.setup.clone().set(Some(setup));
        });
        rsx! { super::ExtensionsView {} }
    }
    fn opened(html: &str) -> bool {
        html.contains("<h2>Add an extension</h2>")
    }
    assert_eq!(
        taps_that(screen, false, opened),
        1,
        "the Extensions screen does not have exactly one control that \
         opens the catalogue — either the add button no longer opens it, \
         or something else on the screen does too"
    );
    let after = (1..=EVERY_ELEMENT)
        .map(|target| tap(screen, target, false))
        .find(|html| opened(html))
        .expect("no tap opened the catalogue");
    assert!(
        !after.contains("Could not add Todoist"),
        "the previous attempt's failure is still on screen behind the new \
         sheet: {}",
        head(&after)
    );
}

/// Tapping a row opens that extension. The whole row is the target (design
/// rule 9), so the count is the row plus nothing else — and the detail it
/// opens must be the row that was tapped, not whichever one the signal
/// happened to hold.
#[test]
fn tapping_a_row_opens_that_extension_and_not_another() {
    fn screen() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            show(
                &ctx,
                vec![
                    entry(mail()),
                    entry(remote(
                        "todoist",
                        "https://ai.todoist.net/mcp",
                        &["find-tasks"],
                    )),
                ],
            );
            let mut tab = ctx.tab;
            tab.set(Tab::Extensions);
        });
        // The list and whatever it opened, so one tap can be read end to
        // end: the row sets the signals, the pane reads them.
        rsx! {
            super::ExtensionsView {}
            if (ctx.extensions.screen)() == Screen::Detail {
                super::ExtensionDetailView {}
            }
        }
    }
    let opened: Vec<String> = (1..=EVERY_ELEMENT)
        .map(|target| tap(screen, target, false))
        .filter(|html| html.contains("Changes here apply to new chats."))
        .collect();
    assert_eq!(
        opened.len(),
        2,
        "a two-row list does not have exactly two controls that open a \
         detail — a row has stopped opening, or something that is not a \
         row opens one"
    );
    assert!(
        opened.iter().any(|html| html.contains(
            "<span class=\"setting-value ext-mono\">uvx mcp-email-server@1.4.2 stdio</span>"
        )),
        "no row opens the mail extension's own detail"
    );
    assert!(
        opened.iter().any(|html| html
            .contains("<span class=\"setting-value ext-mono\">https://ai.todoist.net/mcp</span>")),
        "both rows open the same extension, so which one you tapped makes \
         no difference to what you get"
    );
}

/// The detail's back chevron returns to the list. Without it the only way
/// off the screen is the drawer, which on the phone means the detail is a
/// dead end.
#[test]
fn the_detail_goes_back_to_the_list() {
    fn screen() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            show(&ctx, vec![entry(mail())]);
            let mut showing = ctx.extensions.open;
            showing.set(Some("mail-imap".to_owned()));
            let mut sc = ctx.extensions.screen;
            sc.set(Screen::Detail);
        });
        rsx! {
            super::ExtensionDetailView {}
            if (ctx.extensions.screen)() == Screen::List {
                p { "back at the list" }
            }
        }
    }
    assert_eq!(
        taps_that(screen, false, |html| html.contains("back at the list")),
        1,
        "the open extension has no single control that returns to the \
         list, so the back chevron is either gone or no longer the only \
         thing that goes back"
    );
}

/// Picking a service from the catalogue moves the sheet on to its
/// credential form, and the back chevron there returns to the catalogue —
/// picking the wrong service must not mean abandoning the whole add.
#[test]
fn the_catalogue_walks_forward_to_a_service_and_back_again() {
    fn catalogue() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            connect(&ctx);
            let mut sheet = ctx.extensions.sheet;
            sheet.set(Sheet::Picking);
        });
        rsx! { super::ExtensionsView {} }
    }

    // The sheet on its own, wired to the signal exactly as `ExtensionsView`
    // wires it. Not the whole screen, because the FAB is still in the tree
    // behind the backdrop and it sets `Picking` too — a count over the
    // whole screen would be counting a control no tap can reach.
    fn form() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            connect(&ctx);
            let mut sheet = ctx.extensions.sheet;
            sheet.set(Sheet::Picked(1));
        });
        rsx! { super::AddSheet { sheet: (ctx.extensions.sheet)() } }
    }

    let picked: Vec<String> = (1..=EVERY_ELEMENT)
        .map(|target| tap(catalogue, target, false))
        .filter(|html| html.contains("class=\"field-label\""))
        .collect();
    assert_eq!(
        picked.len(),
        crate::extensions::CATALOG.len(),
        "the catalogue does not have exactly one control per service that \
         reaches its credential form"
    );
    assert!(
        picked.iter().any(|html| html.contains("TODOIST_API_KEY"))
            && picked
                .iter()
                .any(|html| html.contains("MCP_EMAIL_SERVER_PASSWORD"))
            && picked.iter().any(|html| html.contains("CALDAV_PASSWORD")),
        "two catalogue rows lead to the same form, so picking a service \
         does not decide which credential you are typing"
    );

    assert_eq!(
        taps_that(form, false, |html| html
            .contains("<h2>Add an extension</h2>")),
        1,
        "the credential form has no single way back to the catalogue, so \
         picking the wrong service costs you the whole sheet"
    );
}

/// A tap outside the sheet dismisses it; a tap ON the sheet must not. The
/// backdrop covers the list, so without the modal's own
/// `stop_propagation` every tap into the credential field would close the
/// form under the keyboard.
#[test]
fn only_a_tap_outside_the_sheet_dismisses_it() {
    fn sheet() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            connect(&ctx);
            let mut sheet = ctx.extensions.sheet;
            sheet.set(Sheet::Picked(0));
        });
        rsx! { super::ExtensionsView {} }
    }
    // Bubbling, because that is the question: a tap lands on a field or a
    // label inside the sheet and walks up towards the backdrop.
    assert_eq!(
        taps_that(sheet, true, |html| !html.contains("modal-backdrop")),
        1,
        "either nothing dismisses the sheet, or a tap inside it reaches \
         the backdrop and takes the half-typed credential with it"
    );
}

/// An add in flight cannot be dismissed. The calls keep running whatever
/// the sheet does, and the one thing you would want back is the field you
/// just typed into.
#[test]
fn a_sheet_with_an_add_in_flight_cannot_be_tapped_away() {
    fn busy_sheet() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            connect(&ctx);
            let mut sheet = ctx.extensions.sheet;
            sheet.set(Sheet::Picked(0));
            let mut busy = ctx.extensions.busy;
            busy.set(true);
        });
        rsx! { super::ExtensionsView {} }
    }
    assert_eq!(
        taps_that(busy_sheet, true, |html| !html.contains("modal-backdrop")),
        0,
        "a tap dismissed the sheet while an add was in flight, so the \
         credential form is gone while the calls that need it keep running"
    );
}

/// Typing fills the draft for the field that was typed into — and only
/// that one. Three `CalDAV` fields writing to one slot is a form that looks
/// filled in and stores the same value three times.
#[test]
fn a_keystroke_reaches_the_field_it_was_typed_into() {
    fn form() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            connect(&ctx);
            let mut sheet = ctx.extensions.sheet;
            sheet.set(Sheet::Picked(2));
        });
        rsx! { super::ExtensionsView {} }
    }
    // Not a CalDAV-shaped string: the entry's own prompt already carries
    // an example URL, and a filter that matched it would count every
    // element on the screen as a field.
    const TYPED: &str = "hunter2-typed-here";
    let filled: Vec<String> = (1..=EVERY_ELEMENT)
        .map(|target| type_into(form, target, TYPED))
        .filter(|html| html.contains(&format!("value=\"{TYPED}\"")))
        .collect();
    assert_eq!(
        filled.len(),
        3,
        "CalDAV asks for three secrets and the form does not have three \
         fields that take a keystroke"
    );
    for html in &filled {
        assert_eq!(
            html.matches(&format!("value=\"{TYPED}\"")).count(),
            1,
            "one keystroke landed in more than one field, so the three \
             CalDAV secrets would be stored as copies of whichever was \
             typed last: {}",
            head(html)
        );
        assert!(
            html.contains("Fill in every field to continue."),
            "one field of three is enough to enable Connect, so the \
             extension is added with two empty secrets: {}",
            head(html)
        );
    }
    assert!(
        filled[0] != filled[1] && filled[1] != filled[2] && filled[0] != filled[2],
        "two of the three fields produced identical markup, so they are \
         writing to the same draft and the URL, the username and the \
         password are one value"
    );
}

/// Connect reaches `add_from_catalog`, and with no client behind the
/// screen that says so rather than reporting a service connected. A
/// "Todoist connected" toast over a server that was never asked is the
/// worst outcome this whole surface has: the user stops checking.
#[test]
fn connect_reports_the_missing_connection_rather_than_a_success() {
    fn form() -> Element {
        let ctx = crate::state::use_app_ctx_provider();
        use_hook(|| {
            // Connected as far as the UI knows — the badge is on — but no
            // client behind it, which is exactly the window between a URL
            // being accepted and the socket being up.
            connect(&ctx);
            let mut sheet = ctx.extensions.sheet;
            sheet.set(Sheet::Picked(0));
        });
        rsx! {
            super::ExtensionsView {}
            if let Some(toast) = (ctx.toast)() {
                p { class: "probe-toast", "{toast}" }
            }
        }
    }
    assert_eq!(
        taps_that(form, false, |html| html.contains("probe-toast")),
        1,
        "the credential form does not have exactly one control that tries \
         to connect the service"
    );
    let reported = (1..=EVERY_ELEMENT)
        .map(|target| tap(form, target, false))
        .find(|html| html.contains("probe-toast"))
        .expect("nothing on the form tried to connect");
    assert!(
        reported.contains("Not connected — reconnect in Settings"),
        "Connect reported something other than the missing connection, so \
         a service can read as added when nothing was ever stored: {}",
        head(&reported)
    );
    assert!(
        reported.contains("class=\"modal sheet\""),
        "the sheet closed on a Connect that never reached the server, so \
         the credential that was typed is gone: {}",
        head(&reported)
    );
}
