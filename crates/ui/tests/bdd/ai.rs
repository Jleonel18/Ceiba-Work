//! Steps of the tab «Asistente» (E14-1 to E14-4, E14-8).

use ceiba_ui::gateway::{AiTurn, GatewayError};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::ai::{AiKeyError, AiNotice, AiTab, IdeaCard, IdeaState};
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

fn ai(world: &UiWorld) -> &AiTab {
    page(world).ai()
}

fn idea<'a>(world: &'a UiWorld, title: &str) -> (usize, usize, &'a IdeaCard) {
    for (at, exchange) in ai(world).exchanges().iter().enumerate() {
        for (place, card) in exchange.ideas().iter().enumerate() {
            if card.idea().title == title {
                return (at, place, card);
            }
        }
    }
    panic!("no idea {title:?}");
}

#[given(expr = "que la clave de la IA de prueba es {string}")]
fn good_key(world: &mut UiWorld, key: String) {
    let mut keys = world.server.ai_keys.borrow_mut();
    keys.push(("claude".to_owned(), key));
}

#[given(expr = "que la clave de la IA de prueba en {string} es {string}")]
fn good_key_at(world: &mut UiWorld, provider: String, key: String) {
    world.server.ai_keys.borrow_mut().push((provider, key));
}

#[given(expr = "que la IA está conectada con el modelo {string}")]
fn is_connected(world: &mut UiWorld, model: String) {
    "claude".clone_into(&mut world.server.ai_provider.borrow_mut());
    *world.server.ai_model.borrow_mut() = Some(model);
}

#[given("que el servidor falla una vez al dar la IA")]
fn load_fails(world: &mut UiWorld) {
    world.server.fail_next(Call::Ai, GatewayError::Unreachable);
}

#[when(expr = "el servidor contesta {string} a la pregunta")]
fn answer_fails(world: &mut UiWorld, code: String) {
    world.server.fail_next(Call::AskAi, refusal(&code));
}

#[when("el servidor falla una vez al crear una tarea de la IA")]
fn create_fails(world: &mut UiWorld) {
    let lost = GatewayError::Unreachable;
    world.server.fail_next(Call::CreateIssue, lost);
}

#[when(expr = "el servidor contesta {string} al crear una tarea de la IA")]
fn create_refused(world: &mut UiWorld, code: String) {
    world.server.fail_next(Call::CreateIssue, refusal(&code));
}

#[when(expr = "escribe la pregunta {string} sin enviarla")]
async fn types_question(world: &mut UiWorld, question: String) {
    world.send(Msg::AiQuestionTyped(question)).await;
}

#[then("los ajustes de la IA están cerrados")]
fn settings_closed(world: &mut UiWorld) {
    assert!(!ai(world).is_configuring());
}

#[then(expr = "el proyecto {string} sigue en pantalla")]
fn still_open(world: &mut UiWorld, key: String) {
    assert_eq!(page(world).project().key, key);
}

#[when("otra persona desconecta la IA")]
fn someone_disconnects(world: &mut UiWorld) {
    *world.server.ai_model.borrow_mut() = None;
}

#[when(expr = "abre la dirección del asistente del proyecto {string}")]
async fn opens(world: &mut UiWorld, key: String) {
    let id = world.server.with_project(&key, |found| found.id.clone());
    world.go(Route::ProjectAi(id)).await;
}

#[when("pulsa la pestaña «Asistente»")]
async fn presses_tab(world: &mut UiWorld) {
    let id = page(world).project().id.clone();
    world.go(Route::ProjectAi(id)).await;
}

#[when("vuelve al tablero desde el asistente")]
async fn back_to_board(world: &mut UiWorld) {
    let id = page(world).project().id.clone();
    world.go(Route::Project(id)).await;
}

#[when(expr = "escribe la clave de la IA {string}")]
async fn types_key(world: &mut UiWorld, key: String) {
    world.send(Msg::AiKeyTyped(key)).await;
}

#[when(expr = "elige el proveedor de la IA {string}")]
async fn chooses_provider(world: &mut UiWorld, provider: String) {
    world.send(Msg::AiProviderChosen(provider)).await;
}

#[then(expr = "ve elegido el proveedor {string} con el modelo {string}")]
fn sees_provider(world: &mut UiWorld, provider: String, model: String) {
    let chosen = ai(world).chosen_provider().expect("a provider");
    assert_eq!(chosen.id, provider);
    assert_eq!(ai(world).chosen_model().expect("a model").name, model);
}

#[then(expr = "contesta el modelo {string}")]
fn answers_model(world: &mut UiWorld, name: String) {
    assert_eq!(ai(world).model().expect("a model").name, name);
}

