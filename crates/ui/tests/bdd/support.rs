//! Test doubles: a fake system behind the `Gateway` port and the browser
//! storage in memory.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};

use ceiba_ui::gateway::{
    Gateway, GatewayError, Me, MyOrganization, NewProject, OpenedProject, OrganizationId,
    ProjectId, ProjectRole, ProjectSummary,
};
use ceiba_ui::{Language, Storage};

/// The password every account of the scenarios has unless one is given.
pub const DEFAULT_PASSWORD: &str = "correcta-larga-1";

/// A call of the gateway, to count and to fail on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Call {
    LogIn,
    Me,
    ListProjects,
    OpenProject,
    CreateProject,
    JoinProject,
}

#[derive(Debug, Clone)]
pub struct FakeAccount {
    pub password: String,
    /// Organization name → expelled.
    pub organizations: BTreeMap<String, bool>,
}

#[derive(Debug, Clone)]
pub struct FakeProject {
    pub id: ProjectId,
    pub organization: String,
    pub key: String,
    pub name: String,
    pub code: Option<String>,
    pub members: HashMap<String, ProjectRole>,
    /// Removed by an admin: the code does not let them back in (D33).
    pub removed: HashSet<String>,
}

/// The system as the API shows it, kept in memory. It answers the stable
/// error codes of the API (D27, D30); the rules of the domain it does not
/// repeat are tried with [`FakeServer::fail_next`].
#[derive(Debug, Default)]
pub struct FakeServer {
    pub organizations: RefCell<BTreeMap<String, OrganizationId>>,
    pub accounts: RefCell<BTreeMap<String, FakeAccount>>,
    pub projects: RefCell<Vec<FakeProject>>,
    /// The account of this browser's session, if it has one.
    pub session: RefCell<Option<String>>,
    pub calls: RefCell<Vec<Call>>,
    pub failures: RefCell<HashMap<Call, GatewayError>>,
    next_id: Cell<u32>,
}

impl FakeServer {
    pub fn new_id(&self) -> String {
        let id = self.next_id.get() + 1;
        self.next_id.set(id);
        format!("0190f000-0000-7000-8000-{id:012}")
    }

    pub fn add_organization(&self, name: &str) {
        let id = OrganizationId(self.new_id());
        self.organizations.borrow_mut().insert(name.to_owned(), id);
    }

    pub fn add_account(&self, username: &str, organization: &str, password: &str) {
        let mut accounts = self.accounts.borrow_mut();
        let account = accounts
            .entry(username.to_owned())
            .or_insert_with(|| FakeAccount {
                password: password.to_owned(),
                organizations: BTreeMap::new(),
            });
        account.password = password.to_owned();
        account.organizations.insert(organization.to_owned(), false);
    }

    pub fn add_project(&self, organization: &str, key: &str, name: &str) -> ProjectId {
        let id = ProjectId(self.new_id());
        self.projects.borrow_mut().push(FakeProject {
            id: id.clone(),
            organization: organization.to_owned(),
            key: key.to_owned(),
            name: name.to_owned(),
            code: None,
            members: HashMap::new(),
            removed: HashSet::new(),
        });
        id
    }

    /// The project with `key`, for the steps: their keys never repeat
    /// across organizations, and two that did would be a mistake there.
    pub fn with_project<R>(&self, key: &str, change: impl FnOnce(&mut FakeProject) -> R) -> R {
        let mut projects = self.projects.borrow_mut();
        let mut found = projects.iter_mut().filter(|project| project.key == key);
        let project = found
            .next()
            .unwrap_or_else(|| panic!("no project with key {key:?}"));
        assert!(found.next().is_none(), "two projects with key {key:?}");
        change(project)
    }

    pub fn with_project_id<R>(
        &self,
        id: &ProjectId,
        change: impl FnOnce(&mut FakeProject) -> R,
    ) -> R {
        let mut projects = self.projects.borrow_mut();
        let project = projects
            .iter_mut()
            .find(|project| project.id == *id)
            .unwrap_or_else(|| panic!("no project with id {id:?}"));
        change(project)
    }

    /// The next call of this kind fails with `error`, once.
    pub fn fail_next(&self, call: Call, error: GatewayError) {
        self.failures.borrow_mut().insert(call, error);
    }

