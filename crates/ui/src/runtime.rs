//! Carries out the commands of the screens.

use crate::app::{Command, Msg};
use crate::gateway::Gateway;
use crate::storage::Storage;

/// Runs one command and answers the message that reports its outcome, if
/// it has one (remembering a project answers nothing).
pub async fn perform<G: Gateway, S: Storage>(
    gateway: &G,
    storage: &S,
    command: Command,
) -> Option<Msg> {
    let msg = match command {
        Command::LogIn {
            ticket,
            username,
            password,
        } => Msg::LoggedIn(ticket, gateway.log_in(&username, &password).await),
        Command::LoadMe => Msg::MeLoaded(gateway.me().await),
        Command::LoadLastOpened {
            username,
            organization,
        } => Msg::LastOpenedLoaded(storage.last_opened(&username, &organization)),
        Command::RememberLastOpened {
            username,
            organization,
            project,
        } => {
            storage.remember_last_opened(&username, &organization, &project);
            return None;
        }
        Command::RememberLanguage(language) => {
            storage.remember_language(language);
            return None;
        }
        Command::ListProjects(ticket, organization) => {
            Msg::ProjectsLoaded(ticket, gateway.list_projects(&organization).await)
        }
        Command::OpenProject(ticket, organization, project) => {
            Msg::ProjectOpened(ticket, gateway.open_project(&organization, &project).await)
        }
        Command::CreateProject(ticket, organization, project) => Msg::Created(
            ticket,
            gateway.create_project(&organization, &project).await,
        ),
        Command::JoinProject(ticket, organization, code) => {
            Msg::Joined(ticket, gateway.join_project(&organization, &code).await)
        }
    };
    Some(msg)
}
