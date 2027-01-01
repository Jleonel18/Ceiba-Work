//! Carries out the commands of the screens.

use crate::app::{Command, Msg};
use crate::clipboard::Clipboard;
use crate::gateway::{AccountId, Gateway, GatewayError, OrganizationId, ProjectId, ProjectRole};
use crate::screens::administration::NamedProject;
use crate::storage::Storage;

/// Runs one command and answers the message that reports its outcome, if
/// it has one (remembering something answers nothing).
pub async fn perform<G: Gateway, S: Storage, C: Clipboard>(
    gateway: &G,
    storage: &S,
    clipboard: &C,
    command: Command,
) -> Option<Msg> {
    let msg = match command {
        Command::LoadServer => Msg::ServerLoaded(gateway.server().await),
        Command::Found(ticket, organization) => {
            Msg::Founded(ticket, gateway.found_organization(&organization).await)
        }
        Command::OpenWorkspace(ticket, workspace) => {
            Msg::WorkspaceOpened(ticket, gateway.open_workspace(&workspace).await)
        }
        Command::LoadCatalogue(ticket) => {
            Msg::CatalogueLoaded(ticket, gateway.plugin_catalogue().await)
        }
        Command::LoadPlugins(ticket, organization) => {
            let answer = match gateway.plugin_catalogue().await {
                Ok(catalogue) => gateway
                    .organization_plugins(&organization)
                    .await
                    .map(|plugins| (catalogue, plugins)),
                Err(error) => Err(error),
            };
            Msg::PluginsLoaded(ticket, answer)
        }
        Command::SavePlugins(ticket, organization, choice) => {
            Msg::PluginsSaved(ticket, gateway.choose_plugins(&organization, &choice).await)
        }
        Command::DownloadPlugin(ticket, organization, plugin) => Msg::PluginDownloaded(
            ticket,
            gateway.download_plugin(&organization, &plugin).await,
        ),
        Command::LoadKeptPlugins(ticket, organization) => {
            Msg::KeptPluginsLoaded(ticket, gateway.organization_plugins(&organization).await)
        }
        Command::ErasePluginData(ticket, organization, plugin) => Msg::PluginDataErased(
            ticket,
            gateway.erase_plugin_data(&organization, &plugin).await,
        ),
        Command::LoadBell(ticket, organization) => {
            Msg::BellLoaded(ticket, gateway.notifications(&organization).await)
        }
        Command::LoadUnread(ticket) => {
            Msg::UnreadLoaded(ticket, gateway.unread_notifications().await)
        }
        Command::MarkNotificationsRead(ticket, organization, ids) => Msg::NotificationsRead(
            ticket,
            gateway.mark_notifications_read(&organization, &ids).await,
        ),
        Command::Register(ticket, account) => {
            Msg::Registered(ticket, gateway.register(&account).await)
        }
        Command::CompletePasswordReset {
            ticket,
            code,
            password,
        } => Msg::PasswordReset(
            ticket,
            gateway.complete_password_reset(&code, &password).await,
        ),
        Command::LogIn {
            ticket,
            username,
            password,
            device,
            reactivates,
        } => {
            let device = device.as_deref();
            Msg::LoggedIn(
                ticket,
                if reactivates {
                    gateway
                        .reactivate_account(&username, &password, device)
                        .await
                } else {
                    gateway.log_in(&username, &password, device).await
                },
            )
        }
        Command::LogOut(ticket) => Msg::LoggedOut(ticket, gateway.log_out().await),
        Command::LoadMe(ticket) => {
            let answer = gateway.me().await;
            let last = answer.as_ref().ok();
            let last = last.and_then(|me| storage.last_organization(&me.account_id));
            Msg::MeLoaded(ticket, answer, last)
        }
        Command::RefreshMe(ticket) => Msg::MeRefreshed(ticket, gateway.me().await),
        Command::FindProject(ticket, organizations, project) => {
            Msg::ProjectFound(ticket, find_project(gateway, organizations, &project).await)
        }
        Command::RememberOrganization {
            account,
            organization,
        } => {
            storage.remember_organization(&account, &organization);
            return None;
        }
        Command::LoadSessions(ticket) => Msg::SessionsLoaded(ticket, gateway.list_sessions().await),
        Command::CloseSession(ticket, session) => {
            Msg::SessionClosed(ticket, gateway.close_session(&session).await)
        }
        Command::LoadEmails(ticket, organization) => {
            Msg::EmailsLoaded(ticket, gateway.email_settings(&organization).await)
        }
        Command::SaveEmails {
            ticket,
            organization,
            wanted,
            language,
        } => Msg::EmailsSaved(
            ticket,
            gateway.choose_emails(&organization, wanted, language).await,
        ),
        Command::LoadAccessTokens(ticket, organization) => {
            Msg::AccessTokensLoaded(ticket, gateway.access_tokens(&organization).await)
        }
        Command::CreateAccessToken {
            ticket,
            organization,
            name,
            access,
        } => Msg::AccessTokenCreated(
            ticket,
            gateway
                .create_access_token(&organization, &name, access)
                .await,
        ),
        Command::RevokeAccessToken(ticket, organization, token) => Msg::AccessTokenRevoked(
            ticket,
            gateway.revoke_access_token(&organization, &token).await,
        ),
        Command::ChangePassword {
            ticket,
            current,
            new,
        } => Msg::PasswordSaved(ticket, gateway.change_password(&current, &new).await),
        Command::DeactivateAccount { ticket, password } => {
            Msg::AccountDeactivated(ticket, gateway.deactivate_account(&password).await)
        }
        Command::LoadMembers(ticket, organization) => {
            Msg::MembersLoaded(ticket, gateway.list_members(&organization).await)
        }
        Command::LoadTeamCode(ticket, organization) => {
            Msg::TeamCodeLoaded(ticket, gateway.team_code(&organization).await)
        }
        Command::RenameOrganization {
            ticket,
            organization,
            name,
            seen,
        } => {
            let answer = gateway.rename_organization(&organization, &name, &seen);
            Msg::OrganizationRenamed(ticket, answer.await)
        }
        Command::LoadSoleAdminProjects(ticket, organization, account) => {
            let answer = sole_admin_projects(gateway, &organization, &account).await;
            Msg::SoleAdminProjectsLoaded(ticket, answer)
        }
        Command::LeaveOrganization(ticket, organization) => {
            let answer = gateway.leave_organization(&organization).await;
            Msg::OrganizationLeft(ticket, organization, answer)
        }
        Command::RegenerateTeamCode(ticket, organization) => {
            Msg::TeamCodeRegenerated(ticket, gateway.regenerate_team_code(&organization).await)
        }
        Command::IssueResetCode(ticket, organization, username) => Msg::ResetCodeIssued(
            ticket,
            gateway.issue_reset_code(&organization, &username).await,
        ),
        Command::Expel(ticket, organization, username) => {
            Msg::Expelled(ticket, gateway.expel(&organization, &username).await)
        }
        Command::Readmit(ticket, organization, username) => {
            Msg::Readmitted(ticket, gateway.readmit(&organization, &username).await)
        }
        Command::ChangeOrganizationRole(ticket, organization, username, role) => {
            Msg::OrganizationRoleChanged(
                ticket,
                gateway
                    .change_organization_role(&organization, &username, role)
                    .await,
            )
        }
        Command::LoadOrganizationProjects(ticket, organization) => Msg::OrganizationProjectsLoaded(
            ticket,
            gateway.organization_projects(&organization).await,
        ),
        Command::AdministerProject(ticket, organization, project) => Msg::ProjectAdministered(
            ticket,
            gateway.administer_project(&organization, &project).await,
        ),
        Command::LoadOwnershipTransfer(ticket, organization) => {
            Msg::OwnershipTransferLoaded(ticket, gateway.ownership_transfer(&organization).await)
        }
        Command::OfferOwnership(ticket, organization, username) => Msg::OwnershipAnswered(
            ticket,
            gateway.offer_ownership(&organization, &username).await,
        ),
        Command::CancelOwnershipTransfer(ticket, organization, transfer) => Msg::OwnershipAnswered(
            ticket,
            gateway
                .cancel_ownership_transfer(&organization, &transfer)
                .await,
        ),
        Command::AcceptOwnership(ticket, organization, transfer) => Msg::OwnershipAnswered(
            ticket,
            gateway.accept_ownership(&organization, &transfer).await,
        ),
        Command::RejectOwnership(ticket, organization, transfer) => Msg::OwnershipAnswered(
            ticket,
            gateway.reject_ownership(&organization, &transfer).await,
        ),
        Command::Copy(target, text) => {
            let copied = clipboard.copy(&text).await;
            Msg::Copied(target, text, copied)
        }
        Command::LoadProjectMembers(ticket, organization, project) => {
            // The API gives accounts; the organization gives their names.
            let answer = match gateway.list_project_members(&organization, &project).await {
                Ok(memberships) => gateway
                    .list_members(&organization)
                    .await
                    .map(|people| (memberships, people)),
                Err(error) => Err(error),
            };
            Msg::ProjectMembersLoaded(ticket, answer)
        }
        Command::LoadProjectCode(ticket, organization, project) => {
            Msg::ProjectCodeLoaded(ticket, gateway.project_code(&organization, &project).await)
        }
        Command::RegenerateProjectCode(ticket, organization, project) => {
            Msg::ProjectCodeRegenerated(
                ticket,
                gateway
                    .regenerate_project_code(&organization, &project)
                    .await,
            )
        }
        Command::EditProject(ticket, organization, project, edit) => Msg::ProjectEdited(
            ticket,
            gateway.edit_project(&organization, &project, &edit).await,
        ),
        Command::ChangeProjectRules(ticket, organization, project, rules, revision) => {
            Msg::ProjectEdited(
                ticket,
                gateway
                    .change_project_rules(&organization, &project, rules, revision)
                    .await,
            )
        }
        Command::DeleteProject(ticket, organization, project) => Msg::ProjectDeleted(
            ticket,
            gateway.delete_project(&organization, &project).await,
        ),
        Command::AddProjectMember(ticket, organization, project, member) => Msg::MemberAdded(
            ticket,
            gateway
                .add_project_member(&organization, &project, &member)
                .await,
        ),
        Command::ChangeProjectRole(ticket, organization, project, member) => Msg::RoleSaved(
            ticket,
            gateway
                .change_project_role(&organization, &project, &member)
                .await,
        ),
        Command::RemoveProjectMember(ticket, organization, project, account) => Msg::MemberRemoved(
            ticket,
            gateway
                .remove_project_member(&organization, &project, &account)
                .await,
        ),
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
        Command::FoundAnother(ticket, name) => {
            Msg::FoundedAnother(ticket, gateway.found_another(&name).await)
        }
        Command::JoinOrganization(ticket, code) => {
            Msg::JoinedOrganization(ticket, gateway.join_organization(&code).await)
        }
        Command::Search(ticket, organization, project, query, language) => Msg::Searched(
            ticket,
            gateway
                .search(&organization, &project, &query, language)
                .await,
        ),
        Command::LoadFilters(ticket, organization, project, language) => Msg::FiltersLoaded(
            ticket,
            gateway.filters(&organization, &project, language).await,
        ),
        Command::SaveFilter(ticket, organization, project, draft, language) => Msg::FilterSaved(
            ticket,
            gateway
                .save_filter(&organization, &project, &draft, language)
                .await,
        ),
        Command::EditFilter(ticket, organization, project, filter, revision, draft, language) => {
            Msg::FilterSaved(
                ticket,
                gateway
                    .edit_filter(&organization, &project, &filter, revision, &draft, language)
                    .await,
            )
        }
        Command::DeleteFilter(ticket, organization, project, filter) => Msg::FilterDeleted(
            ticket,
            gateway
                .delete_filter(&organization, &project, &filter)
                .await,
        ),
        Command::LoadVersions(ticket, organization, project) => {
            Msg::VersionsLoaded(ticket, gateway.list_versions(&organization, &project).await)
        }
        Command::CreateVersion(ticket, organization, project, draft) => Msg::VersionSaved(
            ticket,
            gateway
                .create_version(&organization, &project, &draft)
                .await,
        ),
        Command::EditVersion(ticket, organization, project, version, revision, draft) => {
            Msg::VersionSaved(
                ticket,
                gateway
                    .edit_version(&organization, &project, &version, revision, &draft)
                    .await,
            )
        }
        Command::ReleaseVersion(ticket, organization, project, version, revision, move_to) => {
            Msg::VersionReleased(
                ticket,
                gateway
                    .release_version(
                        &organization,
                        &project,
                        &version,
                        revision,
                        move_to.as_deref(),
                    )
                    .await,
            )
        }
        Command::LoadSprints(ticket, organization, project) => {
            Msg::SprintsLoaded(ticket, gateway.list_sprints(&organization, &project).await)
        }
        Command::CreateSprint(ticket, organization, project, sprint) => Msg::SprintCreated(
            ticket,
            gateway
                .create_sprint(&organization, &project, &sprint)
                .await,
        ),
        Command::EditSprint(ticket, organization, project, sprint, edit) => Msg::SprintEdited(
            ticket,
            gateway
                .edit_sprint(&organization, &project, &sprint, &edit)
                .await,
        ),
        Command::StartSprint(ticket, organization, project, sprint, revision) => {
            Msg::SprintStarted(
                ticket,
                gateway
                    .start_sprint(&organization, &project, &sprint, revision)
                    .await,
            )
        }
        Command::CloseSprint(ticket, organization, project, sprint, revision, move_to) => {
            Msg::SprintClosed(
                ticket,
                gateway
                    .close_sprint(
                        &organization,
                        &project,
                        &sprint,
                        revision,
                        move_to.as_deref(),
                    )
                    .await,
            )
        }
        Command::LoadIssues(ticket, organization, project) => {
            Msg::IssuesLoaded(ticket, gateway.list_issues(&organization, &project).await)
        }
        Command::CreateIssue(ticket, organization, project, issue) => Msg::IssueCreated(
            ticket,
            gateway.create_issue(&organization, &project, &issue).await,
        ),
        Command::EditIssue(ticket, organization, project, issue, edit) => Msg::IssueEdited(
            ticket,
            gateway
                .edit_issue(&organization, &project, &issue, &edit)
                .await,
        ),
        Command::MoveIssue(ticket, organization, project, issue, from, to, placement, seen) => {
            Msg::IssueMoved(
                ticket,
                gateway
                    .move_issue(
                        &organization,
                        &project,
                        &issue,
                        &from,
                        &to,
                        &placement,
                        seen.as_ref(),
                    )
                    .await,
            )
        }
        Command::RankIssue(ticket, organization, project, issue, placement, sprint) => {
            let sprint = sprint.as_ref().map(Option::as_deref);
            Msg::IssueMoved(
                ticket,
                gateway
                    .rank_issue(&organization, &project, &issue, &placement, sprint)
                    .await,
            )
        }
        Command::DeleteIssue(ticket, organization, project, issue, subtasks) => Msg::IssueDeleted(
            ticket,
            gateway
                .delete_issue(&organization, &project, &issue, subtasks)
                .await,
        ),
        Command::ChangeIssues(ticket, organization, project, issues, change) => Msg::BulkChanged(
            ticket,
            gateway
                .change_issues(&organization, &project, &issues, &change)
                .await,
        ),
        Command::ExportIssues(ticket, organization, project, query, language, separator) => {
            Msg::Exported(
                ticket,
                gateway
                    .export_issues(&organization, &project, &query, language, separator)
                    .await,
            )
        }
        Command::PreviewImport(ticket, organization, project, content, create_statuses) => {
            Msg::ImportLooked(
                ticket,
                gateway
                    .preview_import(&organization, &project, &content, create_statuses)
                    .await,
            )
        }
        Command::ImportIssues(ticket, organization, project, content, create_statuses) => {
            Msg::Imported(
                ticket,
                gateway
                    .import_issues(&organization, &project, &content, create_statuses)
                    .await,
            )
        }
        // Saving a file is the shell's (`Command::SaveExport`).
        Command::SaveExport { .. } => return None,
        Command::DeleteIssues(ticket, organization, project, issues) => Msg::BulkDeleted(
            ticket,
            gateway
                .delete_issues(&organization, &project, &issues)
                .await,
        ),
        Command::LoadIssueComments(ticket, organization, project, issue) => {
            Msg::IssueCommentsLoaded(
                ticket,
                gateway.list_comments(&organization, &project, &issue).await,
            )
        }
        Command::AddIssueComment(ticket, organization, project, issue, body) => {
            Msg::IssueCommentAdded(
                ticket,
                gateway
                    .add_comment(&organization, &project, &issue, &body)
                    .await,
            )
        }
        Command::LoadAttachments(ticket, organization, project, issue) => Msg::AttachmentsLoaded(
            ticket,
            gateway
                .list_attachments(&organization, &project, &issue)
                .await,
        ),
        Command::AttachFile {
            ticket,
            organization,
            project,
            issue,
            name,
            content,
        } => Msg::FileAttached(
            ticket,
            gateway
                .attach_file(&organization, &project, &issue, &name, &content)
                .await,
        ),
        Command::RemoveAttachment(ticket, organization, project, issue, attachment) => {
            Msg::AttachmentRemoved(
                ticket,
                gateway
                    .remove_attachment(&organization, &project, &issue, &attachment)
                    .await,
            )
        }
        Command::LoadGitHub(ticket, organization, project) => Msg::GitHubLoaded(
            ticket,
            gateway.project_github(&organization, &project).await,
        ),
        Command::ConnectRepository {
            ticket,
            organization,
            project,
            name,
            token,
        } => Msg::RepositoryConnected(
            ticket,
            gateway
                .connect_repository(&organization, &project, &name, &token)
                .await,
        ),
        Command::DisconnectRepository(ticket, organization, project, id) => {
            Msg::RepositoryDisconnected(
                ticket,
                gateway
                    .disconnect_repository(&organization, &project, &id)
                    .await,
            )
        }
        Command::SyncRepository(ticket, organization, project, id) => Msg::RepositorySynced(
            ticket,
            gateway.sync_repository(&organization, &project, &id).await,
        ),
        Command::LoadIssueGitHub(ticket, organization, project, issue) => Msg::IssueGitHubLoaded(
            ticket,
            gateway.issue_github(&organization, &project, &issue).await,
        ),
        Command::LoadProjectPlugins(ticket, organization, project) => Msg::ProjectPluginsLoaded(
            ticket,
            gateway.project_plugins(&organization, &project).await,
        ),
        Command::TurnProjectPlugin(ticket, organization, project, plugin, on) => {
            Msg::ProjectPluginTurned(
                ticket,
                gateway
                    .turn_project_plugin(&organization, &project, &plugin, on)
                    .await,
            )
        }
        Command::LoadAi(ticket, organization, project) => {
            Msg::AiLoaded(ticket, gateway.ai(&organization, &project).await)
        }
        Command::ConnectAi {
            ticket,
            organization,
            provider,
            key,
            model,
        } => Msg::AiConnected(
            ticket,
            gateway
                .connect_ai(&organization, &provider, key.as_deref(), &model)
                .await,
        ),
        Command::DisconnectAi(ticket, organization) => {
            Msg::AiDisconnected(ticket, gateway.disconnect_ai(&organization).await)
        }
        Command::AskAi(ticket, organization, project, turns) => Msg::AiAnswered(
            ticket,
            gateway.ask_ai(&organization, &project, &turns).await,
        ),
        Command::CreateIdea(ticket, organization, project, issue) => {
            let answer = gateway.create_issue(&organization, &project, &issue).await;
            Msg::IdeaCreated(ticket, project, answer)
        }
        Command::LoadIssueWatchers(ticket, organization, project, issue) => {
            Msg::IssueWatchersLoaded(
                ticket,
                gateway.list_watchers(&organization, &project, &issue).await,
            )
        }
        Command::WatchIssue(ticket, organization, project, issue) => Msg::IssueWatchSaved(
            ticket,
            gateway.watch_issue(&organization, &project, &issue).await,
        ),
        Command::UnwatchIssue(ticket, organization, project, issue) => Msg::IssueWatchSaved(
            ticket,
            gateway.unwatch_issue(&organization, &project, &issue).await,
        ),
        Command::LoadReports(ticket, organization, project, sprint) => Msg::ReportsLoaded(
            ticket,
            gateway
                .project_reports(&organization, &project, sprint.as_deref())
                .await,
        ),
        Command::LoadActivity(ticket, organization, project, after) => Msg::ActivityLoaded(
            ticket,
            gateway
                .project_activity(&organization, &project, after.as_deref())
                .await,
        ),
        Command::LoadIssueHistory(ticket, organization, project, issue, after) => {
            Msg::IssueHistoryLoaded(
                ticket,
                gateway
                    .issue_history(&organization, &project, &issue, after.as_deref())
                    .await,
            )
        }
        Command::LoadWorkflow(ticket, organization, project) => {
            Msg::WorkflowLoaded(ticket, gateway.workflow(&organization, &project).await)
        }
        Command::ChangeWorkflow(ticket, organization, project, change) => Msg::WorkflowChanged(
            ticket,
            gateway
                .change_workflow(&organization, &project, &change)
                .await,
        ),
        // A wait is the shell's: it sends `Msg::Waited` once the time has
        // passed (`Command::Wait`).
        Command::Wait(..) => return None,
    };
    Some(msg)
}

