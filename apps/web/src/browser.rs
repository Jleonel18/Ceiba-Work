//! What the interface takes from the browser itself: the clipboard and a
//! name for the device (D36).

use ceiba_ui::Clipboard;
use wasm_bindgen_futures::JsFuture;

/// The `Clipboard` adapter: `navigator.clipboard`. A browser without it,
/// or without permission, copies nothing; the code stays on screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct BrowserClipboard;

impl Clipboard for BrowserClipboard {
    async fn copy(&self, text: &str) -> bool {
        let Some(window) = web_sys::window() else {
            return false;
        };
        let navigator = window.navigator();
        // An old browser, or a page not served over HTTPS, has none: calling
        // it would throw before any promise exists.
        let has_clipboard = js_sys::Reflect::get(&navigator, &"clipboard".into())
            .is_ok_and(|clipboard| !clipboard.is_undefined() && !clipboard.is_null());
        if !has_clipboard {
            return false;
        }
        let promise = navigator.clipboard().write_text(text);
        JsFuture::from(promise).await.is_ok()
    }
}

/// What this browser is called in «Mi cuenta»: «Firefox · Linux».
pub fn device_name() -> Option<String> {
    let agent = web_sys::window()?.navigator().user_agent().ok()?;
    Some(name_of(&agent))
}

/// The browser and the system an user agent says, by the marks each one
/// leaves; one that says nothing known is «Navegador».
fn name_of(agent: &str) -> String {
    let browser = if agent.contains("Edg/") || agent.contains("EdgA/") || agent.contains("EdgiOS/")
    {
        "Edge"
    } else if agent.contains("OPR/") {
        "Opera"
    } else if agent.contains("Firefox/") || agent.contains("FxiOS/") {
        "Firefox"
    } else if agent.contains("Chrome/") || agent.contains("CriOS/") {
        "Chrome"
    } else if agent.contains("Safari/") {
        "Safari"
    } else {
        "Navegador"
    };
    let system = if agent.contains("iPhone") {
        "iPhone"
    } else if agent.contains("iPad") {
        "iPad"
    } else if agent.contains("Android") {
        "Android"
    } else if agent.contains("Windows") {
        "Windows"
    } else if agent.contains("Mac OS X") || agent.contains("Macintosh") {
        "macOS"
    } else if agent.contains("CrOS") {
        "ChromeOS"
    } else if agent.contains("Linux") {
        "Linux"
    } else {
        return browser.to_owned();
    };
    format!("{browser} · {system}")
}

#[cfg(test)]
mod tests {
    use super::name_of;

    #[test]
    fn names_the_common_browsers_and_systems() {
        let cases = [
            (
                "Mozilla/5.0 (X11; Linux x86_64; rv:132.0) Gecko/20100101 Firefox/132.0",
                "Firefox · Linux",
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36 Edg/131.0",
                "Edge · Windows",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
                "Safari · iPhone",
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36",
                "Chrome · macOS",
            ),
            (
                "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36 EdgA/131.0",
                "Edge · Android",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 EdgiOS/131.0 Mobile/15E148 Safari/605.1.15",
                "Edge · iPhone",
            ),
            ("curl/8.5", "Navegador"),
        ];
        for (agent, name) in cases {
            assert_eq!(name_of(agent), name, "{agent}");
        }
    }
}
