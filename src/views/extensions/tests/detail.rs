use super::*;

// -----------------------------------------------------------------------
// The detail.

/// The list is refreshed under this screen, so an extension removed on the
/// server disappears while its detail is up. Saying so beats a blank page,
/// and the bar still needs a word in it.
#[test]
fn removed_extension_shows_generic_detail_title_and_configuration_notice() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut showing = ctx.extensions.open;
        showing.set(Some("mail-imap".to_owned()));
    }
    let html = render_seeded(seed, detail_view);
    assert!(
        html.contains("This extension is no longer configured."),
        "an extension removed on the server leaves a blank detail page: {}",
        head(&html)
    );
    assert!(
        html.contains("<h1 class=\"title ellipsis\">Extension</h1>"),
        "the bar over a vanished extension has no title at all: {}",
        head(&html)
    );
}

/// The detail's whole job: what it is, what it runs, what it may call. The
/// command line is server text and takes the mono treatment, and the
/// credential is named and never valued.
#[test]
fn a_local_extension_shows_the_command_line_it_runs_on_the_server() {
    fn seed(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
        let mut showing = ctx.extensions.open;
        showing.set(Some("mail-imap".to_owned()));
    }
    let html = render_seeded(seed, detail_view);
    assert!(
        html.contains(
            "<span class=\"setting-value ext-mono\">uvx mcp-email-server@1.4.2 stdio</span>"
        ),
        "the command goose runs is missing, incomplete or not in the mono \
         face the one read-character-by-character value needs: {}",
        head(&html)
    );
    assert!(
        html.contains("<span class=\"setting-name\">Timeout</span>")
            && html.contains("<span class=\"setting-value\">300s</span>"),
        "the start timeout is not shown, so a slow first launch looks like \
         a hang with no budget attached to it: {}",
        head(&html)
    );
    assert!(
        html.contains("Reads MCP_EMAIL_SERVER_PASSWORD from the server&#39;s keyring."),
        "the credential this extension needs is not named: {}",
        head(&html)
    );
    assert!(
        html.contains("<p class=\"modal-tool\">list_mailboxes, get_emails_content</p>"),
        "the allowlist is not spelled out in full on the one screen that \
         has room for it: {}",
        head(&html)
    );
    assert!(
        html.contains("<span class=\"subtitle ellipsis\">mail-imap</span>"),
        "the config name is missing from the bar, so there is nothing on \
         screen to grep the server's config.yaml for: {}",
        head(&html)
    );
}

/// A command with no arguments is the command, with no trailing space and
/// no empty join artefact.
#[test]
fn a_command_with_no_arguments_is_shown_alone() {
    fn seed(ctx: &AppCtx) {
        show(
            ctx,
            vec![entry(stdio("bare", "goosed", &[], &[], &["ping"]))],
        );
        let mut showing = ctx.extensions.open;
        showing.set(Some("bare".to_owned()));
    }
    let html = render_seeded(seed, detail_view);
    assert!(
        html.contains("<span class=\"setting-value ext-mono\">goosed</span>"),
        "a command with no arguments picked up a stray separator: {}",
        head(&html)
    );
    assert!(
        html.contains("This extension needs no credential."),
        "an extension that reads no secret says nothing about credentials, \
         leaving an empty card: {}",
        head(&html)
    );
}

/// A remote extension has a URL and no command. Showing the wrong one — or
/// both — would describe a process that does not exist.
#[test]
fn a_remote_extension_shows_its_url_instead_of_a_command() {
    fn seed(ctx: &AppCtx) {
        show(
            ctx,
            vec![entry(remote(
                "todoist",
                "https://ai.todoist.net/mcp",
                &["find-tasks"],
            ))],
        );
        let mut showing = ctx.extensions.open;
        showing.set(Some("todoist".to_owned()));
    }
    let html = render_seeded(seed, detail_view);
    assert!(
        html.contains("<span class=\"setting-name\">URL</span>")
            && html.contains(
                "<span class=\"setting-value ext-mono\">https://ai.todoist.net/mcp</span>"
            ),
        "the address goose dials is not on the screen that exists to say \
         what an extension is: {}",
        head(&html)
    );
    assert!(
        !html.contains("<span class=\"setting-name\">Command</span>"),
        "a remote extension is being described as a local command line"
    );
    assert!(
        html.contains("<span class=\"setting-value\">Remote</span>"),
        "an http extension is not described as remote: {}",
        head(&html)
    );
}

