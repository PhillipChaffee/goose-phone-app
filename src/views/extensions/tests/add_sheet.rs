use super::*;

#[test]
fn the_catalogue_names_every_service_with_the_tier_it_costs() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut sheet = ctx.extensions.sheet;
        sheet.set(Sheet::Picking);
    }
    let html = render_seeded(seed, list_view);
    for name in ["Todoist", "Mail (IMAP)", "Calendar (CalDAV)"] {
        assert!(
            html.contains(name),
            "{name} is missing from the catalogue sheet, so it cannot be \
             added from the phone at all: {}",
            head(&html)
        );
    }
    assert!(
        html.matches("privacy tier").count() == crate::extensions::CATALOG.len(),
        "a catalogue entry is on screen without the tier it costs, which \
         is the fact that makes it a decision: {}",
        head(&html)
    );
    assert!(
        html.contains("A service that needs an OAuth consent screen cannot be"),
        "the catalogue is silent about why it is so short, so its absences \
         read as an oversight: {}",
        head(&html)
    );
}

#[test]
fn a_picked_service_asks_for_its_credentials_and_shows_what_it_will_permit() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut sheet = ctx.extensions.sheet;
        sheet.set(Sheet::Picked(2));
    }
    let html = render_seeded(seed, list_view);
    for key in ["CALDAV_BASE_URL", "CALDAV_USERNAME", "CALDAV_PASSWORD"] {
        assert!(
            html.contains(&format!("<label class=\"field-label\">{key}</label>")),
            "{key} has no field, so the extension would be added without \
             the credential it needs: {}",
            head(&html)
        );
    }
    assert_eq!(
        html.matches("type=\"password\"").count(),
        3,
        "a credential field is not a password field — a secret is on screen \
         in the clear: {}",
        head(&html)
    );
    assert_eq!(
        html.matches("autocomplete=\"off\"").count(),
        3,
        "a credential field is offering the keyboard's autofill, which is \
         how the wrong service's token gets stored: {}",
        head(&html)
    );
    assert!(
        html.contains("<p class=\"modal-tool\">list-calendars, list-events, list-todos</p>"),
        "the sheet does not say which tools connecting will permit: {}",
        head(&html)
    );
    assert!(
        html.contains("Read-only: lists calendars, events and todos."),
        "the scope sentence that justifies the allowlist is missing: {}",
        head(&html)
    );
    assert!(
        html.contains("It is never sent back to this phone and never saved here"),
        "the one-way promise about the credential is not made where the \
         credential is typed: {}",
        head(&html)
    );
}

#[test]
fn a_sheet_remounted_on_a_picked_service_still_has_its_fields() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut sheet = ctx.extensions.sheet;
        sheet.set(Sheet::Picked(0));
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("<h2>Todoist</h2>"),
        "a sheet mounted straight onto a picked service rendered empty — \
         the form panicked during render and Dioxus swallowed it: {}",
        head(&html)
    );
    assert!(
        html.contains("<label class=\"field-label\">TODOIST_API_KEY</label>"),
        "the remounted form has no credential field: {}",
        head(&html)
    );
    assert!(
        html.contains("<p class=\"hint\">Fill in every field to continue.</p>"),
        "the remounted form counts its zero drafts as filled in, so Connect \
         is live and would store an empty secret: {}",
        head(&html)
    );
    assert!(
        html.contains("class=\"btn primary grow\" disabled=true"),
        "Connect is pressable with nothing typed, which stores an empty \
         secret and fails later with an error about the wrong thing: {}",
        head(&html)
    );
}

#[test]
fn adding_extension_shows_connecting_and_disables_connect() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut sheet = ctx.extensions.sheet;
        sheet.set(Sheet::Picked(0));
        let mut busy = ctx.extensions.busy;
        busy.set(true);
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("Connecting…"),
        "an add in flight leaves the button reading Connect, so it looks \
         like the tap was missed: {}",
        head(&html)
    );
    assert!(
        html.contains("class=\"btn primary grow\" disabled=true"),
        "Connect is still pressable while an add is running: {}",
        head(&html)
    );
    assert!(
        !html.contains("Fill in every field to continue."),
        "the sheet is nagging about empty fields while it is busy using \
         them: {}",
        head(&html)
    );
}

#[test]
fn the_sheets_own_failure_is_shown_inside_the_sheet() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut sheet = ctx.extensions.sheet;
        sheet.set(Sheet::Picked(0));
        let mut setup = crate::extensions::Setup::new(0);
        setup.error = "Could not store TODOIST_API_KEY: timed out".to_owned();
        ctx.extensions.setup.clone().set(Some(setup));
    }
    let html = render_seeded(seed, list_view);
    let sheet_start = html
        .find("class=\"modal sheet\"")
        .expect("the sheet is not on screen at all");
    assert!(
        html[sheet_start..].contains("Could not store TODOIST_API_KEY: timed out"),
        "the failure is outside the sheet, behind the backdrop that covers \
         the list: {}",
        head(&html[sheet_start..])
    );
}

#[test]
fn a_catalogue_index_that_no_longer_exists_renders_no_form() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut sheet = ctx.extensions.sheet;
        sheet.set(Sheet::Picked(99));
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("class=\"modal sheet\""),
        "the sheet vanished entirely rather than rendering empty, which is \
         what a panic swallowed during render looks like: {}",
        head(&html)
    );
    assert!(
        !html.contains("field-label"),
        "a credential field rendered for a catalogue entry that does not \
         exist: {}",
        head(&html)
    );
}

#[test]
fn a_closed_sheet_puts_no_backdrop_over_the_list() {
    fn seed(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
    }
    let html = render_seeded(seed, list_view);
    assert!(
        !html.contains("modal-backdrop"),
        "the sheet's backdrop is over the list while the sheet is closed, \
         so nothing on the list can be tapped: {}",
        head(&html)
    );
}
