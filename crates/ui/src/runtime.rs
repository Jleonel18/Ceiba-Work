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
        Command::LogIn { username, password } => {
            Msg::LoggedIn(gateway.log_in(&username, &password).await)
        }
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
        Command::ListProjects(organization) => {
            Msg::ProjectsLoaded(gateway.list_projects(&organization).await)
        }
        Command::OpenProject(organization, project) => {
            let answer = gateway.open_project(&organization, &project).await;
            Msg::ProjectOpened(project, answer)
        }
        Command::CreateProject(organization, project) => {
            Msg::Created(gateway.create_project(&organization, &project).await)
        }
        Command::JoinProject(organization, code) => {
            Msg::Joined(gateway.join_project(&organization, &code).await)
        }
    };
    Some(msg)
}
