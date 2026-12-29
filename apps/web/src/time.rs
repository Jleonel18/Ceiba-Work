//! Instants of the API (RFC 3339, UTC) in the browser's local time and in
//! the format of the chosen language (D36), with the browser's own `Date`.

use ceiba_ui::Language;
use ceiba_ui::screens::timeline::Day;
use wasm_bindgen::JsValue;

fn date(iso: &str) -> Option<js_sys::Date> {
    let date = js_sys::Date::new(&JsValue::from_str(iso));
    (!date.get_time().is_nan()).then_some(date)
}

fn options(pairs: &[(&str, &str)]) -> JsValue {
    let options = js_sys::Object::new();
    for (key, value) in pairs {
        let _ = js_sys::Reflect::set(&options, &(*key).into(), &(*value).into());
    }
    options.into()
}

/// «18 nov 2026, 09:12», or the date alone.
pub fn local(iso: &str, language: Language, with_time: bool) -> String {
    let Some(date) = date(iso) else {
        return iso.to_owned();
    };
    let pairs: &[(&str, &str)] = if with_time {
        &[("dateStyle", "medium"), ("timeStyle", "short")]
    } else {
        &[("dateStyle", "medium")]
    };
    date.to_locale_string(language.tag(), &options(pairs))
        .into()
}

/// A civil date has no timezone: format it in UTC so the browser's locale
/// does not move it to the previous or following day.
pub fn civil(iso: &str, language: Language) -> String {
    let Some(date) = date(&format!("{iso}T00:00:00.000Z")) else {
        return iso.to_owned();
    };
    date.to_locale_date_string(
        language.tag(),
        &options(&[("dateStyle", "medium"), ("timeZone", "UTC")]),
    )
    .into()
}

/// The month of a civil date: «dic», or «diciembre de 2026» with its year.
pub fn month(iso: &str, language: Language, with_year: bool) -> String {
    let Some(date) = date(&format!("{iso}T00:00:00.000Z")) else {
        return iso.to_owned();
    };
    let pairs: &[(&str, &str)] = if with_year {
        &[("month", "long"), ("year", "numeric"), ("timeZone", "UTC")]
    } else {
        &[("month", "short"), ("timeZone", "UTC")]
    };
    date.to_locale_date_string(language.tag(), &options(pairs))
        .into()
}

/// Today where the person is.
pub fn today() -> Day {
    civil_day(&js_sys::Date::new_0())
}

fn civil_day(date: &js_sys::Date) -> Day {
    // Always a date the calendar has; the epoch is never reached.
    i32::try_from(date.get_full_year())
        .ok()
        .and_then(|year| Day::of(year, date.get_month() + 1, date.get_date()))
        .unwrap_or_default()
}

/// An instant in milliseconds since 1970, to place it in a chart.
pub fn millis(iso: &str) -> Option<f64> {
    date(iso).map(|date| date.get_time())
}

/// The day an instant is of, where the person is.
pub fn day_of(millis: f64) -> Day {
    civil_day(&js_sys::Date::new(&JsValue::from_f64(millis)))
}

/// When a day starts where the person is.
pub fn midnight(day: Day) -> f64 {
    let (year, month, date) = day.date();
    js_sys::Date::new_with_year_month_day(
        year.unsigned_abs(),
        i32::try_from(month).unwrap_or(1) - 1,
        i32::try_from(date).unwrap_or(1),
    )
    .get_time()
}

/// «29 dic»: a day of a chart.
pub fn short_day(day: Day, language: Language) -> String {
    let Some(date) = date(&format!("{}T00:00:00.000Z", day.iso())) else {
        return day.iso();
    };
    date.to_locale_date_string(
        language.tag(),
        &options(&[("day", "numeric"), ("month", "short"), ("timeZone", "UTC")]),
    )
    .into()
}

/// The time alone: «09:12».
pub fn clock(iso: &str, language: Language) -> String {
    let Some(date) = date(iso) else {
        return iso.to_owned();
    };
    date.to_locale_string(language.tag(), &options(&[("timeStyle", "short")]))
        .into()
}

/// The date and the time apart: «19 nov 2026» and «10:42».
pub fn date_and_time(iso: &str, language: Language) -> (String, String) {
    let Some(date) = date(iso) else {
        return (iso.to_owned(), String::new());
    };
    (
        date.to_locale_date_string(language.tag(), &options(&[("dateStyle", "medium")]))
            .into(),
        date.to_locale_time_string(language.tag()).into(),
    )
}
