//! The versions of a project (E7-1, D84): create, edit, release, list, and
//! the query the other modules ask.

use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{self, Refusal};
use super::ports::{
    OpenIssues, PlanningAction, ProjectAccess, ProjectRules, SavedVersion, StorageError,
    VersionEventPublisher, VersionRepository,
};
use crate::domain::{
    AccountId, OrganizationId, ProjectId, Version, VersionAttributes, VersionChange, VersionId,
    VersionViolation,
};

/// Why what was asked of the versions was not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionError {
    NotAllowed,
    NotFound,
    VersionNotFound,
    Violation(VersionViolation),
    /// Another version of the project has that name.
    NameTaken,
    ChangedMeanwhile,
    /// The version chosen for the open issues is not an unreleased version
    /// of the project: of another project, missing, released, or the one
    /// being released.
    DestinationNotUnreleased,
    /// The rules of the project do not let a version with open issues be
    /// released (E2-6, D86).
    OpenIssues,
    Storage(StorageError),
}

impl From<StorageError> for VersionError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<VersionViolation> for VersionError {
    fn from(violation: VersionViolation) -> Self {
        Self::Violation(violation)
    }
}

impl From<Refusal> for VersionError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
    }
}

/// The fields a member gives to a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDraft {
    pub name: String,
    pub description: Option<String>,
    /// The expected date, `YYYY-MM-DD`.
    pub release_date: Option<String>,
}

impl VersionDraft {
    fn attributes(&self) -> VersionAttributes<'_> {
        VersionAttributes {
            name: &self.name,
            description: self.description.as_deref(),
            release_date: self.release_date.as_deref(),
        }
    }
}

/// What a member asks when releasing a version: the revision read, and where
/// its open issues go, another unreleased version or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionRelease {
    pub revision: u64,
    pub move_to: Option<VersionId>,
}

fn saved(answer: SavedVersion) -> Result<Version, VersionError> {
    match answer {
        SavedVersion::Saved(version) => Ok(*version),
        SavedVersion::NameTaken => Err(VersionError::NameTaken),
        SavedVersion::ChangedMeanwhile => Err(VersionError::ChangedMeanwhile),
    }
}

/// The version of the project at the revision the member read.
async fn current<R: VersionRepository>(
    versions: &R,
    organization: OrganizationId,
    project: ProjectId,
    version: VersionId,
    revision: u64,
) -> Result<Version, VersionError> {
    let current = versions
        .find(version)
        .await?
        .filter(|found| found.project_id() == project && found.organization_id() == organization)
        .ok_or(VersionError::VersionNotFound)?;
    if current.revision() != revision {
        return Err(VersionError::ChangedMeanwhile);
    }
    Ok(current)
}

/// Creates an unreleased version, or edits one still at the revision the
/// member read.
pub struct SaveVersion<'a, R, A, C, G> {
    versions: &'a R,
    access: &'a A,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, C, G> SaveVersion<'a, R, A, C, G>
where
    R: VersionRepository,
    A: ProjectAccess + Sync,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(versions: &'a R, access: &'a A, clock: &'a C, ids: &'a G) -> Self {
        Self {
            versions,
            access,
            clock,
            ids,
        }
    }

    fn change(&self, actor: AccountId) -> VersionChange {
        VersionChange {
            event_id: self.ids.generate(),
            actor,
            now: self.clock.now(),
        }
    }

    pub async fn create(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        draft: VersionDraft,
    ) -> Result<Version, VersionError> {
        authorization::authorize(
            self.access,
            actor,
            organization,
            project,
            PlanningAction::Manage,
        )
        .await??;
        let (version, event) = Version::create(
            VersionId::new(self.ids.generate()),
            organization,
            project,
            draft.attributes(),
            self.change(actor),
        )?;
        saved(self.versions.create(version, event).await?)
    }

    pub async fn edit(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        version: VersionId,
        revision: u64,
        draft: VersionDraft,
    ) -> Result<Version, VersionError> {
        authorization::authorize(
            self.access,
            actor,
            organization,
            project,
            PlanningAction::Manage,
        )
        .await??;
        let current = current(self.versions, organization, project, version, revision).await?;
        let (edited, event) = current.edit(draft.attributes(), self.change(actor))?;
        let Some(event) = event else {
            return Ok(edited);
        };
        saved(self.versions.save(edited, revision, event).await?)
    }
}

