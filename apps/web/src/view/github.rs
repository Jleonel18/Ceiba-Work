//! GitHub in a project, for its admins, and in the panel of an issue (E12,
//! D74).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{
    GitHubItem, GitHubItemKind, GitHubProblem, GitHubRepository, IssueGitHub, PullChecks,
    PullReview, PullState,
};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::github::{GitHubNotice, RepositoryNameError, RepositoryTokenError};
use leptos::ev;
use leptos::prelude::*;

use super::{FailureNotice, NoticeBox, Spinner, TextNotice, store};
use crate::texts::GitHubTexts;
use crate::time;

/// The form of GitHub for a token that only reads what the plugin asks for,
/// already filled in.
const NEW_TOKEN: &str = "https://github.com/settings/personal-access-tokens/new\
    ?name=Ceiba%20Work&contents=read&pull_requests=read&statuses=read";

/// What came from outside is a link only if it is a page of the web.
fn web_address(url: &str) -> Option<String> {
    (url.starts_with("https://") || url.starts_with("http://")).then(|| url.to_owned())
}

#[component]
pub fn GitHubTab() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().github;
    let state = Memo::new(move |_| {
        store.project(|page| match page.github().state() {
            Loadable::Loading => None,
            Loadable::Failed => Some(false),
            Loadable::Loaded(_) => Some(true),
        })
    });
    let help = move || {
        let (before, after) = t().help;
        let key = store.project(|page| page.project().key.clone());
        format!("{before}{key}{after}")
    };
    let content = move || {
        match state.get() {
        None => view! { <div class="tray loading" aria-busy="true">"…"</div> }.into_any(),
        Some(false) => view! {
            <div class="failed">
                <NoticeBox notice=move || t().load_failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                    {move || store.texts().retry}
                </button>
            </div>
        }
        .into_any(),
        Some(true) => view! { <Told/> <Repositories/> <Connect/> }.into_any(),
    }
    };
    view! {
        <section class="section github" aria-labelledby="github-title">
            <div class="section-head">
                <div><h2 id="github-title">{move || t().tab}</h2><p>{help}</p></div>
            </div>
            {content}
        </section>
    }
}

/// What happened to the last thing asked for.
#[component]
fn Told() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().github;
    let notice = move || {
        let notice = store.project(|page| page.github().notice().cloned());
        notice.map(|notice| match notice {
            GitHubNotice::Disconnected(name) => {
                let detail = move || {
                    let (before, after) = t().disconnected_detail;
                    format!("{before}{name}{after}")
                };
                view! { <TextNotice title=move || t().disconnected.to_owned() detail=detail dot="dot ro"/> }
                    .into_any()
            }
            GitHubNotice::Unreachable => {
                view! { <NoticeBox notice=move || t().unreachable dot="dot signal"/> }.into_any()
            }
            GitHubNotice::RateLimited => {
                view! { <NoticeBox notice=move || t().rate_limited dot="dot signal"/> }.into_any()
            }
            GitHubNotice::NotDownloaded => {
                let words = move || store.texts().plugins.not_downloaded;
                view! { <NoticeBox notice=words dot="dot signal"/> }.into_any()
            }
            GitHubNotice::TooMany => {
                view! { <NoticeBox notice=move || t().too_many dot="dot signal"/> }.into_any()
            }
            GitHubNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
        })
    };
    view! { <div class="status" role="status">{notice}</div> }
}

fn problem_text(problem: GitHubProblem, texts: &GitHubTexts) -> &'static str {
    match problem {
        GitHubProblem::TokenRefused => texts.problem_token,
        GitHubProblem::RepositoryNotFound => texts.problem_not_found,
        GitHubProblem::RateLimited => texts.problem_rate,
        GitHubProblem::Unreachable => texts.problem_unreachable,
        GitHubProblem::TokenUnreadable => texts.problem_unreadable,
    }
}

#[component]
fn Repositories() -> impl IntoView {
    let store = store();
    let repositories =
        Memo::new(move |_| store.project(|page| page.github().repositories().to_vec()));
    move || {
        let repositories = repositories.get();
        (!repositories.is_empty()).then(|| {
            view! {
                <ul class="repositories">
                    {repositories.into_iter().map(|repository| view! { <RepositoryRow repository kept=false/> }).collect_view()}
                </ul>
            }
        })
    }
}

/// In the tab «Plugins», what GitHub left connected in a project that turned
/// it off (D80).
#[component]
pub fn KeptRepositories() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().github;
    let kept = Memo::new(move |_| {
        store.project(|page| page.kept_repositories().map(<[GitHubRepository]>::to_vec))
    });
    move || {
        kept.get().map(|kept| {
            let list = (!kept.is_empty()).then(|| {
                view! {
                    <p class="what">{t().kept}</p>
                    <ul class="repositories" role="list">
                        {kept.into_iter().map(|repository| view! { <RepositoryRow repository kept=true/> }).collect_view()}
                    </ul>
                }
            });
            view! { <div class="left">{list}<Told/></div> }
        })
    }
}

