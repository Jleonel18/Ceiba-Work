//! The address bar: which route a path means, and back.

use ceiba_ui::Route;
use ceiba_ui::gateway::{IssueId, ProjectId};

pub fn route(path: &str) -> Route {
    let path = path.trim_end_matches('/');
    match path {
        "/login" => return Route::Login,
        "/setup" => return Route::Setup,
        "/register" => return Route::Register,
        "/password-reset" => return Route::PasswordReset,
        "/account" => return Route::Account,
        "/organization" => return Route::Organization,
        "/plugins" => return Route::Plugins,
        _ => {}
    }
    let Some(rest) = path.strip_prefix("/projects/") else {
        return Route::Projects;
    };
    match rest.split_once('/') {
        None if !rest.is_empty() => Route::Project(ProjectId(rest.to_owned())),
        Some((id, "members")) if !id.is_empty() => Route::ProjectMembers(ProjectId(id.to_owned())),
        Some((id, "sprints")) if !id.is_empty() => Route::ProjectSprints(ProjectId(id.to_owned())),
        Some((id, "versions")) if !id.is_empty() => {
            Route::ProjectVersions(ProjectId(id.to_owned()))
        }
        Some((id, "backlog")) if !id.is_empty() => Route::ProjectBacklog(ProjectId(id.to_owned())),
        Some((id, "list")) if !id.is_empty() => Route::ProjectListView(ProjectId(id.to_owned())),
        Some((id, "timeline")) if !id.is_empty() => {
            Route::ProjectTimeline(ProjectId(id.to_owned()))
        }
        Some((id, "reports")) if !id.is_empty() => Route::ProjectReports(ProjectId(id.to_owned())),
        Some((id, "activity")) if !id.is_empty() => {
            Route::ProjectActivity(ProjectId(id.to_owned()))
        }
        Some((id, "github")) if !id.is_empty() => Route::ProjectGitHub(ProjectId(id.to_owned())),
        Some((id, "ai")) if !id.is_empty() => Route::ProjectAi(ProjectId(id.to_owned())),
        Some((id, "plugins")) if !id.is_empty() => Route::ProjectPlugins(ProjectId(id.to_owned())),
        Some((id, rest)) if !id.is_empty() => match rest.strip_prefix("issues/") {
            Some(issue) if !issue.is_empty() && !issue.contains('/') => {
                Route::Issue(ProjectId(id.to_owned()), IssueId(issue.to_owned()))
            }
            _ => Route::Projects,
        },
        _ => Route::Projects,
    }
}

pub fn path(route: &Route) -> String {
    match route {
        Route::Login => "/login".to_owned(),
        Route::Setup => "/setup".to_owned(),
        Route::Register => "/register".to_owned(),
        Route::PasswordReset => "/password-reset".to_owned(),
        Route::Account => "/account".to_owned(),
        Route::Organization => "/organization".to_owned(),
        Route::Plugins => "/plugins".to_owned(),
        Route::Projects => "/projects".to_owned(),
        Route::Project(project) => format!("/projects/{}", project.0),
        Route::ProjectMembers(project) => format!("/projects/{}/members", project.0),
        Route::ProjectSprints(project) => format!("/projects/{}/sprints", project.0),
        Route::ProjectVersions(project) => format!("/projects/{}/versions", project.0),
        Route::ProjectBacklog(project) => format!("/projects/{}/backlog", project.0),
        Route::ProjectListView(project) => format!("/projects/{}/list", project.0),
        Route::ProjectTimeline(project) => format!("/projects/{}/timeline", project.0),
        Route::ProjectReports(project) => format!("/projects/{}/reports", project.0),
        Route::ProjectActivity(project) => format!("/projects/{}/activity", project.0),
        Route::ProjectGitHub(project) => format!("/projects/{}/github", project.0),
        Route::ProjectAi(project) => format!("/projects/{}/ai", project.0),
        Route::ProjectPlugins(project) => format!("/projects/{}/plugins", project.0),
        Route::Issue(project, issue) => format!("/projects/{}/issues/{}", project.0, issue.0),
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

/// The origin the page is served from, such as `https://ceiba.example.com`.
pub fn origin() -> String {
    web_sys::window()
        .and_then(|window| window.location().origin().ok())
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
    let Some(location) = web_sys::window().map(|window| window.location()) else {
        return;
    };
    let current = location.pathname().unwrap_or_default();
    let rest = format!(
        "{}{}",
        location.search().unwrap_or_default(),
        location.hash().unwrap_or_default()
    );
    let Some(path) = new_address(route, &current, &rest) else {
        return;
    };
    if let Some(history) = web_sys::window().and_then(|window| window.history().ok()) {
        let state = wasm_bindgen::JsValue::NULL;
        let _ = match entry {
            Entry::New => history.push_state_with_url(&state, "", Some(&path)),
            Entry::Replace => history.replace_state_with_url(&state, "", Some(&path)),
        };
    }
}

/// The address to write for `route`, if the bar does not already show it.
/// A path that already means `route` (`/`, `/projects/`) is only written
/// the canonical way, and keeps its query and fragment (`rest`); another
/// page starts without them.
fn new_address(route: &Route, current: &str, rest: &str) -> Option<String> {
    let canonical = path(route);
    if current == canonical {
        None
    } else if self::route(current) == *route {
        Some(format!("{canonical}{rest}"))
    } else {
        Some(canonical)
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
        for route in [
            Route::Login,
            Route::Setup,
            Route::Register,
            Route::PasswordReset,
            Route::Projects,
            project,
            Route::Account,
            Route::Organization,
            Route::Plugins,
            Route::ProjectMembers(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::ProjectSprints(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::ProjectVersions(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::ProjectBacklog(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::ProjectListView(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::ProjectTimeline(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::ProjectGitHub(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::ProjectAi(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::ProjectPlugins(ProjectId("0190f000-0000-7000-8000-000000000001".to_owned())),
            Route::Issue(ProjectId("a".to_owned()), IssueId("b".to_owned())),
        ] {
            assert_eq!(super::route(&path(&route)), route);
        }
        assert_eq!(super::route("/"), Route::Projects);
        for path in [
            "/projects/a/b",
            "/projects/a/issues",
            "/projects/a/issues/b/c",
        ] {
            assert_eq!(super::route(path), Route::Projects);
        }
    }

    #[test]
    fn the_canonical_address_is_left_alone() {
        assert_eq!(new_address(&Route::Projects, "/projects", "?a=1#b"), None);
    }

    #[test]
    fn a_path_of_the_same_page_keeps_its_query_and_fragment() {
        assert_eq!(
            new_address(&Route::Projects, "/", "?a=1#b").as_deref(),
            Some("/projects?a=1#b")
        );
        assert_eq!(
            new_address(&Route::Projects, "/projects/a/b", "#top").as_deref(),
            Some("/projects#top")
        );
    }

    #[test]
    fn another_page_starts_without_them() {
        assert_eq!(
            new_address(&Route::Login, "/projects", "?a=1#b").as_deref(),
            Some("/login")
        );
    }
}
