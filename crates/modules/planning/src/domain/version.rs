use std::fmt;

use ceiba_kernel::{Id, Timestamp, is_storable};

use super::{AccountId, OrganizationId, ProjectId, SprintDate, VersionEvent};

/// Why the fields or the state of a version are invalid (E7-1, D84).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionViolation {
    NameMissing,
    NameTooLong,
    /// The NUL character, which not every storage engine can keep.
    NameInvalidCharacter,
    DescriptionTooLong,
    DescriptionInvalidCharacter,
    DateMalformed,
    /// A released version is final: it is neither edited nor released again.
    Released,
}

/// The name of a version, trimmed and limited by characters rather than
/// bytes. It is unique in its project without telling apart upper and lower
/// case: [`VersionName::key`] is what the storage compares.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VersionName(String);

impl VersionName {
    pub const MAX_CHARS: usize = 64;

    pub fn new(text: &str) -> Result<Self, VersionViolation> {
        let text = text.trim();
        if text.is_empty() {
            return Err(VersionViolation::NameMissing);
        }
        if text.chars().count() > Self::MAX_CHARS {
            return Err(VersionViolation::NameTooLong);
        }
        if !is_storable(text) {
            return Err(VersionViolation::NameInvalidCharacter);
        }
        Ok(Self(text.to_owned()))
    }

    /// A name as an event stored it, without checking the rules again: they
    /// may have changed since, and an old event must still be read (D29).
    pub fn stored(text: &str) -> Self {
        Self(text.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What tells two names of a project apart: the name in lowercase.
    pub fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

impl fmt::Display for VersionName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// What a version brings, as plain text; absent when it is blank.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VersionDescription(String);

impl VersionDescription {
    pub const MAX_CHARS: usize = 1000;

    pub fn new(text: &str) -> Result<Option<Self>, VersionViolation> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        if text.chars().count() > Self::MAX_CHARS {
            return Err(VersionViolation::DescriptionTooLong);
        }
        if !is_storable(text) {
            return Err(VersionViolation::DescriptionInvalidCharacter);
        }
        Ok(Some(Self(text.to_owned())))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Lifecycle state of a version. Releasing keeps the moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VersionState {
    Unreleased,
    Released { at: Timestamp },
}

impl VersionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unreleased => "unreleased",
            Self::Released { .. } => "released",
        }
    }
}

/// The values to create or replace on a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionAttributes<'a> {
    pub name: &'a str,
    pub description: Option<&'a str>,
    /// The expected date, `YYYY-MM-DD`.
    pub release_date: Option<&'a str>,
}

/// Who changes a version and when, with the identifier of its event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionChange {
    pub event_id: Id,
    pub actor: AccountId,
    pub now: Timestamp,
}

/// Identifier of a [`Version`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VersionId(Id);

impl VersionId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// A release of a project (E7-1, D84).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    id: VersionId,
    organization_id: OrganizationId,
    project_id: ProjectId,
    name: VersionName,
    description: Option<VersionDescription>,
    release_date: Option<SprintDate>,
    state: VersionState,
    revision: u64,
    created_at: Timestamp,
    updated_at: Timestamp,
}

type Validated = (VersionName, Option<VersionDescription>, Option<SprintDate>);

impl Version {
    pub fn create(
        id: VersionId,
        organization_id: OrganizationId,
        project_id: ProjectId,
        attributes: VersionAttributes<'_>,
        change: VersionChange,
    ) -> Result<(Self, VersionEvent), VersionViolation> {
        let (name, description, release_date) = Self::validated(attributes)?;
        let event = VersionEvent::VersionCreated {
            event_id: change.event_id,
            organization_id,
            project_id,
            version_id: id,
            name: name.clone(),
            release_date,
            account_id: change.actor,
            occurred_at: change.now,
        };
        let version = Self {
            id,
            organization_id,
            project_id,
            name,
            description,
            release_date,
            state: VersionState::Unreleased,
            revision: 1,
            created_at: change.now,
            updated_at: change.now,
        };
        Ok((version, event))
    }

    /// Replaces its fields. Without a change it keeps its revision and has
    /// no event.
    pub fn edit(
        &self,
        attributes: VersionAttributes<'_>,
        change: VersionChange,
    ) -> Result<(Self, Option<VersionEvent>), VersionViolation> {
        self.check_unreleased()?;
        let (name, description, release_date) = Self::validated(attributes)?;
        if self.name == name && self.description == description && self.release_date == release_date
        {
            return Ok((self.clone(), None));
        }
        let version = Self {
            name: name.clone(),
            description,
            release_date,
            revision: self.revision + 1,
            // Never back in time, even if the clock was set back.
            updated_at: change.now.max(self.updated_at),
            ..self.clone()
        };
        let event = VersionEvent::VersionEdited {
            event_id: change.event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            version_id: self.id,
            revision: version.revision,
            name,
            release_date,
            account_id: change.actor,
            occurred_at: version.updated_at,
        };
        Ok((version, Some(event)))
    }