#[then("puede dejar la clave de la IA en blanco")]
fn key_stays(world: &mut UiWorld) {
    assert!(ai(world).keeps_key());
}

#[then("tiene que escribir la clave de la IA")]
fn key_needed(world: &mut UiWorld) {
    assert!(!ai(world).keeps_key());
}

#[then("la clave de la IA no tiene error")]
fn no_key_error(world: &mut UiWorld) {
    assert_eq!(ai(world).key_error(), None);
}

#[when(expr = "elige el modelo de la IA {string}")]
async fn chooses(world: &mut UiWorld, model: String) {
    world.send(Msg::AiModelChosen(model)).await;
}

#[when("guarda la conexión de la IA")]
async fn saves(world: &mut UiWorld) {
    world.send(Msg::SaveAiPressed).await;
}

#[when("abre los ajustes de la IA")]
async fn configures(world: &mut UiWorld) {
    assert!(!ai(world).is_configuring());
    world.send(Msg::ConfigureAiPressed(true)).await;
    assert!(ai(world).is_configuring());
}

#[when("pulsa «Desconectar» en la IA y se arrepiente")]
async fn cancels(world: &mut UiWorld) {
    world.send(Msg::DisconnectAiPressed).await;
    assert!(ai(world).is_confirming());
    world.send(Msg::DisconnectAiCancelled).await;
    // Confirming nothing disconnects nothing.
    world.send(Msg::DisconnectAiConfirmed).await;
}

#[when("pulsa «Desconectar» en la IA y lo confirma")]
async fn disconnects(world: &mut UiWorld) {
    world.send(Msg::DisconnectAiPressed).await;
    world.send(Msg::DisconnectAiConfirmed).await;
}

#[when(expr = "pregunta a la IA {string}")]
async fn asks(world: &mut UiWorld, question: String) {
    world.send(Msg::AiQuestionTyped(question)).await;
    world.send(Msg::AskAiPressed).await;
}

#[when("vuelve a preguntar lo escrito")]
async fn asks_again(world: &mut UiWorld) {
    world.send(Msg::AskAiPressed).await;
}

#[when(expr = "pide a la IA desde la tarea {string}")]
async fn asks_from_issue(world: &mut UiWorld, question: String) {
    let msg = Msg::AskAiAbout(question);
    // Back returns to the issue, and not to before the project.
    assert!(msg.is_step());
    world.send(msg).await;
}

#[when("empieza otra conversación")]
async fn forgets(world: &mut UiWorld) {
    world.send(Msg::ForgetConversationPressed).await;
}

#[when(expr = "crea la idea {string}")]
async fn creates(world: &mut UiWorld, title: String) {
    let (exchange, place, _) = idea(world, &title);
    world.send(Msg::CreateIdeaPressed(exchange, place)).await;
}

#[then("no ve la pestaña «Asistente»")]
fn no_tab(world: &mut UiWorld) {
    assert!(!page(world).shows_ai());
}

#[then("ve la pestaña «Asistente»")]
fn has_tab(world: &mut UiWorld) {
    assert!(page(world).shows_ai());
}

#[then("está en la pestaña «Asistente»")]
fn on_tab(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::Ai);
    let project = page(world).project().id.clone();
    assert_eq!(*world.app().route(), Route::ProjectAi(project));
}

#[then("ve el tablero en lugar del asistente")]
fn board_instead(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::Board);
    let project = page(world).project().id.clone();
    assert_eq!(*world.app().route(), Route::Project(project));
}

#[then(expr = "ve el formulario para conectar la IA con el modelo {string}")]
fn sees_form(world: &mut UiWorld, model: String) {
    assert!(ai(world).is_configuring());
    assert_eq!(
        ai(world).chosen_model().map(|chosen| &chosen.id),
        Some(&model)
    );
    assert_eq!(ai(world).key(), "");
}

#[then("ve la conversación vacía")]
fn nothing_said(world: &mut UiWorld) {
    assert!(ai(world).is_connected());
    assert!(!ai(world).is_configuring());
    assert_eq!(ai(world).exchanges(), []);
    assert_eq!(ai(world).asking(), None);
}