    pub fn count(&self, call: Call) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|made| **made == call)
            .count()
    }

    fn enter(&self, call: Call) -> Result<(), GatewayError> {
        self.calls.borrow_mut().push(call);
        match self.failures.borrow_mut().remove(&call) {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn code(code: &str) -> GatewayError {
        GatewayError::Code(code.to_owned())
    }

    /// The account of the session, or `invalid_session`.
    fn signed_in(&self) -> Result<String, GatewayError> {
        self.session
            .borrow()
            .clone()
            .ok_or_else(|| Self::code("invalid_session"))
    }

    /// The name of the organization `id`, if the account works in it; one
    /// it does not belong to answers as a foreign one (D27).
    fn organization_of(&self, username: &str, id: &OrganizationId) -> Result<String, GatewayError> {
        let name = self
            .organizations
            .borrow()
            .iter()
            .find(|(_, known)| *known == id)
            .map(|(name, _)| name.clone())
            .ok_or_else(|| Self::code("not_allowed"))?;
        let accounts = self.accounts.borrow();
        let expelled = accounts
            .get(username)
            .and_then(|account| account.organizations.get(&name))
            .copied();
        match expelled {
            Some(false) => Ok(name),
            _ => Err(Self::code("not_allowed")),
        }
    }

    fn opened(project: &FakeProject, role: ProjectRole) -> OpenedProject {
        OpenedProject {
            id: project.id.clone(),
            key: project.key.clone(),
            name: project.name.clone(),
            role,
        }
    }
}

/// Codes are compared as the server does: upper case, without dashes.
fn normalized_code(code: &str) -> String {
    code.chars()
        .filter(|character| *character != '-')
        .flat_map(char::to_uppercase)
        .collect()
}

impl Gateway for FakeServer {
    async fn log_in(&self, username: &str, password: &str) -> Result<(), GatewayError> {
        self.enter(Call::LogIn)?;
        let matches = self
            .accounts
            .borrow()
            .get(username)
            .is_some_and(|account| account.password == password);
        if !matches {
            return Err(Self::code("invalid_credentials"));
        }
        *self.session.borrow_mut() = Some(username.to_owned());
        Ok(())
    }

    async fn me(&self) -> Result<Me, GatewayError> {
        self.enter(Call::Me)?;
        let username = self.signed_in()?;
        let accounts = self.accounts.borrow();
        let organizations = self.organizations.borrow();
        let account = accounts
            .get(&username)
            .ok_or_else(|| Self::code("invalid_session"))?;
        Ok(Me {
            username: username.clone(),
            organizations: account
                .organizations
                .iter()
                .map(|(name, expelled)| MyOrganization {
                    id: organizations[name].clone(),
                    name: name.clone(),
                    expelled: *expelled,
                })
                .collect(),
        })
    }

    async fn list_projects(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<ProjectSummary>, GatewayError> {
        self.enter(Call::ListProjects)?;
        let username = self.signed_in()?;
        let name = self.organization_of(&username, organization)?;
        let mut projects: Vec<ProjectSummary> = self
            .projects
            .borrow()
            .iter()
            .filter(|project| project.organization == name)
            .filter_map(|project| {
                project.members.get(&username).map(|role| ProjectSummary {
                    id: project.id.clone(),
                    key: project.key.clone(),
                    name: project.name.clone(),
                    role: *role,
                })
            })
            .collect();
        projects.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(projects)
    }

    async fn open_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<OpenedProject, GatewayError> {
        self.enter(Call::OpenProject)?;
        let username = self.signed_in()?;
        let name = self.organization_of(&username, organization)?;
        self.projects
            .borrow()
            .iter()
            .find(|candidate| candidate.id == *project && candidate.organization == name)
            .and_then(|found| {
                found
                    .members
                    .get(&username)
                    .map(|role| Self::opened(found, *role))
            })
            .ok_or_else(|| Self::code("project_not_found"))
    }

    async fn create_project(
        &self,
        organization: &OrganizationId,
        project: &NewProject,
    ) -> Result<ProjectId, GatewayError> {
        self.enter(Call::CreateProject)?;
        let username = self.signed_in()?;
        let name = self.organization_of(&username, organization)?;
        let key = project.key.trim().to_uppercase();
        let taken = self
            .projects
            .borrow()
            .iter()
            .any(|existing| existing.organization == name && existing.key == key);
        if taken {
            return Err(Self::code("project_key_taken"));
        }
        let id = self.add_project(&name, &key, project.name.trim());
        self.with_project_id(&id, |created| {
            created.members.insert(username, ProjectRole::Admin);
        });
        Ok(id)
    }

    async fn join_project(
        &self,
        organization: &OrganizationId,
        code: &str,
    ) -> Result<OpenedProject, GatewayError> {
        self.enter(Call::JoinProject)?;
        let username = self.signed_in()?;
        let name = self.organization_of(&username, organization)?;
        let wanted = normalized_code(code);
        let mut projects = self.projects.borrow_mut();
        let project = projects
            .iter_mut()
            .find(|project| {
                project.organization == name
                    && project.code.as_deref().map(normalized_code) == Some(wanted.clone())
            })
            .ok_or_else(|| Self::code("invalid_project_code"))?;
        if project.members.contains_key(&username) {
            return Err(Self::code("already_project_member"));
        }
        if project.removed.contains(&username) {
            return Err(Self::code("removed_from_project"));
        }
        project.members.insert(username, ProjectRole::Member);
        Ok(Self::opened(project, ProjectRole::Member))
    }
}

/// The browser storage, in memory.
#[derive(Debug, Default)]
pub struct MemoryStorage {
    pub last_opened: RefCell<HashMap<(String, OrganizationId), ProjectId>>,
    pub language: Cell<Option<Language>>,
    /// A private window or blocked site data: reads find nothing and
    /// writes are lost.
    pub broken: Cell<bool>,
}

impl Storage for MemoryStorage {
    fn last_opened(&self, username: &str, organization: &OrganizationId) -> Option<ProjectId> {
        if self.broken.get() {
            return None;
        }
        self.last_opened
            .borrow()
            .get(&(username.to_owned(), organization.clone()))
            .cloned()
    }

    fn remember_last_opened(
        &self,
        username: &str,
        organization: &OrganizationId,
        project: &ProjectId,
    ) {
        if self.broken.get() {
            return;
        }
        self.last_opened
            .borrow_mut()
            .insert((username.to_owned(), organization.clone()), project.clone());
    }

    fn language(&self) -> Option<Language> {
        if self.broken.get() {
            return None;
        }
        self.language.get()
    }

    fn remember_language(&self, language: Language) {
        if !self.broken.get() {
            self.language.set(Some(language));
        }
    }
}