/// A builtin runs inside goose: no command, no URL, and nothing to read
/// from the keyring. It also carries goose's own display name, which is the
/// one that belongs on screen.
#[test]
fn a_builtin_has_no_transport_facts_of_its_own() {
    fn seed(ctx: &AppCtx) {
        show(
            ctx,
            vec![entry(builtin("developer", Some("Developer"), None))],
        );
        let mut showing = ctx.extensions.open;
        showing.set(Some("developer".to_owned()));
    }
    let html = render_seeded(seed, detail_view);
    assert!(
        !html.contains("<span class=\"setting-name\">Command</span>")
            && !html.contains("<span class=\"setting-name\">URL</span>"),
        "a builtin is being shown a command line or a URL it does not \
         have: {}",
        head(&html)
    );
    assert!(
        !html.contains("<span class=\"setting-name\">Timeout</span>"),
        "a builtin with no configured timeout is showing one anyway: {}",
        head(&html)
    );
    assert!(
        html.contains("<h1 class=\"title ellipsis\">Developer</h1>"),
        "goose's own display name lost to the config key: {}",
        head(&html)
    );
    assert!(
        html.contains("<span class=\"subtitle ellipsis\">developer</span>"),
        "goose's display name replaced the config key instead of sitting \
         above it, so there is nothing on screen to grep config.yaml for: {}",
        head(&html)
    );
    assert!(
        html.contains("This extension needs no credential."),
        "a builtin claims to read a secret from the keyring: {}",
        head(&html)
    );
}

/// The detail is the last place to notice an extension that can call
/// everything, and it is the place with room to say what that means.
#[test]
fn a_detail_with_no_allowlist_says_every_tool_is_callable() {
    fn seed(ctx: &AppCtx) {
        let mut row = entry(stdio("wide-open", "uvx", &[], &[], &[]));
        row.enabled = false;
        show(ctx, vec![row]);
        let mut showing = ctx.extensions.open;
        showing.set(Some("wide-open".to_owned()));
    }
    let html = render_seeded(seed, detail_view);
    assert!(
        html.contains("<p class=\"error-box\">All of them."),
        "an extension with no tool allowlist is described in the same calm \
         face as a restricted one: {}",
        head(&html)
    );
    assert!(
        html.contains("every tool its MCP server publishes is callable."),
        "the consequence of an empty allowlist is not spelled out: {}",
        head(&html)
    );
    assert!(
        html.contains("<span class=\"setting-value\">Off</span>")
            && html.contains("Configured, but not started for new chats."),
        "a switched-off extension is described as one new chats will use: {}",
        head(&html)
    );
}

/// `crumb` is read by two things that are never on screen together — this
/// pane's own header and, on the desktop, the window's bar — so an
/// extension cannot be called one thing in the pane and another in the
/// chrome. The `None` arm is reachable: the list refreshes under the open
/// detail.
#[test]
fn the_name_the_window_bar_reads_is_the_name_the_pane_reads() {
    fn probe() -> Element {
        let ctx = crate::state::use_app_ctx();
        let crumb = crumb(&ctx);
        let subtitle = crumb.subtitle.unwrap_or_default();
        rsx! { p { "[{crumb.title}][{subtitle}]" } }
    }
    fn open_mail(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
        let mut showing = ctx.extensions.open;
        showing.set(Some("mail-imap".to_owned()));
    }
    // A config name that already reads as a name: there is nothing for a
    // subtitle to add, so there must not be one.
    fn open_self_titled(ctx: &AppCtx) {
        show(
            ctx,
            vec![entry(remote(
                "Todoist",
                "https://ai.todoist.net/mcp",
                &["find-tasks"],
            ))],
        );
        let mut showing = ctx.extensions.open;
        showing.set(Some("Todoist".to_owned()));
    }
    assert!(
        render_seeded(open_mail, probe).contains("<p>[Mail imap][mail-imap]</p>"),
        "an mcp extension's crumb lost either its readable title or the \
         config name under it"
    );
    assert!(
        render_seeded(open_self_titled, probe).contains("<p>[Todoist][]</p>"),
        "a config name that is already the title is being repeated \
         underneath itself"
    );
    assert!(
        render(probe).contains("<p>[Extension][]</p>"),
        "an extension that is gone from the list leaves the window's bar \
         with no word in it at all"
    );
}

/// A `platform` extension carries no timeout field at all, so the row must
/// be absent rather than showing a guessed number. Direct, because the
/// difference between `None` and `Some(0)` is invisible in markup.
#[test]
fn only_the_variants_that_carry_a_timeout_report_one() {
    assert_eq!(timeout_of(&mail()), Some(300));
    assert_eq!(timeout_of(&builtin("developer", None, Some(60))), Some(60));
    assert_eq!(timeout_of(&builtin("developer", None, None)), None);
    assert_eq!(
        timeout_of(&GooseExtension::Platform {
            name: "router".to_owned(),
            description: None,
            display_name: None,
            bundled: None,
            available_tools: None,
            extra: Map::new(),
        }),
        None,
        "a platform extension has no timeout on the wire, so reporting one \
         would put a number on screen that came from nowhere"
    );
}
