//! Steps of GitHub in a project and in an issue (E12-1, E12-2, E12-3).

use ceiba_ui::gateway::{GatewayError, GitHubItemKind, GitHubProblem, GitHubRepository, PullState};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::github::{
    GitHubNotice, GitHubTab, RepositoryNameError, RepositoryTokenError,
};
use ceiba_ui::screens::project::{ProjectPage, ProjectTab, ProjectView};
use ceiba_ui::{Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, refusal};

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn github(world: &UiWorld) -> &GitHubTab {
    page(world).github()
}

fn repository<'a>(world: &'a UiWorld, name: &str) -> &'a GitHubRepository {
    let mut all = github(world).repositories().iter();
    all.find(|one| one.name == name).expect("the repository")
}

#[given(expr = "que en el GitHub de prueba existe {string} y lo abre el token {string}")]
fn exists(world: &mut UiWorld, name: String, token: String) {
    *world.server.in_github.borrow_mut() = Some((name, token));
}

#[given(expr = "que el proyecto {string} está conectado con {string}")]
fn is_connected(world: &mut UiWorld, _key: String, name: String) {
    let mut repository = world.server.connected_with(&name);
    repository.synced_at = Some("2026-12-22T14:00:00Z".to_owned());
    world.server.repositories.borrow_mut().push(repository);
}

#[given("que GitHub ya no acepta su token")]
fn token_revoked(world: &mut UiWorld) {
    world.server.token_revoked.set(true);
}

#[given("que la instalación no tiene clave para los tokens")]
fn no_key(world: &mut UiWorld) {
    world.server.no_secret_key.set(true);
}

#[given("que el servidor falla una vez al dar los repositorios")]
fn list_fails(world: &mut UiWorld) {
    let lost = GatewayError::Unreachable;
    world.server.fail_next(Call::ProjectGitHub, lost);
}

#[given("que el servidor falla una vez al dar lo de GitHub de una tarea")]
fn issue_fails(world: &mut UiWorld) {
    let lost = GatewayError::Unreachable;
    world.server.fail_next(Call::IssueGitHub, lost);
}

#[when(expr = "el servidor contesta {string} al conectar")]
fn connect_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::ConnectRepository, refusal(&code));
}

#[when(expr = "abre la dirección de GitHub del proyecto {string}")]
async fn opens(world: &mut UiWorld, key: String) {
    let id = world.server.with_project(&key, |found| found.id.clone());
    world.go(Route::ProjectGitHub(id)).await;
}

#[when("pulsa la pestaña «GitHub»")]
async fn presses_tab(world: &mut UiWorld) {
    let id = page(world).project().id.clone();
    world.go(Route::ProjectGitHub(id)).await;
}

#[when(expr = "escribe el repositorio {string} y el token {string}")]
async fn types(world: &mut UiWorld, name: String, token: String) {
    world.send(Msg::RepositoryNameTyped(name)).await;
    world.send(Msg::RepositoryTokenTyped(token)).await;
}

#[when("pulsa «Conectar»")]
async fn connects(world: &mut UiWorld) {
    world.send(Msg::ConnectRepositoryPressed).await;
}

#[when(expr = "sincroniza el repositorio {string}")]
async fn syncs(world: &mut UiWorld, name: String) {
    let id = repository(world, &name).id.clone();
    world.send(Msg::SyncRepositoryPressed(id)).await;
}

#[when(expr = "pulsa «Desconectar» en {string}")]
async fn disconnects(world: &mut UiWorld, name: String) {
    let id = repository(world, &name).id.clone();
    world
        .send(Msg::DisconnectRepositoryPressed(id.clone()))
        .await;
    assert!(github(world).is_confirming(&id));
}

#[when("se arrepiente de desconectarlo")]
async fn cancels(world: &mut UiWorld) {
    world.send(Msg::DisconnectRepositoryCancelled).await;
    // Confirming nothing disconnects nothing.
    world.send(Msg::DisconnectRepositoryConfirmed).await;
}

#[when("confirma que lo desconecta")]
async fn confirms(world: &mut UiWorld) {
    world.send(Msg::DisconnectRepositoryConfirmed).await;
}

#[when("pide otra vez lo de GitHub de la tarea")]
async fn retries_issue(world: &mut UiWorld) {
    world.send(Msg::RetryIssueGitHubPressed).await;
}

#[then("ve la pestaña «GitHub»")]
fn has_tab(world: &mut UiWorld) {
    assert!(page(world).shows_github());
}

#[then("no ve la pestaña «GitHub»")]
fn no_tab(world: &mut UiWorld) {
    assert!(!page(world).shows_github());
}

#[then("ve el tablero en lugar de GitHub")]
fn board_instead(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::Board);
    let project = page(world).project().id.clone();
    assert_eq!(*world.app().route(), Route::Project(project));
    assert!(matches!(
        page(world).board().workflow(),
        Loadable::Loaded(_)
    ));
}