#[then(expr = "ve el aviso de la IA {string}")]
fn sees_notice(world: &mut UiWorld, name: String) {
    let expected = match name.as_str() {
        "connected" => AiNotice::Connected,
        "disconnected" => AiNotice::Disconnected,
        "key" => AiNotice::KeyRefused,
        "no_credit" => AiNotice::NoCredit,
        "rate" => AiNotice::RateLimited,
        "declined" => AiNotice::Declined,
        "rejected" => AiNotice::Rejected,
        "answer_too_long" => AiNotice::AnswerTooLong,
        "preparing" => AiNotice::Preparing,
        "unavailable" => AiNotice::Unavailable,
        "too_long" => AiNotice::QuestionTooLong,
        other => panic!("unknown notice {other:?}"),
    };
    assert_eq!(ai(world).notice(), Some(&expected));
}

#[then(expr = "la IA queda conectada con el modelo {string}")]
fn connected_with(world: &mut UiWorld, model: String) {
    let loaded = ai(world).state().loaded().expect("the AI");
    assert_eq!(loaded.model.as_ref(), Some(&model));
    assert_eq!(*world.server.ai_model.borrow(), Some(model));
}

#[then("la IA sigue sin conectar")]
fn not_connected(world: &mut UiWorld) {
    assert!(!ai(world).is_connected());
    assert!(ai(world).is_configuring());
    assert_eq!(*world.server.ai_model.borrow(), None);
}

#[then("no se intenta conectar la IA")]
fn no_attempt(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ConnectAi), 0);
}

#[then("la clave escrita ya no está en el formulario")]
fn key_gone(world: &mut UiWorld) {
    assert_eq!(ai(world).key(), "");
}

#[then("ve que un admin tiene que conectar la IA")]
fn ask_an_admin(world: &mut UiWorld) {
    assert!(ai(world).is_on());
    assert!(!ai(world).is_connected());
    assert!(!ai(world).is_configuring());
}

#[then(expr = "ve en la clave de la IA el error {string}")]
fn sees_key_error(world: &mut UiWorld, error: String) {
    let expected = match error.as_str() {
        "missing" => AiKeyError::Missing,
        "refused" => AiKeyError::Refused,
        other => panic!("unknown error {other:?}"),
    };
    assert_eq!(ai(world).key_error(), Some(expected));
}

#[then("no se envía ninguna pregunta")]
fn not_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::AskAi), 0);
}

#[then(expr = "la IA ha contestado {string}")]
fn answered(world: &mut UiWorld, expected: String) {
    let texts = ai(world).exchanges().iter().map(|one| one.text());
    assert_eq!(texts.collect::<Vec<_>>().join(", "), expected);
    assert_eq!(ai(world).asking(), None);
}

#[then("la pregunta queda en blanco")]
fn question_empty(world: &mut UiWorld) {
    assert_eq!(ai(world).question(), "");
}

#[then(expr = "la pregunta escrita es {string}")]
fn question_is(world: &mut UiWorld, expected: String) {
    assert_eq!(ai(world).question(), expected);
}

#[then(expr = "la última pregunta llevaba {int} turnos")]
fn turns_sent(world: &mut UiWorld, expected: usize) {
    let turns = world.server.ai_turns.borrow();
    assert_eq!(turns.len(), expected);
    assert!(matches!(turns.last(), Some(AiTurn::Person(_))));
}

#[then("ve que no se pudo cargar el asistente")]
fn load_failed(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::Ai);
    assert_eq!(*ai(world).state(), Loadable::Failed);
}

#[then(expr = "ve las ideas {string} sin crear")]
fn sees_ideas(world: &mut UiWorld, expected: String) {
    let last = ai(world).exchanges().last().expect("an answer");
    let cards = last.ideas();
    assert!(
        cards
            .iter()
            .all(|card| *card.state() == IdeaState::Proposed)
    );
    let titles: Vec<_> = cards.iter().map(|card| &*card.idea().title).collect();
    assert_eq!(titles.join(", "), expected);
}

#[then(expr = "la idea {string} es ya la tarea {string}")]
fn is_issue(world: &mut UiWorld, title: String, key: String) {
    let (_, _, card) = idea(world, &title);
    assert_eq!(*card.state(), IdeaState::Created(key));
}

#[then(expr = "la idea {string} dice que no se pudo crear")]
fn idea_failed(world: &mut UiWorld, title: String) {
    let (_, _, card) = idea(world, &title);
    assert!(matches!(card.state(), IdeaState::Failed(_)));
}

#[then(expr = "el proyecto {string} sigue con {int} tareas en el servidor")]
fn issues_there(world: &mut UiWorld, key: String, expected: usize) {
    let count = world.server.with_project(&key, |found| found.issues.len());
    assert_eq!(count, expected);
}

#[then(expr = "el tablero ya tiene la tarea {string}")]
fn on_board(world: &mut UiWorld, key: String) {
    let issues = page(world).board().issues();
    assert!(issues.iter().any(|issue| issue.key == key));
}
