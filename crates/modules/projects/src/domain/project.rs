use ceiba_kernel::{Id, Language, Timestamp};

use super::events::ProjectEvent;
use super::membership::{Membership, Role};
use super::project_code::ProjectCode;
use super::references::{AccountId, OrganizationId};
use super::rules::ProjectRules;
use super::template::ProjectTemplate;

/// Identifier of a [`Project`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectId(Id);

impl ProjectId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// Reason why a text is not a valid [`ProjectKey`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectKeyViolation {
    TooShort,
    TooLong,
    /// Something other than the letters `A`–`Z` (without accents) and the
    /// digits.
    InvalidCharacter,
    /// Its first character is a digit.
    StartsWithDigit,
}

/// The short key of a project, the prefix of its issue keys (`APP` in
/// `APP-12`). Unique within its organization (D24).
///
/// From 2 to 10 characters: the letters `A`–`Z` without accents and the
/// digits, starting with a letter. It is stored in capitals without the
/// spaces around it, so `" app "` is the key `APP`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProjectKey(String);

impl ProjectKey {
    pub const MIN_LENGTH: usize = 2;
    pub const MAX_LENGTH: usize = 10;

    pub fn new(text: &str) -> Result<Self, ProjectKeyViolation> {
        let value = text.trim().to_ascii_uppercase();
        let length = value.chars().count();
        if length < Self::MIN_LENGTH {
            return Err(ProjectKeyViolation::TooShort);
        }
        if length > Self::MAX_LENGTH {
            return Err(ProjectKeyViolation::TooLong);
        }
        if !value
            .chars()
            .all(|character| character.is_ascii_uppercase() || character.is_ascii_digit())
        {
            return Err(ProjectKeyViolation::InvalidCharacter);
        }
        if value.starts_with(|character: char| character.is_ascii_digit()) {
            return Err(ProjectKeyViolation::StartsWithDigit);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Reason why a text is not a valid [`ProjectName`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectNameViolation {
    /// Nothing but spaces.
    Missing,
    TooLong,
    /// The NUL character, which not every storage engine can keep.
    InvalidCharacter,
}

/// Name of a project, as people read it. Stored without the spaces around
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectName(String);

impl ProjectName {
    /// Maximum number of characters, counted after trimming.
    pub const MAX_LENGTH: usize = 80;

    pub fn new(text: &str) -> Result<Self, ProjectNameViolation> {
        let value = text.trim();
        if value.is_empty() {
            return Err(ProjectNameViolation::Missing);
        }
        if value.chars().count() > Self::MAX_LENGTH {
            return Err(ProjectNameViolation::TooLong);
        }
        if !ceiba_kernel::is_storable(value) {
            return Err(ProjectNameViolation::InvalidCharacter);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Reason why a text is not a valid [`ProjectDescription`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectDescriptionViolation {
    TooLong,
    /// The NUL character, which not every storage engine can keep.
    InvalidCharacter,
}

/// What a project is about, in plain text (E2-4). Optional: a project
/// without one has none, never an empty one. Stored without the spaces
/// around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDescription(String);

impl ProjectDescription {
    /// Maximum number of characters, counted after trimming.
    pub const MAX_LENGTH: usize = 2000;

    /// `None` when there is nothing but spaces.
    pub fn new(text: &str) -> Result<Option<Self>, ProjectDescriptionViolation> {
        let value = text.trim();
        if value.is_empty() {
            return Ok(None);
        }
        if value.chars().count() > Self::MAX_LENGTH {
            return Err(ProjectDescriptionViolation::TooLong);
        }
        if !ceiba_kernel::is_storable(value) {
            return Err(ProjectDescriptionViolation::InvalidCharacter);
        }
        Ok(Some(Self(value.to_owned())))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What an admin of a project may change of it (E2-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDetails {
    pub key: ProjectKey,
    pub name: ProjectName,
    pub description: Option<ProjectDescription>,
}

/// A project: the container of issues, inside an organization.
///
/// It is created with [`Self::create`], which also makes its creator its
/// first [`Membership`], as admin: a project is never born without one.
/// [`Self::restore`] only reads one back from storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    id: ProjectId,
    organization_id: OrganizationId,
    key: ProjectKey,
    name: ProjectName,
    description: Option<ProjectDescription>,
    template: ProjectTemplate,
    rules: ProjectRules,
    /// Members of the organization who have it join the project (E3-5).
    code: ProjectCode,
    revision: u32,
    members_revision: u32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Project {
    /// A member of `organization_id` creates a project from `template`
    /// (E2-1), in the `language` it uses the interface in (D37), and
    /// becomes its admin, within its current admission in the
    /// organization (`creator_admission`, D25). Returns the project, the
    /// creator's membership and the event. Whether the creator may create
    /// projects there, whether the key is free in the organization and
    /// whether the `code` is free in the server (E3-5) is checked by the use
    /// case and the storage.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        id: ProjectId,
        event_id: Id,
        organization_id: OrganizationId,
        key: ProjectKey,
        name: ProjectName,
        template: ProjectTemplate,
        language: Language,
        code: ProjectCode,
        creator: AccountId,
        creator_admission: u32,
        now: Timestamp,
    ) -> (Self, Membership, ProjectEvent) {
        let project = Self {
            id,
            organization_id,
            key: key.clone(),
            name: name.clone(),
            description: None,
            template,
            rules: ProjectRules::default(),
            code,
            revision: 1,
            members_revision: 1,
            created_at: now,
            updated_at: now,
        };
        let admin = Membership::new(id, creator, Role::Admin, creator_admission, now);
        let event = ProjectEvent::ProjectCreated {
            event_id,
            project_id: id,
            organization_id,
            key,
            name,
            template,
            language,
            account_id: creator,
            occurred_at: now,
        };
        (project, admin, event)
    }

    /// Rebuilds a project that is already stored, without checks or events.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: ProjectId,
        organization_id: OrganizationId,
        key: ProjectKey,
        name: ProjectName,
        description: Option<ProjectDescription>,
        template: ProjectTemplate,
        rules: ProjectRules,
        code: ProjectCode,
        revision: u32,
        members_revision: u32,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            organization_id,
            key,
            name,
            description,
            template,
            rules,
            code,
            revision,
            members_revision,
            created_at,
            updated_at,
        }
    }

    pub fn id(&self) -> ProjectId {
        self.id
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn key(&self) -> &ProjectKey {
        &self.key
    }

    pub fn name(&self) -> &ProjectName {
        &self.name
    }

    /// What it is about, if an admin wrote it (E2-4).
    pub fn description(&self) -> Option<&ProjectDescription> {
        self.description.as_ref()
    }

    /// An admin of the project changes its name, its key and its
    /// description (E2-4). `None`, and nothing changes, when `details` are
    /// the ones it has. The key it had stays its own as an alias (D10):
    /// whether the new one is free in the organization, and whether the
    /// admin may, is checked by the use case and the storage.
    pub fn edit(
        &mut self,
        details: ProjectDetails,
        edited_by: AccountId,
        event_id: impl FnOnce() -> Id,
        now: Timestamp,
    ) -> Option<ProjectEvent> {
        let ProjectDetails {
            key,
            name,
            description,
        } = details;
        if self.key == key && self.name == name && self.description == description {
            return None;
        }
        // A server whose clock is behind never takes the project back.
        let now = now.max(self.updated_at);
        let previous_key = std::mem::replace(&mut self.key, key);
        self.name = name;
        self.description = description;
        self.revision = self.revision.saturating_add(1);
        self.updated_at = now;
        Some(ProjectEvent::ProjectEdited {
            event_id: event_id(),
            project_id: self.id,
            previous_key,
            key: self.key.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            edited_by,
            occurred_at: now,
        })
    }

    /// The rules its admins decided (E2-6).
    pub fn rules(&self) -> ProjectRules {
        self.rules
    }

    /// An admin of the project decides its rules (E2-6, D86). `None`, and
    /// nothing changes, when they are the ones it has. Whether the admin
    /// may is checked by the use case and the storage.
    pub fn change_rules(
        &mut self,
        rules: ProjectRules,
        changed_by: AccountId,
        event_id: impl FnOnce() -> Id,
        now: Timestamp,
    ) -> Option<ProjectEvent> {
        if self.rules == rules {
            return None;
        }
        // A server whose clock is behind never takes the project back.
        let now = now.max(self.updated_at);
        self.rules = rules;
        self.revision = self.revision.saturating_add(1);
        self.updated_at = now;
        Some(ProjectEvent::ProjectRulesChanged {
            event_id: event_id(),
            project_id: self.id,
            rules,
            changed_by,
            occurred_at: now,
        })
    }

    /// An admin deletes the project (E2-3): the storage takes it out with
    /// this event. Whether the admin may is checked by the use case and
    /// the storage.
    pub fn delete(self, deleted_by: AccountId, event_id: Id, now: Timestamp) -> ProjectEvent {
        ProjectEvent::ProjectDeleted {
            event_id,
            project_id: self.id,
            organization_id: self.organization_id,
            key: self.key,
            name: self.name,
            deleted_by,
            occurred_at: now.max(self.updated_at),
        }
    }

    /// The template it was created from.
    pub fn template(&self) -> ProjectTemplate {
        self.template
    }

    /// The code with which members of the organization join the project
    /// (E3-5). Only its admins may read it; the use cases check that.
    pub fn code(&self) -> &ProjectCode {
        &self.code
    }

    /// An admin of the project gives it a new `code` (E3-5): the previous
    /// one stops working and nobody leaves. Whether the admin may, and
    /// whether the code is free in the server, is checked by the use case
    /// and the storage. It moves the members revision on, like every change
    /// of who may join, so a join with the old code that is saved after it
    /// is refused (D33).
    pub fn regenerate_code(
        &mut self,
        code: ProjectCode,
        regenerated_by: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> ProjectEvent {
        self.code = code;
        self.touch_members(now);
        ProjectEvent::ProjectCodeRegenerated {
            event_id,
            project_id: self.id,
            regenerated_by,
            occurred_at: now,
        }
    }

    /// Starts at 1 and grows by one with every change (optimistic locking).
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// Starts at 1 and grows by one with every change of the members:
    /// someone added, removed or given another role (D25). It is checked
    /// when saving, so two changes of the members at the same time cannot
    /// both be saved and leave the project without an admin. It is apart
    /// from [`Self::revision`] so that creating issues, which moves the
    /// numbering on, does not clash with changes of the members.
    pub fn members_revision(&self) -> u32 {
        self.members_revision
    }

    /// Records a change of the members: one revision of them later.
    pub(super) fn touch_members(&mut self, now: Timestamp) {
        self.members_revision = self.members_revision.saturating_add(1);
        self.updated_at = now;
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-13T10:00:00Z").unwrap()
    }

    #[test]
    fn a_key_is_stored_in_capitals_without_surrounding_spaces() {
        assert_eq!(ProjectKey::new(" app2 ").unwrap().as_str(), "APP2");
        assert_eq!(ProjectKey::new("AB").unwrap().as_str(), "AB");
        assert_eq!(
            ProjectKey::new("ABCDEFGHIJ").unwrap().as_str(),
            "ABCDEFGHIJ"
        );
    }

    #[test]
    fn a_key_has_from_2_to_10_characters() {
        assert_eq!(ProjectKey::new(""), Err(ProjectKeyViolation::TooShort));
        assert_eq!(ProjectKey::new(" A "), Err(ProjectKeyViolation::TooShort));
        assert_eq!(
            ProjectKey::new("ABCDEFGHIJK"),
            Err(ProjectKeyViolation::TooLong)
        );
    }

    #[test]
    fn a_key_only_has_unaccented_letters_and_digits_and_starts_with_a_letter() {
        for key in ["AP-P", "AP P", "AÑO", "ÁRBOL", "AP_P"] {
            assert_eq!(
                ProjectKey::new(key),
                Err(ProjectKeyViolation::InvalidCharacter),
                "{key:?}"
            );
        }
        assert_eq!(
            ProjectKey::new("1APP"),
            Err(ProjectKeyViolation::StartsWithDigit)
        );
    }

    #[test]
    fn a_name_has_from_1_to_80_characters_without_surrounding_spaces() {
        assert_eq!(
            ProjectName::new("  Aplicación móvil ").unwrap().as_str(),
            "Aplicación móvil"
        );
        assert_eq!(ProjectName::new("   "), Err(ProjectNameViolation::Missing));
        assert!(ProjectName::new(&"ñ".repeat(80)).is_ok());
        assert_eq!(
            ProjectName::new(&"ñ".repeat(81)),
            Err(ProjectNameViolation::TooLong)
        );
        assert_eq!(
            ProjectName::new("Apli\0cación"),
            Err(ProjectNameViolation::InvalidCharacter)
        );
    }

    #[test]
    fn creating_a_project_makes_its_creator_its_admin() {
        let creator = AccountId::new(Id::new_v7(now()));
        let organization = OrganizationId::new(Id::new_v7(now()));
        let id = ProjectId::new(Id::new_v7(now()));
        let event_id = Id::new_v7(now());
        let (project, admin, event) = Project::create(
            id,
            event_id,
            organization,
            ProjectKey::new("APP").unwrap(),
            ProjectName::new("Aplicación").unwrap(),
            ProjectTemplate::Scrum,
            Language::Spanish,
            ProjectCode::parse("H4NP-7WQC-3MXE").unwrap(),
            creator,
            3,
            now(),
        );

        assert_eq!(project.id(), id);
        assert_eq!(project.organization_id(), organization);
        assert_eq!(project.template(), ProjectTemplate::Scrum);
        assert!(
            project
                .code()
                .matches(&ProjectCode::parse("H4NP-7WQC-3MXE").unwrap())
        );
        assert_eq!(project.revision(), 1);
        assert_eq!(project.members_revision(), 1);
        assert_eq!(project.created_at(), now());

        assert_eq!(admin.project_id(), id);
        assert_eq!(admin.account_id(), creator);
        assert_eq!(admin.role(), Role::Admin);
        assert_eq!(admin.admission(), 3);
        assert_eq!(admin.revision(), 1);

        assert_eq!(event.id(), event_id);
        assert_eq!(event.name(), "ProjectCreated");
        assert_eq!(event.project_id(), id);
        assert_eq!(event.occurred_at(), now());
        assert!(matches!(
            event,
            ProjectEvent::ProjectCreated { account_id, organization_id, .. }
                if account_id == creator && organization_id == organization
        ));
    }
}

#[cfg(test)]
mod code_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-18T10:00:00Z").unwrap()
    }

    #[test]
    fn regenerating_the_code_replaces_it_and_moves_the_members_revision_on() {
        let admin = AccountId::new(Id::new_v7(now()));
        let (mut project, _, _) = Project::create(
            ProjectId::new(Id::new_v7(now())),
            Id::new_v7(now()),
            OrganizationId::new(Id::new_v7(now())),
            ProjectKey::new("APP").unwrap(),
            ProjectName::new("Aplicación").unwrap(),
            ProjectTemplate::Scrum,
            Language::Spanish,
            ProjectCode::parse("H4NP-7WQC-3MXE").unwrap(),
            admin,
            1,
            now(),
        );
        let new_code = ProjectCode::parse("R8KD-5TJV-2GLA").unwrap();
        let event_id = Id::new_v7(now());

        let event = project.regenerate_code(new_code.clone(), admin, event_id, now());

        assert!(project.code().matches(&new_code));
        assert_eq!(project.members_revision(), 2);
        assert_eq!(project.revision(), 1);
        assert_eq!(
            event,
            ProjectEvent::ProjectCodeRegenerated {
                event_id,
                project_id: project.id(),
                regenerated_by: admin,
                occurred_at: now(),
            }
        );
    }
}