#[then("no se piden los repositorios")]
fn not_asked(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ProjectGitHub), 0);
}

#[then("no ve ningún repositorio conectado")]
fn none_connected(world: &mut UiWorld) {
    assert!(page(world).shows_github());
    assert!(github(world).can_connect());
    assert_eq!(github(world).repositories(), []);
}

#[then(expr = "ve el repositorio {string} al día")]
fn up_to_date(world: &mut UiWorld, name: String) {
    let repository = repository(world, &name);
    assert!(repository.synced_at.is_some());
    assert_eq!(repository.problem, None);
    assert!(!github(world).is_syncing(&repository.id));
    assert!(!github(world).is_confirming(&repository.id));
}

#[then(expr = "ve en el repositorio {string} el problema {string}")]
fn has_problem(world: &mut UiWorld, name: String, problem: String) {
    let expected = match problem.as_str() {
        "token_refused" => GitHubProblem::TokenRefused,
        other => panic!("unknown problem {other:?}"),
    };
    assert_eq!(repository(world, &name).problem, Some(expected));
}

#[then("el formulario de GitHub queda vacío")]
fn form_is_empty(world: &mut UiWorld) {
    assert_eq!((github(world).name(), github(world).token()), ("", ""));
}

#[then(expr = "el token escrito sigue siendo {string}")]
fn token_stays(world: &mut UiWorld, token: String) {
    assert_eq!(github(world).token(), token);
}

#[then(expr = "ve en el repositorio el error {string}")]
fn name_error(world: &mut UiWorld, error: String) {
    let expected = match error.as_str() {
        "missing" => RepositoryNameError::Missing,
        "invalid" => RepositoryNameError::Invalid,
        "not_found" => RepositoryNameError::NotFound,
        other => panic!("unknown error {other:?}"),
    };
    assert_eq!(github(world).name_error(), Some(expected));
}

#[then(expr = "ve en el token el error {string}")]
fn token_error(world: &mut UiWorld, error: String) {
    let expected = match error.as_str() {
        "missing" => RepositoryTokenError::Missing,
        "refused" => RepositoryTokenError::Refused,
        other => panic!("unknown error {other:?}"),
    };
    assert_eq!(github(world).token_error(), Some(expected));
}

#[then("no se conecta nada")]
fn nothing_connected(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ConnectRepository), 0);
}

#[then("ve el aviso de que GitHub no contesta")]
fn unreachable(world: &mut UiWorld) {
    let notice = github(world).notice();
    assert_eq!(notice, Some(&GitHubNotice::Unreachable));
}

#[then(expr = "ve el aviso de que {string} ya no está conectado")]
fn disconnected(world: &mut UiWorld, name: String) {
    let expected = GitHubNotice::Disconnected(name);
    assert_eq!(github(world).notice(), Some(&expected));
}

#[then("los plugins no muestran repositorios")]
fn none_kept(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::Plugins);
    assert_eq!(page(world).kept_repositories(), None);
}

#[then(expr = "los plugins muestran que sigue conectado {string}")]
fn kept(world: &mut UiWorld, expected: String) {
    assert_eq!(page(world).tab(), ProjectTab::Plugins);
    let kept = page(world).kept_repositories().expect("GitHub off");
    let names: Vec<_> = kept.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names.join(", "), expected);
}

#[then("ve que falta la clave de la instalación")]
fn key_missing(world: &mut UiWorld) {
    assert!(github(world).is_on());
    assert!(!github(world).can_connect());
}

#[then("ve el aviso de que no se pudieron cargar los repositorios")]
fn load_failed(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::GitHub);
    assert_eq!(*github(world).state(), Loadable::Failed);
}

fn of_issue(world: &UiWorld) -> &Loadable<ceiba_ui::gateway::IssueGitHub> {
    page(world).board().panel().expect("the panel").github()
}

#[then("la tarea no habla de GitHub")]
fn issue_says_nothing(world: &mut UiWorld) {
    assert!(!of_issue(world).loaded().expect("an answer").on);
}

#[then("la tarea dice que no pudo pedir lo de GitHub")]
fn issue_failed(world: &mut UiWorld) {
    assert_eq!(*of_issue(world), Loadable::Failed);
}

#[then(expr = "la tarea muestra de GitHub {string}")]
fn issue_shows(world: &mut UiWorld, expected: String) {
    let shown = of_issue(world).loaded().expect("an answer");
    let told = shown.items.iter().map(|item| match item.kind {
        GitHubItemKind::Pull { state, .. } => {
            let state = match state {
                PullState::Draft => "draft",
                PullState::Open => "open",
                PullState::Merged => "merged",
                PullState::Closed => "closed",
            };
            format!("PR {} {state}", item.id)
        }
        GitHubItemKind::Branch => format!("branch {}", item.id),
        GitHubItemKind::Commit => format!("commit {}", item.id),
    });
    assert!(shown.on);
    assert_eq!(told.collect::<Vec<_>>().join(", "), expected);
}
