use super::*;

/// The rule that draws a time separator into the transcript. Too eager and
/// every pause for thought becomes a rule across the chat; too slow and
/// yesterday's conversation runs into today's with nothing between them.
#[test]
fn only_a_pause_of_minutes_puts_a_rule_in_the_transcript() {
    let now = now_secs();

    // The very first append has nothing to measure against.
    let (mut marks, mut last_at) = (Vec::new(), 0);
    mark_gap(0, &mut marks, &mut last_at);
    assert!(marks.is_empty(), "a first message is not a resumption");
    assert!(last_at >= now, "the append was stamped");

    // A reply moments later belongs to the same conversation.
    last_at = now - 30;
    mark_gap(1, &mut marks, &mut last_at);
    assert!(marks.is_empty(), "a 30-second pause is thinking, not a gap");

    // Under the ten-minute threshold, still nothing.
    last_at = now - 570;
    mark_gap(1, &mut marks, &mut last_at);
    assert!(marks.is_empty(), "nine and a half minutes is not a gap");

    // Over it, and the mark points at the item about to be pushed.
    last_at = now - 630;
    mark_gap(7, &mut marks, &mut last_at);
    assert_eq!(marks.len(), 1, "a ten-minute pause went unmarked");
    assert_eq!(marks[0].0, 7, "the rule sits before the resuming item");
    assert!(
        marks[0].1 >= now,
        "the rule is stamped with when things resumed, not when they stopped"
    );
}

/// The badge on a list row. Each unit is what the reader is actually
/// tracking, and an off-by-one in a threshold reads as a chat that
/// happened "60m" ago rather than "1h".
#[test]
fn a_recent_row_is_counted_in_the_unit_the_reader_thinks_in() {
    let now = now_secs();
    assert_eq!(relative_time(now - 5), "now");
    assert_eq!(relative_time(now - 30), "now");
    assert_eq!(relative_time(now - 130), "2m");
    assert_eq!(relative_time(now - 3_500), "58m");
    assert_eq!(relative_time(now - 3_700), "1h");
    assert_eq!(relative_time(now - 40_000), "11h");
    assert_eq!(relative_time(now - 90_000), "1d");
    assert_eq!(relative_time(now - 500_000), "5d");
    // A clock that has gone backwards (or a server stamp from the near
    // future) must still produce a badge rather than a negative one.
    assert_eq!(relative_time(now + 3_600), "now");
}

/// Past a week the badge becomes a date, and the civil-date arithmetic
/// behind it is written out by hand here rather than pulled from a crate.
/// A month index off by one puts every row in the wrong month.
#[test]
fn an_old_row_is_dated_rather_than_counted() {
    let on = |ts: &str| relative_time(rfc3339_to_epoch(ts).expect("a valid RFC3339 stamp"));
    assert_eq!(on("2021-01-01T00:00:00Z"), "Jan 1");
    assert_eq!(on("2020-02-29T12:00:00Z"), "Feb 29", "a leap day");
    assert_eq!(on("2020-03-01T12:00:00Z"), "Mar 1", "the day after one");
    assert_eq!(on("2021-03-01T12:00:00Z"), "Mar 1", "and a non-leap year");
    assert_eq!(on("2019-07-04T23:59:59Z"), "Jul 4");
    assert_eq!(on("2018-12-31T00:00:00Z"), "Dec 31");
    assert_eq!(on("1999-11-15T06:30:00Z"), "Nov 15", "before the epoch era");
    assert_eq!(on("1968-05-20T00:00:00Z"), "May 20", "before the epoch");
}

/// The `OpenCode` API reports timestamps as floats. The truncating cast is
/// what lets one badge function serve both backends; if it rounded the
/// wrong way the two tabs would disagree about the same instant.
#[test]
fn a_fractional_timestamp_reads_the_same_as_a_whole_one() {
    let epoch = rfc3339_to_epoch("2019-07-04T23:59:59Z").unwrap();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a 2019 epoch second is far inside f64's exact-integer range"
    )]
    let as_float = epoch as f64;
    assert_eq!(relative_time_secs(as_float + 0.75), "Jul 4");
    assert_eq!(relative_time_secs(as_float), relative_time(epoch));
}

/// A timestamp with a negative year. Nothing sends one, but a four-digit
/// slice with a minus in it parses as one, and both halves of this file's
/// date arithmetic have a branch that only a negative era reaches —
/// Hinnant's `days_from_civil` and, in `relative_time`, its inverse. They
/// are copied whole for exactly that reason, and a badge is what has to
/// come out either way.
#[test]
fn a_timestamp_from_before_the_year_zero_still_produces_a_badge() {
    let epoch = rfc3339_to_epoch("-100-05-20T00:00:00Z")
        .expect("four characters, a minus among them, still parse as a year");
    assert!(epoch < 0, "the fixture is not before the epoch at all");
    assert_eq!(
        relative_time(epoch),
        "May 20",
        "the two halves of the date arithmetic disagree on the far side of \
         the era split"
    );
}

/// And the shapes that are not timestamps at all. Every list row's badge
/// goes through this, so a `None` that turned into a `0` would date the row
/// to January 1970 instead of saying nothing.
#[test]
fn a_string_that_is_not_a_timestamp_is_not_a_date() {
    assert_eq!(rfc3339_to_epoch(""), None);
    assert_eq!(rfc3339_to_epoch("nonsense"), None);
    assert_eq!(rfc3339_to_epoch("2026-08"), None, "a date with no day");
    assert_eq!(rfc3339_to_epoch("2026-XX-29T00:00:00Z"), None);
    // The time is the optional half: goose's schedule rows carry bare
    // dates, and midnight is the honest reading of one.
    assert_eq!(
        rfc3339_to_epoch("2026-08-29"),
        rfc3339_to_epoch("2026-08-29T00:00:00Z"),
        "a bare date stopped being a date"
    );
}
