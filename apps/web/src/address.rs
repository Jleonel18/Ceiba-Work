//! The address bar: which route a path means, and back.

use ceiba_ui::Route;
use ceiba_ui::gateway::ProjectId;

pub fn route(path: &str) -> Route {
    let path = path.trim_end_matches('/');
    if path == "/login" {
        return Route::Login;
    }
    match path.strip_prefix("/projects/") {
        Some(id) if !id.is_empty() && !id.contains('/') => Route::Project(ProjectId(id.to_owned())),
        _ => Route::Projects,
    }
}

pub fn path(route: &Route) -> String {
    match route {
        Route::Login => "/login".to_owned(),
        Route::Projects => "/projects".to_owned(),
        Route::Project(project) => format!("/projects/{}", project.0),
    }
}

/// The path the page is at now.
pub fn current_path() -> String {
    web_sys::window()
        .and_then(|window| window.location().pathname().ok())
        .unwrap_or_default()
}

/// The name of the server: the host the page is served from (D32).
pub fn host() -> String {
    web_sys::window()
        .and_then(|window| window.location().hostname().ok())
        .unwrap_or_default()
}

/// How a new address reaches the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// A step the person took: Back returns to where they were.
    New,
    /// A correction of the address that is there (a redirection, the first
    /// page, the Back button): Back still leaves it.
    Replace,
}

/// Shows `route` in the address bar.
pub fn show(route: &Route, entry: Entry) {
    let path = path(route);
    if current_path() == path {
        return;
    }
    if let Some(history) = web_sys::window().and_then(|window| window.history().ok()) {
        let state = wasm_bindgen::JsValue::NULL;
        let _ = match entry {
            Entry::New => history.push_state_with_url(&state, "", Some(&path)),
            Entry::Replace => history.replace_state_with_url(&state, "", Some(&path)),
        };
    }
}

/// A click the page handles itself: the main button and no modifier key.
/// With Ctrl, Cmd, Shift or Alt the browser keeps its own action, such as
/// opening the link in another tab.
pub fn plain_click(event: &web_sys::MouseEvent) -> bool {
    event.button() == 0
        && !(event.ctrl_key() || event.meta_key() || event.shift_key() || event.alt_key())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_routes_match() {
        let project = Route::Project(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned()));
        for route in [Route::Login, Route::Projects, project] {
            assert_eq!(super::route(&path(&route)), route);
        }
        assert_eq!(super::route("/"), Route::Projects);
        assert_eq!(super::route("/projects/a/b"), Route::Projects);
    }
}