/// The first of `organizations` where the person can open `project`. If none
/// has it but one could not be asked, that is the answer: it may be there.
/// The projects of the organization where `account` is the only admin who can
/// act now: those the owner takes if they leave (E18-9). Someone who
/// deactivated their account is an admin who cannot (E1-10).
async fn sole_admin_projects<G: Gateway>(
    gateway: &G,
    organization: &OrganizationId,
    account: &AccountId,
) -> Result<Vec<NamedProject>, GatewayError> {
    let mut administered = gateway.list_projects(organization).await?;
    administered.retain(|project| project.role == ProjectRole::Admin);
    if administered.is_empty() {
        return Ok(Vec::new());
    }
    let people = gateway.list_members(organization).await?;
    let can_act = |id: &AccountId| {
        people
            .iter()
            .any(|person| person.account_id == *id && person.active && person.is_present())
    };
    let mut alone = Vec::new();
    for project in administered {
        let members = gateway
            .list_project_members(organization, &project.id)
            .await?;
        let another = members.iter().any(|member| {
            member.role == ProjectRole::Admin
                && member.account_id != *account
                && can_act(&member.account_id)
        });
        if !another {
            alone.push(NamedProject {
                id: project.id,
                key: project.key,
                name: project.name,
            });
        }
    }
    Ok(alone)
}

async fn find_project<G: Gateway>(
    gateway: &G,
    organizations: Vec<OrganizationId>,
    project: &ProjectId,
) -> Result<Option<OrganizationId>, GatewayError> {
    let mut failure = None;
    for organization in organizations {
        match gateway.open_project(&organization, project).await {
            Ok(_) => return Ok(Some(organization)),
            Err(error) => match error.code() {
                // Not there, or no longer theirs to look into.
                Some("project_not_found" | "not_allowed") => {}
                Some("invalid_session") => return Err(error),
                _ => failure = Some(error),
            },
        }
    }
    failure.map_or(Ok(None), Err)
}
