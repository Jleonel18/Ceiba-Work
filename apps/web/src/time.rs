//! Instants of the API (RFC 3339, UTC) in the browser's local time and in
//! the format of the chosen language (D36), with the browser's own `Date`.

use ceiba_ui::Language;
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