    /// Releases it for good. Its event says where its open issues go:
    /// `move_to`, another unreleased version the use case checked, or none.
    pub fn release(
        &self,
        move_to: Option<VersionId>,
        change: VersionChange,
    ) -> Result<(Self, VersionEvent), VersionViolation> {
        self.check_unreleased()?;
        let at = change.now.max(self.updated_at);
        let version = Self {
            state: VersionState::Released { at },
            revision: self.revision + 1,
            updated_at: at,
            ..self.clone()
        };
        let event = VersionEvent::VersionReleased {
            event_id: change.event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            version_id: self.id,
            revision: version.revision,
            name: self.name.clone(),
            move_to,
            account_id: change.actor,
            occurred_at: at,
        };
        Ok((version, event))
    }

    fn check_unreleased(&self) -> Result<(), VersionViolation> {
        if self.is_released() {
            return Err(VersionViolation::Released);
        }
        Ok(())
    }

    fn validated(attributes: VersionAttributes<'_>) -> Result<Validated, VersionViolation> {
        let name = VersionName::new(attributes.name)?;
        let description = attributes
            .description
            .map(VersionDescription::new)
            .transpose()?
            .flatten();
        let release_date = attributes
            .release_date
            .map(SprintDate::parse)
            .transpose()
            .map_err(|_| VersionViolation::DateMalformed)?;
        Ok((name, description, release_date))
    }

    /// Rebuilds a version already stored by an adapter.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: VersionId,
        organization_id: OrganizationId,
        project_id: ProjectId,
        name: VersionName,
        description: Option<VersionDescription>,
        release_date: Option<SprintDate>,
        state: VersionState,
        revision: u64,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            organization_id,
            project_id,
            name,
            description,
            release_date,
            state,
            revision,
            created_at,
            updated_at,
        }
    }

    pub fn id(&self) -> VersionId {
        self.id
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn name(&self) -> &VersionName {
        &self.name
    }

    pub fn description(&self) -> Option<&VersionDescription> {
        self.description.as_ref()
    }

    /// The expected date.
    pub fn release_date(&self) -> Option<SprintDate> {
        self.release_date
    }

    pub fn state(&self) -> VersionState {
        self.state
    }

    pub fn is_released(&self) -> bool {
        self.released_at().is_some()
    }

    /// When it was released.
    pub fn released_at(&self) -> Option<Timestamp> {
        match self.state {
            VersionState::Unreleased => None,
            VersionState::Released { at } => Some(at),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn change(now: &str) -> VersionChange {
        VersionChange {
            event_id: Id::new_v7(at(now)),
            actor: AccountId::new(Id::new_v7(at(now))),
            now: at(now),
        }
    }

    fn version() -> Version {
        let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
        Version::create(
            VersionId::new(id()),
            OrganizationId::new(id()),
            ProjectId::new(id()),
            VersionAttributes {
                name: "1.0",
                description: None,
                release_date: None,
            },
            change("2026-12-24T10:00:00Z"),
        )
        .unwrap()
        .0
    }

    #[test]
    fn names_that_differ_in_case_have_the_same_key() {
        assert_eq!(
            VersionName::new("BETA Ñ").unwrap().key(),
            VersionName::new(" beta ñ ").unwrap().key()
        );
    }

    #[test]
    fn what_cannot_be_stored_is_refused() {
        assert_eq!(
            VersionName::new("1\0"),
            Err(VersionViolation::NameInvalidCharacter)
        );
        assert_eq!(
            VersionDescription::new("a\0"),
            Err(VersionViolation::DescriptionInvalidCharacter)
        );
    }

    #[test]
    fn releasing_with_the_clock_set_back_never_goes_back_in_time() {
        let (released, event) = version()
            .release(None, change("2026-12-23T10:00:00Z"))
            .unwrap();
        assert_eq!(released.released_at(), Some(at("2026-12-24T10:00:00Z")));
        assert_eq!(event.occurred_at(), at("2026-12-24T10:00:00Z"));
        assert_eq!(
            released.release(None, change("2026-12-25T10:00:00Z")),
            Err(VersionViolation::Released)
        );
    }
}