/// Releases a version if it is still at the revision the member read. Its
/// issues are not touched here: the issues module moves the open ones in
/// reaction to `VersionReleased`. If the rules of the project prevent it, a
/// version with open issues is not released (E2-6, D86).
pub struct ReleaseVersion<'a, R, A, P, I, E, C, G> {
    versions: &'a R,
    access: &'a A,
    rules: &'a P,
    issues: &'a I,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, P, I, E, C, G> ReleaseVersion<'a, R, A, P, I, E, C, G>
where
    R: VersionRepository,
    A: ProjectAccess + Sync,
    P: ProjectRules + Sync,
    I: OpenIssues + Sync,
    E: VersionEventPublisher,
    C: Clock,
    G: IdGenerator,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        versions: &'a R,
        access: &'a A,
        rules: &'a P,
        issues: &'a I,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            versions,
            access,
            rules,
            issues,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        version: VersionId,
        release: VersionRelease,
    ) -> Result<Version, VersionError> {
        authorization::authorize(
            self.access,
            actor,
            organization,
            project,
            PlanningAction::Manage,
        )
        .await??;
        let current = current(
            self.versions,
            organization,
            project,
            version,
            release.revision,
        )
        .await?;
        let (released, event) = current.release(
            release.move_to,
            VersionChange {
                event_id: self.ids.generate(),
                actor,
                now: self.clock.now(),
            },
        )?;
        // It may be released before this one is saved: issues then leaves
        // what was open without a version (D84).
        if let Some(destination) = release.move_to {
            let unreleased = destination != version
                && FindVersion::new(self.versions)
                    .execute(project, destination)
                    .await?
                    .is_some_and(|found| !found.is_released());
            if !unreleased {
                return Err(VersionError::DestinationNotUnreleased);
            }
        }
        // One reopened after asking leaves the version, as when the rules
        // allow releasing with open issues (D86).
        if !self.rules.of(project).await?.release_with_open_issues
            && self.issues.in_version(project, version).await?
        {
            return Err(VersionError::OpenIssues);
        }
        let released = saved(
            self.versions
                .save(released, release.revision, event.clone())
                .await?,
        )?;
        // Already stored with the version; telling the others is best
        // effort, as in the other modules.
        let _ = self.events.publish(event).await;
        Ok(released)
    }
}

/// Lists every version of a project, released or not, in the order they were
/// created.
pub struct ListVersions<'a, R, A> {
    versions: &'a R,
    access: &'a A,
}

impl<'a, R, A> ListVersions<'a, R, A>
where
    R: VersionRepository,
    A: ProjectAccess + Sync,
{
    pub fn new(versions: &'a R, access: &'a A) -> Self {
        Self { versions, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Vec<Version>, VersionError> {
        authorization::authorize(
            self.access,
            actor,
            organization,
            project,
            PlanningAction::View,
        )
        .await??;
        Ok(self.versions.list(project).await?)
    }
}

/// Query use case for the other modules: a version of a project, as it is
/// now. The issues module asks it through a port of its own before an issue
/// goes to a version. It does not authorize: whoever calls it already did.
/// One of another project is not found.
pub struct FindVersion<'a, R> {
    versions: &'a R,
}

impl<'a, R> FindVersion<'a, R>
where
    R: VersionRepository,
{
    pub fn new(versions: &'a R) -> Self {
        Self { versions }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        version: VersionId,
    ) -> Result<Option<Version>, StorageError> {
        Ok(self
            .versions
            .find(version)
            .await?
            .filter(|version| version.project_id() == project))
    }
}
