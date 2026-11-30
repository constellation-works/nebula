//! Unit tests for `render::clock`: the short UTC form of a stored stamp.

use crate::render::clock::short;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// A fixed "now": 2026-09-02 12:00 UTC.
fn now() -> OffsetDateTime {
    OffsetDateTime::parse("2026-09-02T12:00:00Z", &Rfc3339).unwrap()
}

#[test]
fn today_is_the_time_alone() {
    assert_eq!(short("2026-09-02T08:05:59Z", now()), "08:05");
}

#[test]
fn an_earlier_day_adds_the_month_and_day() {
    assert_eq!(short("2026-09-01T23:59:00Z", now()), "09-01 23:59");
    assert_eq!(short("2025-12-31T00:00:00Z", now()), "12-31 00:00");
}

#[test]
fn offsets_are_converted_to_utc() {
    // 01:30 on the 2nd at +02:00 is 23:30 on the 1st in UTC.
    assert_eq!(short("2026-09-02T01:30:00+02:00", now()), "09-01 23:30");
    // 23:30 on the 1st at -05:00 is 04:30 on the 2nd in UTC: today.
    assert_eq!(short("2026-09-01T23:30:00-05:00", now()), "04:30");
    // A local offset of zero reads the same as `Z`.
    assert_eq!(short("2026-09-02T09:15:00+00:00", now()), "09:15");
}

#[test]
fn today_is_the_utc_day_of_now_whatever_offset_it_carries() {
    let late = OffsetDateTime::parse("2026-09-02T23:30:00-05:00", &Rfc3339).unwrap();
    // 04:30 on the 3rd in UTC, so a stamp from 23:00 UTC on the 2nd is yesterday.
    assert_eq!(short("2026-09-02T23:00:00Z", late), "09-02 23:00");
    assert_eq!(short("2026-09-03T01:00:00Z", late), "01:00");
}

#[test]
fn a_stamp_that_is_not_rfc3339_prints_as_written() {
    assert_eq!(short("last tuesday", now()), "last tuesday");
    assert_eq!(short("2026-09-01T08:00", now()), "2026-09-01T08:00");
    assert_eq!(short("", now()), "");
}
