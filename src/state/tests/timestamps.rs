use super::*;

#[test]
fn only_a_pause_of_minutes_puts_a_rule_in_the_transcript() {
    let now = now_secs();

    let (mut marks, mut last_at) = (Vec::new(), 0);
    mark_gap(0, &mut marks, &mut last_at);
    assert!(marks.is_empty(), "a first message is not a resumption");
    assert!(last_at >= now, "the append was stamped");

    last_at = now - 30;
    mark_gap(1, &mut marks, &mut last_at);
    assert!(marks.is_empty(), "a 30-second pause is thinking, not a gap");

    last_at = now - 570;
    mark_gap(1, &mut marks, &mut last_at);
    assert!(marks.is_empty(), "nine and a half minutes is not a gap");

    last_at = now - 630;
    mark_gap(7, &mut marks, &mut last_at);
    assert_eq!(marks.len(), 1, "a ten-minute pause went unmarked");
    assert_eq!(marks[0].0, 7, "the rule sits before the resuming item");
    assert!(
        marks[0].1 >= now,
        "the rule is stamped with when things resumed, not when they stopped"
    );
}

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
    assert_eq!(relative_time(now + 3_600), "now");
}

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

#[test]
fn a_string_that_is_not_a_timestamp_is_not_a_date() {
    assert_eq!(rfc3339_to_epoch(""), None);
    assert_eq!(rfc3339_to_epoch("nonsense"), None);
    assert_eq!(rfc3339_to_epoch("2026-08"), None, "a date with no day");
    assert_eq!(rfc3339_to_epoch("2026-XX-29T00:00:00Z"), None);
    assert_eq!(
        rfc3339_to_epoch("2026-08-29"),
        rfc3339_to_epoch("2026-08-29T00:00:00Z"),
        "a bare date stopped being a date"
    );
}
