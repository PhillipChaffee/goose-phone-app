use super::*;

/// The greeting covers the whole clock, and every hour gets one.
///
/// A `match` with a gap would render an empty `h1` at whatever hour it
/// missed — visible for an hour a day, and only to whoever is working
/// then. Walking all 24 is cheaper than trusting the ranges.
#[test]
fn every_hour_of_the_day_has_a_greeting() {
    for hour in 0..24 {
        assert!(
            !part_of_day(hour).is_empty(),
            "hour {hour} has no greeting, so the home screen renders a \
             blank heading for an hour a day"
        );
    }
    assert_eq!(part_of_day(0), "Good morning");
    assert_eq!(part_of_day(11), "Good morning");
    assert_eq!(part_of_day(12), "Good afternoon");
    assert_eq!(part_of_day(17), "Good afternoon");
    assert_eq!(part_of_day(18), "Good evening");
    assert_eq!(part_of_day(23), "Good evening");
}

/// DISCONNECTED IS SAID OUT LOUD, and it outranks the count.
///
/// The mockup's standing line talks about threads and streaming, which are
/// facts about a server this app may not be talking to. A count rendered
/// over a dead socket is confident wrongness — the reader has no way to
/// tell it from a live one, and it is the sentence that decides whether
/// they trust the rest of the screen.
#[test]
fn a_dead_socket_is_reported_rather_than_counted() {
    for plane in Plane::ALL {
        let line = standing(plane, false, 12);
        assert!(
            line.contains("Not connected"),
            "{plane:?} reported a count while disconnected: {line}"
        );
        assert!(
            !line.contains("12"),
            "{plane:?} printed a stale count over a dead socket: {line}"
        );
    }
}

/// One, and more than one, read as English rather than as a template.
#[test]
fn the_standing_line_counts_in_words_a_person_would_use() {
    assert!(standing(Plane::Chat, true, 1).starts_with("One conversation"));
    assert!(standing(Plane::Chat, true, 7).starts_with("7 conversations"));
    assert!(standing(Plane::Code, true, 1).starts_with("One working tree"));
    assert!(standing(Plane::Code, true, 3).starts_with("3 working trees"));
    // Zero says what to do next rather than reporting a nought.
    assert!(standing(Plane::Chat, true, 0).contains("Ask goose"));
}

/// The two halves keep their own vocabulary in the composer too.
#[test]
fn each_half_asks_for_its_own_kind_of_work() {
    assert_ne!(
        compose_placeholder(Plane::Chat),
        compose_placeholder(Plane::Code)
    );
    assert!(compose_placeholder(Plane::Code).contains("branch"));
}
