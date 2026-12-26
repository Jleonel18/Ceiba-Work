//! The dates of an imported file: ISO 8601, or as Jira writes them.

use time::{Date, Month};

/// The months of Jira in both languages, the first one January.
const MONTHS: [[&str; 2]; 12] = [
    ["jan", "ene"],
    ["feb", "feb"],
    ["mar", "mar"],
    ["apr", "abr"],
    ["may", "may"],
    ["jun", "jun"],
    ["jul", "jul"],
    ["aug", "ago"],
    ["sep", "sept"],
    ["oct", "oct"],
    ["nov", "nov"],
    ["dec", "dic"],
];

/// The day of `2026-12-24`, `24/Dec/26 3:04 PM` or `24/dic/2026`; the time
/// is not looked at.
pub(super) fn day(text: &str) -> Option<Date> {
    let written = text.trim().split(' ').next()?;
    let slashed = written.contains('/');
    // `T` only sets off the time of ISO: «OCT» has one too.
    let first = if slashed {
        written
    } else {
        written.split('T').next()?
    };
    let mut parts = first.split(if slashed { '/' } else { '-' });
    let (first, month, last) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let (year, month, day) = if slashed {
        let month = month.trim_end_matches('.').to_lowercase();
        let position = MONTHS
            .iter()
            .position(|names| names.contains(&month.as_str()))?;
        let year = match last.len() {
            2 => 2000 + number(last)?,
            4 => number(last)?,
            _ => return None,
        };
        (year, u8::try_from(position + 1).ok()?, number(first)?)
    } else if first.len() == 4 {
        (
            number(first)?,
            u8::try_from(number(month)?).ok()?,
            number(last)?,
        )
    } else {
        return None;
    };
    let month = Month::try_from(month).ok()?;
    Date::from_calendar_date(i32::from(year), month, u8::try_from(day).ok()?).ok()
}

/// Only digits: no sign.
fn number(text: &str) -> Option<u16> {
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_of_writing_a_day() {
        for text in [
            "2026-12-24",
            "2026-12-24T10:00:00Z",
            "2026-12-24 10:00",
            "24/Dec/26 3:04 PM",
            "24/dic/26 3:04 PM",
            "24/Dec/2026",
            " 24/DIC./26 ",
        ] {
            assert_eq!(
                day(text),
                Date::from_calendar_date(2026, Month::December, 24).ok(),
                "{text:?}"
            );
        }
    }

    #[test]
    fn every_month_of_both_languages() {
        for (position, names) in MONTHS.iter().enumerate() {
            for name in names {
                for name in [(*name).to_owned(), name.to_uppercase()] {
                    let month = day(&format!("1/{name}/26")).map(|date| u8::from(date.month()));
                    assert_eq!(month, u8::try_from(position + 1).ok(), "{name}");
                }
            }
        }
    }

    #[test]
    fn anything_else_is_not_a_day() {
        for text in [
            "",
            "mañana",
            "24/12/26",
            "24/xyz/26",
            "31/feb/26",
            "24-12-2026",
            "2026-13-01",
            "24/dic/126",
            "+24/dic/26",
            "24/dic/26/1",
        ] {
            assert_eq!(day(text), None, "{text:?}");
        }
    }
}
