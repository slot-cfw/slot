use slot_store::{format_stamp, parse_stamp};

#[test]
fn stamps_round_trip_across_leap_days() {
    for (secs, text) in [
        (0i64, "1970-01-01_00-00-00"),
        (951_782_400, "2000-02-29_00-00-00"),
        (1_709_164_800, "2024-02-29_00-00-00"),
        (1_786_286_165, "2026-08-09_14-36-05"),
    ] {
        assert_eq!(format_stamp(secs), text);
        assert_eq!(parse_stamp(text), Some(secs));
    }
}
