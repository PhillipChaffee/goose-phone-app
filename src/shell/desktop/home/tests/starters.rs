use super::*;

/// A description is one LINE, because a card has room for one.
///
/// Recipe descriptions are free text and some run to a paragraph. Clamping
/// a paragraph mid-sentence reads as a bug; its first line reads as a
/// summary, which is what the author put there.
#[test]
fn a_starters_description_is_its_first_line() {
    assert_eq!(
        super::one_line("  Summarises overnight runs.\n\nThen files them.  "),
        Some("Summarises overnight runs.".to_owned())
    );
    assert_eq!(super::one_line("   \n  "), None);
    assert_eq!(super::one_line(""), None);
}

/// The starters are named from the server's lists, capped, and recipes
/// come first.
///
/// A recipe is a thing to RUN and a skill is a thing the agent knows, so
/// a recipe is the closer answer to "what could I do now". The cap is
/// because this is a shortcut and the Library holds the full lists — a
/// home screen that grew with the server is one that stops being scannable
/// on the machine that has most to offer.
#[test]
fn the_starters_are_the_servers_own_and_recipes_lead() {
    let starters = crate::testkit::with_ctx(
        |ctx| {
            let mut recipes = ctx.recipes.list;
            recipes.write().items = (0..3).map(|i| recipe(&format!("Recipe {i}"))).collect();
            let mut skills = ctx.skills.list;
            skills.write().items = (0..3).map(|i| skill(&format!("Skill {i}"))).collect();
        },
        super::starters_for,
    );
    assert_eq!(starters.len(), 4, "the cap is not being applied");
    assert_eq!(starters[0].kind, "recipe");
    assert_eq!(starters[3].kind, "skill", "skills should follow recipes");
    assert!(starters.iter().all(|s| !s.name.trim().is_empty()));
}

/// A nameless entry is dropped rather than rendered as a blank card.
#[test]
fn an_unnamed_starter_is_not_offered() {
    let starters = crate::testkit::with_ctx(
        |ctx| {
            let mut recipes = ctx.recipes.list;
            recipes.write().items = vec![recipe("   ")];
        },
        super::starters_for,
    );
    assert!(
        starters.is_empty(),
        "a recipe with no title was offered as a blank card"
    );
}

/// With nothing on the server the section does not appear at all.
///
/// A heading over an empty grid is the app promising something it does not
/// have — the rule `shell::render_group` and `sidebar`'s bands both state.
#[test]
fn no_starters_means_no_section() {
    let html = crate::testkit::render(|| rsx! { Home { plane: Plane::Chat } });
    assert!(
        !html.contains("Ways to start"),
        "an empty server still advertised ways to start"
    );
}

/// A starter of one kind, for the heading's meta.
fn starter_of(kind: &'static str) -> Starter {
    Starter {
        name: "whatever".to_owned(),
        description: None,
        kind,
        icon: "book",
        tab: crate::state::Tab::Recipes,
    }
}

/// THE HEADING NAMES WHAT IS UNDER IT, and only that.
///
/// The mockup's meta is the literal string "recipes & skills", and pasting
/// it would be wrong on a real server: `starters_for` caps at four with
/// recipes first, so nine recipes and three skills draw four recipe cards
/// under a heading naming a kind that is not on the screen.
#[test]
fn the_ways_to_start_heading_says_which_kinds_are_in_it() {
    assert_eq!(
        starter_kinds(&[starter_of("recipe"), starter_of("skill")]),
        Some("recipes & skills")
    );
    assert_eq!(
        starter_kinds(&[starter_of("recipe")]),
        Some("recipes"),
        "a grid of recipes is headed as though it held skills too"
    );
    assert_eq!(
        starter_kinds(&[starter_of("skill")]),
        Some("skills"),
        "a grid of skills is headed as though it held recipes too"
    );
    assert_eq!(
        starter_kinds(&[]),
        None,
        "an empty grid still writes a meta, which in a `space-between` row \
         is a flex item — a heading holding itself over to the left with a \
         value that is not there"
    );
}

/// THE HEADING RENDERS ITS META, which is the half a unit test cannot see.
///
/// `starter_kinds` being right is not the same as the `h2` carrying it:
/// this section shipped for months with `h2 { "Ways to start" }` and no
/// child at all, beside a "Pick up where you left off" that had one.
#[test]
fn the_ways_to_start_heading_carries_its_meta_into_the_markup() {
    let html = crate::testkit::render_seeded(
        |ctx| {
            let mut list = ctx.recipes.list;
            list.write().items = vec![recipe("Morning brief")];
        },
        || rsx! { Home { plane: Plane::Chat } },
    );
    assert!(
        html.contains("Ways to start"),
        "the starter section did not render at all, so what follows proves \
         nothing: {}",
        &html[..html.len().min(400)]
    );
    assert!(
        html.contains(r#"<span class="home-section-meta">recipes</span>"#),
        "the \"Ways to start\" heading has no meta, so the two section \
         headings on this screen are asymmetric — one carries a value and \
         one carries nothing: {html}"
    );
}
