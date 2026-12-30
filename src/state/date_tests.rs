use super::rfc3339_to_epoch;

#[test]
fn schedule_offsets_are_instants() {
    assert_eq!(
        rfc3339_to_epoch("2026-10-01T02:00:00+02:00"),
        rfc3339_to_epoch("2026-10-01T00:00:00Z")
    );
    assert_eq!(rfc3339_to_epoch("2026-02-31Txx:xx:xxZ"), None);
    assert!(rfc3339_to_epoch("2024-02-29").is_some());
    assert_eq!(
        rfc3339_to_epoch("2026-10-01T00:00:00Z"),
        Some(1_790_812_800)
    );
    assert_eq!(
        rfc3339_to_epoch("2026-09-30T20:30:00-03:30"),
        Some(1_790_812_800)
    );
    assert_eq!(rfc3339_to_epoch("1970-01-01T00:29:59.125+00:30"), Some(-1));
    assert_eq!(rfc3339_to_epoch("1970-01-01t00:00:00z"), Some(0));
}

#[test]
fn schedule_dates_follow_gregorian_leap_years() {
    assert_eq!(rfc3339_to_epoch("2024-02-29"), Some(1_709_164_800));
    assert_eq!(rfc3339_to_epoch("2000-02-29"), Some(951_782_400));
    assert_eq!(rfc3339_to_epoch("1900-02-29"), None);
    assert_eq!(rfc3339_to_epoch("1900-03-01"), Some(-2_203_891_200));
    assert_eq!(rfc3339_to_epoch("2026-02-29"), None);
}

#[test]
fn schedule_timestamps_require_valid_fields() {
    for invalid in [
        "",
        "2026-00-01",
        "2026-13-01",
        "2026-04-00",
        "2026-04-31",
        "2026/10/01",
        "2026-10-01T",
        "2026-10-01T00:00Z",
        "2026-10-01T00:00:00",
        "2026-10-01T24:00:00Z",
        "2026-10-01T00:60:00Z",
        "2026-10-01T00:00:60Z",
        "2026-10-01T00:00:+1Z",
        "2026-10-01T00x00:00Z",
        "2026-10-01T00:00:00.Z",
        "2026-10-01T00:00:00.1xZ",
        "2026-10-01T00:00:00+24:00",
        "2026-10-01T00:00:00-00:60",
        "2026-10-01T00:00:00+0200",
        "2026-10-01T00:00:00Zextra",
    ] {
        assert_eq!(rfc3339_to_epoch(invalid), None, "{invalid:?}");
    }
}