/// `kept`: GitHub is off in the project, and it can only be disconnected.
#[component]
fn RepositoryRow(repository: GitHubRepository, kept: bool) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().github;
    let GitHubRepository {
        id,
        name,
        synced_at,
        problem,
    } = repository;
    let id = StoredValue::new(id);
    let syncing =
        Memo::new(move |_| store.project(|page| page.github().is_syncing(&id.read_value())));
    let confirming =
        Memo::new(move |_| store.project(|page| page.github().is_confirming(&id.read_value())));
    let disconnecting = move || store.project(|page| page.github().is_disconnecting());
    let state = move || {
        if syncing.get() {
            return view! { <Spinner/> {t().syncing} }.into_any();
        }
        if let Some(problem) = problem {
            return view! { <i class="dot sm signal"></i> {problem_text(problem, t())} }.into_any();
        }
        match &synced_at {
            Some(at) => {
                let (before, after) = t().synced;
                let at = time::local(at, store.with(|app| app.language()), true);
                view! { <i class="dot sm member"></i> {format!("{before}{at}{after}")} }.into_any()
            }
            None => view! { <i class="dot sm ro"></i> {t().waiting} }.into_any(),
        }
    };
    let actions = move || {
        if confirming.get() {
            view! {
                <p class="confirm">{if kept { t().confirm_kept } else { t().confirm }}</p>
                <button class="btn second small" type="button" aria-disabled=move || disconnecting().to_string()
                    on:click=move |_| store.send(Msg::DisconnectRepositoryConfirmed)>{t().disconnect}</button>
                <button class="link-act" type="button"
                    on:click=move |_| store.send(Msg::DisconnectRepositoryCancelled)>{t().keep}</button>
            }
            .into_any()
        } else {
            view! {
                {(!kept).then(|| view! {
                    <button class="link-act" type="button" aria-disabled=move || syncing.get().to_string()
                        on:click=move |_| store.send(Msg::SyncRepositoryPressed(id.get_value()))>{t().sync}</button>
                })}
                <button class="link-act" type="button"
                    on:click=move |_| store.send(Msg::DisconnectRepositoryPressed(id.get_value()))>{t().disconnect}</button>
            }
            .into_any()
        }
    };
    view! {
        <li>
            <div><h3>{name}</h3>{(!kept).then(|| view! { <p class="state" role="status">{state}</p> })}</div>
            <div class="acts">{actions}</div>
        </li>
    }
}

/// Connecting one: again with the same name changes its token.
#[component]
fn Connect() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().github;
    let local = move || store.with(|app| app.is_local());
    let can_connect = Memo::new(move |_| store.project(|page| page.github().can_connect()));
    move || {
        if can_connect.get() {
            view! { <ConnectForm/> }.into_any()
        } else {
            let notice = move || {
                if local() {
                    t().no_key_local
                } else {
                    t().no_key
                }
            };
            view! { <NoticeBox notice=notice dot="dot signal"/> }.into_any()
        }
    }
}

#[component]
fn ConnectForm() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().github;
    let connecting = move || store.project(|page| page.github().is_connecting());
    let name_error = move || store.project(|page| page.github().name_error());
    let token_error = move || store.project(|page| page.github().token_error());
    let wrong =
        |text: &'static str| view! { <p class="err"><i class="dot sm signal"></i>{text}</p> };
    view! {
        <form class="formcard" novalidate on:submit=move |ev: ev::SubmitEvent| {
            ev.prevent_default();
            store.send(Msg::ConnectRepositoryPressed);
        }>
            <div class="field">
                <label class="label" for="repository-name">{move || t().repository}</label>
                <input class="input" id="repository-name" type="text" autocomplete="off" autocapitalize="off" spellcheck="false"
                    placeholder="acme/tienda"
                    aria-invalid=move || name_error().is_some().to_string()
                    aria-describedby="repository-name-msg"
                    readonly=connecting
                    prop:value=move || store.project(|page| page.github().name().to_owned())
                    on:input=move |ev| store.send(Msg::RepositoryNameTyped(event_target_value(&ev)))/>
                <div id="repository-name-msg">
                    {move || match name_error() {
                        Some(RepositoryNameError::Missing) => wrong(t().repository_missing).into_any(),
                        Some(RepositoryNameError::Invalid) => wrong(t().repository_invalid).into_any(),
                        Some(RepositoryNameError::NotFound) => wrong(t().repository_not_found).into_any(),
                        None => view! { <p class="help">{t().repository_help}</p> }.into_any(),
                    }}
                </div>
            </div>
            <div class="field">
                <label class="label" for="repository-token">{move || t().token}</label>
                <input class="input" id="repository-token" type="password" autocomplete="off"
                    aria-invalid=move || token_error().is_some().to_string()
                    aria-describedby="repository-token-msg"
                    readonly=connecting
                    prop:value=move || store.project(|page| page.github().token().to_owned())
                    on:input=move |ev| store.send(Msg::RepositoryTokenTyped(event_target_value(&ev)))/>
                <div id="repository-token-msg">
                    {move || match token_error() {
                        Some(RepositoryTokenError::Missing) => wrong(t().token_missing).into_any(),
                        Some(RepositoryTokenError::Refused) => wrong(t().token_refused).into_any(),
                        None => view! { <p class="help">{t().token_help}</p> }.into_any(),
                    }}
                </div>
                <a class="new-token" href=NEW_TOKEN target="_blank" rel="noopener noreferrer">
                    {move || t().token_link}<span class="sr-only">" "{move || t().new_tab}</span>
                </a>
            </div>
            <div class="foot">
                <button class="btn go" type="submit" aria-disabled=move || connecting().to_string()>
                    {move || if connecting() {
                        view! { <Spinner/> {t().connecting} }.into_any()
                    } else {
                        t().connect.into_any()
                    }}
                </button>
            </div>
        </form>
    }
}

