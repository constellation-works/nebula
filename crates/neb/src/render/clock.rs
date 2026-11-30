//! The one short time form of the human views; imports no sibling modules.
//! A stored timestamp as a person reads it (STD-01 §R38): UTC, `HH:MM` for
//! today and `MM-DD HH:MM` for an earlier day. The full stamp stays in
//! `--json` (STD-01 §R11), which never passes through here.
//!
//! Date-only values (`created`, `updated`, `closed.at`, a note's date, a
//! commit's date) carry no time of day, so they print as stored and do not
//! come through here either.

use time::{
    OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339, macros::format_description,
};

/// The instant the human views measure "today" against.
pub(crate) fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

/// `stamp` in the short UTC form, measured against `now`.
///
/// A stamp that is not RFC 3339 (the core normalises the legacy form, so
/// this is a hand-edited one) prints as written: a guess at what it meant
/// would pass for a fact.
pub(crate) fn short(stamp: &str, now: OffsetDateTime) -> String {
    let Ok(at) = OffsetDateTime::parse(stamp, &Rfc3339) else {
        return stamp.to_string();
    };
    let at = at.to_offset(UtcOffset::UTC);
    let form = if at.date() == now.to_offset(UtcOffset::UTC).date() {
        at.format(format_description!("[hour]:[minute]"))
    } else {
        at.format(format_description!("[month]-[day] [hour]:[minute]"))
    };
    form.unwrap_or_else(|_| stamp.to_string())
}