/// What GitHub has of the issue whose panel is open (E12-2); nothing if the
/// project is not connected.
#[component]
pub fn IssueGitHubSection(#[prop(into)] key: Signal<String>) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().github;
    let github = Memo::new(move |_| {
        store.project(|page| page.board().panel().map(|panel| panel.github().clone()))
    });
    let content = move || {
        match github.get()? {
        Loadable::Loading | Loadable::Loaded(IssueGitHub { on: false, .. }) => None,
        Loadable::Failed => Some(
            view! {
                <p class="help">{t().issue_failed}</p>
                <button class="link-act" type="button"
                    on:click=move |_| store.send(Msg::RetryIssueGitHubPressed)>{store.texts().retry}</button>
            }
            .into_any(),
        ),
        Loadable::Loaded(IssueGitHub { items, .. }) if items.is_empty() => {
            let (before, after) = t().issue_empty;
            Some(view! { <p class="help">{format!("{before}{}{after}", key.get())}</p> }.into_any())
        }
        Loadable::Loaded(IssueGitHub { items, .. }) => Some(
            view! { <ul>{items.into_iter().map(|item| view! { <Item item/> }).collect_view()}</ul> }
                .into_any(),
        ),
    }
    };
    move || {
        content().map(|content| {
            view! {
                <section class="issue-github" aria-labelledby="issue-github-title">
                    <h3 class="label" id="issue-github-title">{t().tab}</h3>
                    {content}
                </section>
            }
        })
    }
}

#[component]
fn Item(item: GitHubItem) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().github;
    let (dot, what) = match item.kind {
        GitHubItemKind::Pull { state, .. } => (
            match state {
                PullState::Draft | PullState::Closed => "dot sm ro",
                PullState::Open => "dot sm member",
                PullState::Merged => "dot sm admin",
            },
            format!("#{} {}", item.id, item.title),
        ),
        GitHubItemKind::Branch => ("dot sm ro", item.id),
        GitHubItemKind::Commit => ("dot sm ro", item.title),
    };
    let facts = move || {
        let facts: Vec<_> = match item.kind {
            GitHubItemKind::Branch => vec![t().branch],
            GitHubItemKind::Commit => vec![t().commit],
            GitHubItemKind::Pull {
                state,
                checks,
                review,
            } => {
                let state = match state {
                    PullState::Draft => t().draft,
                    PullState::Open => t().open,
                    PullState::Merged => t().merged,
                    PullState::Closed => t().closed,
                };
                let checks = checks.map(|checks| match checks {
                    PullChecks::Pending => t().checks_pending,
                    PullChecks::Success => t().checks_success,
                    PullChecks::Failure => t().checks_failure,
                });
                let review = review.map(|review| match review {
                    PullReview::Required => t().review_required,
                    PullReview::Approved => t().review_approved,
                    PullReview::ChangesRequested => t().review_changes,
                });
                std::iter::once(state).chain(checks).chain(review).collect()
            }
        };
        facts.join(" · ")
    };
    let name = match web_address(&item.url) {
        Some(url) => view! {
            <a href=url target="_blank" rel="noopener noreferrer">
                {what}<span class="sr-only">" "{move || t().new_tab}</span>
            </a>
        }
        .into_any(),
        None => view! { <span>{what}</span> }.into_any(),
    };
    view! {
        <li>
            <i class=dot></i>
            <div>{name}<p>{facts}" · "{item.repository}</p></div>
        </li>
    }
}
