use std::fmt;

use ceiba_kernel::{Id, Timestamp, is_storable};
use time::{Date, Month};

use super::{AccountId, OrganizationId, ProjectId, SprintEvent};

/// Why a sprint's fields or state are invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintViolation {
    NameMissing,
    NameTooLong,
    GoalTooLong,
    /// The NUL character, which not every storage engine can keep.
    NameInvalidCharacter,
    GoalInvalidCharacter,
    DateMalformed,
    DatesReversed,
    SprintClosed,
    SprintAlreadyActive,
    DatesRequired,
    /// Only an active sprint is closed (E6-3, D56).
    SprintNotActive,
}

/// A sprint name, trimmed and limited by characters rather than bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SprintName(String);

impl SprintName {
    pub const MAX_CHARS: usize = 64;

    pub fn new(text: &str) -> Result<Self, SprintViolation> {
        let text = text.trim();
        if text.is_empty() {
            return Err(SprintViolation::NameMissing);
        }
        if text.chars().count() > Self::MAX_CHARS {
            return Err(SprintViolation::NameTooLong);
        }
        if !is_storable(text) {
            return Err(SprintViolation::NameInvalidCharacter);
        }
        Ok(Self(text.to_owned()))
    }

    /// A name as an event stored it, without checking the rules again: they
    /// may have changed since the event was stored, and an old event must
    /// still be read (D29, D56).
    pub fn stored(text: &str) -> Self {
        Self(text.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SprintName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A plain-text sprint goal, absent when it is blank after trimming.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SprintGoal(String);

impl SprintGoal {
    pub const MAX_CHARS: usize = 1000;

    pub fn new(text: &str) -> Result<Option<Self>, SprintViolation> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        if text.chars().count() > Self::MAX_CHARS {
            return Err(SprintViolation::GoalTooLong);
        }
        if !is_storable(text) {
            return Err(SprintViolation::GoalInvalidCharacter);
        }
        Ok(Some(Self(text.to_owned())))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A civil date without a time or time zone, written `YYYY-MM-DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SprintDate(Date);

impl SprintDate {
    pub fn parse(text: &str) -> Result<Self, SprintViolation> {
        let mut parts = text.split('-');
        let (Some(year), Some(month), Some(day), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(SprintViolation::DateMalformed);
        };
        // Only digits: parsing a number alone would also take a sign, and
        // «+026-+1-+5» would be a date.
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if year.len() != 4
            || month.len() != 2
            || day.len() != 2
            || !(digits(year) && digits(month) && digits(day))
        {
            return Err(SprintViolation::DateMalformed);
        }
        let year: i32 = year.parse().map_err(|_| SprintViolation::DateMalformed)?;
        let month: u8 = month.parse().map_err(|_| SprintViolation::DateMalformed)?;
        let day: u8 = day.parse().map_err(|_| SprintViolation::DateMalformed)?;
        let month = Month::try_from(month).map_err(|_| SprintViolation::DateMalformed)?;
        Date::from_calendar_date(year, month, day)
            .map(Self)
            .map_err(|_| SprintViolation::DateMalformed)
    }

    pub fn date(self) -> Date {
        self.0
    }
}

impl fmt::Display for SprintDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.0.year(),
            u8::from(self.0.month()),
            self.0.day()
        )
    }
}

/// Lifecycle state of a sprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SprintState {
    Planned,
    Active,
    Closed,
}

impl SprintState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Active => "active",
            Self::Closed => "closed",
        }
    }
}

/// The values to create or replace on a sprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SprintAttributes<'a> {
    pub name: &'a str,
    pub goal: Option<&'a str>,
    pub start_date: Option<&'a str>,
    pub end_date: Option<&'a str>,
}

struct ValidatedSprintAttributes {
    name: SprintName,
    goal: Option<SprintGoal>,
    start_date: Option<SprintDate>,
    end_date: Option<SprintDate>,
}

/// Who created a sprint and when, with the identifier of its event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SprintCreation {
    pub event_id: Id,
    pub actor: AccountId,
    pub now: Timestamp,
}

/// Identifier of a [`Sprint`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SprintId(Id);

impl SprintId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// A planning iteration of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprint {
    id: SprintId,
    organization_id: OrganizationId,
    project_id: ProjectId,
    name: SprintName,
    goal: Option<SprintGoal>,
    start_date: Option<SprintDate>,
    end_date: Option<SprintDate>,
    state: SprintState,
    revision: u64,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Sprint {
    pub fn create(
        id: SprintId,
        organization_id: OrganizationId,
        project_id: ProjectId,
        attributes: SprintAttributes<'_>,
        creation: SprintCreation,
    ) -> Result<(Self, SprintEvent), SprintViolation> {
        let ValidatedSprintAttributes {
            name,
            goal,
            start_date,
            end_date,
        } = Self::validated(attributes)?;
        let sprint = Self {
            id,
            organization_id,
            project_id,
            name: name.clone(),
            goal,
            start_date,
            end_date,
            state: SprintState::Planned,
            revision: 1,
            created_at: creation.now,
            updated_at: creation.now,
        };
        let event = SprintEvent::SprintCreated {
            event_id: creation.event_id,
            organization_id,
            project_id,
            sprint_id: id,
            name,
            start_date,
            end_date,
            account_id: creation.actor,
            occurred_at: creation.now,
        };
        Ok((sprint, event))
    }

    pub fn edit(
        &self,
        attributes: SprintAttributes<'_>,
        event_id: Id,
        actor: AccountId,
        now: Timestamp,
    ) -> Result<(Self, Option<SprintEvent>), SprintViolation> {
        if self.state == SprintState::Closed {
            return Err(SprintViolation::SprintClosed);
        }
        let ValidatedSprintAttributes {
            name,
            goal,
            start_date,
            end_date,
        } = Self::validated(attributes)?;
        if self.state == SprintState::Active && (start_date.is_none() || end_date.is_none()) {
            return Err(SprintViolation::DatesRequired);
        }
        if self.name == name
            && self.goal == goal
            && self.start_date == start_date
            && self.end_date == end_date
        {
            return Ok((self.clone(), None));
        }
        let revision = self.revision + 1;
        let updated_at = now.max(self.updated_at);
        let sprint = Self {
            name: name.clone(),
            goal,
            start_date,
            end_date,
            revision,
            updated_at,
            ..self.clone()
        };
        let event = SprintEvent::SprintEdited {
            event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            sprint_id: self.id,
            revision,
            name,
            start_date,
            end_date,
            account_id: actor,
            occurred_at: updated_at,
        };
        Ok((sprint, Some(event)))
    }

    pub fn start(
        &self,
        event_id: Id,
        actor: AccountId,
        now: Timestamp,
    ) -> Result<(Self, SprintEvent), SprintViolation> {
        if self.state == SprintState::Closed {
            return Err(SprintViolation::SprintClosed);
        }
        if self.state == SprintState::Active {
            return Err(SprintViolation::SprintAlreadyActive);
        }
        let (Some(start_date), Some(end_date)) = (self.start_date, self.end_date) else {
            return Err(SprintViolation::DatesRequired);
        };
        let revision = self.revision + 1;
        let updated_at = now.max(self.updated_at);
        let sprint = Self {
            state: SprintState::Active,
            revision,
            updated_at,
            ..self.clone()
        };
        let event = SprintEvent::SprintStarted {
            event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            sprint_id: self.id,
            revision,
            name: self.name.clone(),
            start_date,
            end_date,
            account_id: actor,
            occurred_at: updated_at,
        };
        Ok((sprint, event))
    }

    /// Closes an active sprint (E6-3, D56): it goes to `Closed` at its next
    /// revision, and its event says where its unfinished issues go:
    /// `move_to`, a planned sprint the use case checked, or the backlog.
    /// A closed sprint answers `SprintClosed` and a planned one
    /// `SprintNotActive`.
    pub fn close(
        &self,
        event_id: Id,
        actor: AccountId,
        now: Timestamp,
        move_to: Option<SprintId>,
    ) -> Result<(Self, SprintEvent), SprintViolation> {
        match self.state {
            SprintState::Closed => return Err(SprintViolation::SprintClosed),
            SprintState::Planned => return Err(SprintViolation::SprintNotActive),
            SprintState::Active => {}
        }
        let revision = self.revision + 1;
        let updated_at = now.max(self.updated_at);
        let sprint = Self {
            state: SprintState::Closed,
            revision,
            updated_at,
            ..self.clone()
        };
        let event = SprintEvent::SprintClosed {
            event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            sprint_id: self.id,
            revision,
            name: self.name.clone(),
            move_to,
            account_id: actor,
            occurred_at: updated_at,
        };
        Ok((sprint, event))
    }

    fn validated(
        attributes: SprintAttributes<'_>,
    ) -> Result<ValidatedSprintAttributes, SprintViolation> {
        let name = SprintName::new(attributes.name)?;
        let goal = attributes.goal.map(SprintGoal::new).transpose()?.flatten();
        let start_date = attributes.start_date.map(SprintDate::parse).transpose()?;
        let end_date = attributes.end_date.map(SprintDate::parse).transpose()?;
        if let (Some(start), Some(end)) = (start_date, end_date)
            && start > end
        {
            return Err(SprintViolation::DatesReversed);
        }
        Ok(ValidatedSprintAttributes {
            name,
            goal,
            start_date,
            end_date,
        })
    }

    /// Rebuilds a sprint already stored by an adapter.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: SprintId,
        organization_id: OrganizationId,
        project_id: ProjectId,
        name: SprintName,
        goal: Option<SprintGoal>,
        start_date: Option<SprintDate>,
        end_date: Option<SprintDate>,
        state: SprintState,
        revision: u64,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            organization_id,
            project_id,
            name,
            goal,
            start_date,
            end_date,
            state,
            revision,
            created_at,
            updated_at,
        }
    }

    pub fn id(&self) -> SprintId {
        self.id
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn name(&self) -> &SprintName {
        &self.name
    }

    pub fn goal(&self) -> Option<&SprintGoal> {
        self.goal.as_ref()
    }

    pub fn start_date(&self) -> Option<SprintDate> {
        self.start_date
    }

    pub fn end_date(&self) -> Option<SprintDate> {
        self.end_date
    }

    pub fn state(&self) -> SprintState {
        self.state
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
    use ceiba_kernel::{Id, Timestamp};

    use super::*;

    fn id() -> Id {
        Id::new_v7(Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap())
    }

    #[test]
    fn names_are_trimmed_and_limited_by_unicode_characters() {
        assert_eq!(SprintName::new("  "), Err(SprintViolation::NameMissing));
        assert_eq!(
            SprintName::new(&"a".repeat(65)),
            Err(SprintViolation::NameTooLong)
        );
        assert_eq!(
            SprintName::new(&"é".repeat(64)).unwrap().as_str(),
            "é".repeat(64)
        );
        assert_eq!(SprintName::new(" Sprint ").unwrap().as_str(), "Sprint");
    }

    #[test]
    fn neither_a_name_nor_a_goal_holds_the_nul_character() {
        assert_eq!(
            SprintName::new("Sprint\0uno"),
            Err(SprintViolation::NameInvalidCharacter)
        );
        assert_eq!(
            SprintGoal::new("a\0b"),
            Err(SprintViolation::GoalInvalidCharacter)
        );
    }

    #[test]
    fn goals_are_trimmed_optional_and_limited() {
        assert_eq!(SprintGoal::new("  "), Ok(None));
        assert_eq!(
            SprintGoal::new(&"a".repeat(1001)),
            Err(SprintViolation::GoalTooLong)
        );
        assert_eq!(
            SprintGoal::new(&"é".repeat(1000))
                .unwrap()
                .unwrap()
                .as_str(),
            "é".repeat(1000)
        );
        assert_eq!(SprintGoal::new(" goal ").unwrap().unwrap().as_str(), "goal");
    }

    #[test]
    fn dates_require_a_real_civil_date_in_iso_format() {
        assert_eq!(
            SprintDate::parse("31/12/2026"),
            Err(SprintViolation::DateMalformed)
        );
        assert_eq!(
            SprintDate::parse("2026-02-30"),
            Err(SprintViolation::DateMalformed)
        );
        assert_eq!(
            SprintDate::parse("2026-12-31").unwrap().to_string(),
            "2026-12-31"
        );
    }

    #[test]
    fn creation_and_edit_preserve_sprint_invariants_and_omit_goals_from_events() {
        let now = Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap();
        let organization = OrganizationId::new(id());
        let project = ProjectId::new(id());
        let actor = AccountId::new(id());
        let (sprint, created) = Sprint::create(
            SprintId::new(id()),
            organization,
            project,
            SprintAttributes {
                name: "  Sprint 1 ",
                goal: Some(" Goal "),
                start_date: Some("2026-12-01"),
                end_date: Some("2026-12-14"),
            },
            SprintCreation {
                event_id: id(),
                actor,
                now,
            },
        )
        .unwrap();
        assert_eq!(sprint.revision(), 1);
        assert!(matches!(created, SprintEvent::SprintCreated { .. }));
        let (edited, event) = sprint
            .edit(
                SprintAttributes {
                    name: "Sprint 1",
                    goal: Some("Goal"),
                    start_date: Some("2026-12-01"),
                    end_date: Some("2026-12-14"),
                },
                id(),
                actor,
                now,
            )
            .unwrap();
        assert_eq!(edited, sprint);
        assert_eq!(event, None);
        assert_eq!(
            Sprint::create(
                SprintId::new(id()),
                organization,
                project,
                SprintAttributes {
                    name: "Sprint",
                    goal: None,
                    start_date: Some("2026-12-15"),
                    end_date: Some("2026-12-14")
                },
                SprintCreation {
                    event_id: id(),
                    actor,
                    now
                },
            ),
            Err(SprintViolation::DatesReversed)
        );
    }

    #[test]
    fn starting_a_planned_sprint_changes_its_state_revision_and_timestamp() {
        let now = Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap();
        let later = Timestamp::parse_rfc3339("2026-11-21T10:00:00Z").unwrap();
        let organization = OrganizationId::new(id());
        let project = ProjectId::new(id());
        let actor = AccountId::new(id());
        let (sprint, _) = Sprint::create(
            SprintId::new(id()),
            organization,
            project,
            SprintAttributes {
                name: "Sprint 1",
                goal: Some("Goal"),
                start_date: Some("2026-12-01"),
                end_date: Some("2026-12-14"),
            },
            SprintCreation {
                event_id: id(),
                actor,
                now,
            },
        )
        .unwrap();

        let (started, event) = sprint.start(id(), actor, later).unwrap();

        assert_eq!(started.state(), SprintState::Active);
        assert_eq!(started.revision(), 2);
        assert_eq!(started.updated_at(), later);
        assert!(matches!(
            event,
            SprintEvent::SprintStarted {
                revision: 2,
                start_date,
                end_date,
                ..
            } if start_date.to_string() == "2026-12-01" && end_date.to_string() == "2026-12-14"
        ));
        assert!(!format!("{event:?}").contains("goal"));
    }

    #[test]
    fn closing_an_active_sprint_says_where_its_unfinished_issues_go() {
        let now = Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap();
        let later = Timestamp::parse_rfc3339("2026-11-21T10:00:00Z").unwrap();
        let actor = AccountId::new(id());
        let (planned, _) = Sprint::create(
            SprintId::new(id()),
            OrganizationId::new(id()),
            ProjectId::new(id()),
            SprintAttributes {
                name: "Sprint 1",
                goal: Some("Goal"),
                start_date: Some("2026-12-01"),
                end_date: Some("2026-12-14"),
            },
            SprintCreation {
                event_id: id(),
                actor,
                now,
            },
        )
        .unwrap();
        // Only an active sprint is closed (E6-3, D56).
        assert_eq!(
            planned.close(id(), actor, later, None).map(|_| ()),
            Err(SprintViolation::SprintNotActive)
        );
        let (active, _) = planned.start(id(), actor, now).unwrap();
        let next = SprintId::new(id());
        let (closed, event) = active.close(id(), actor, later, Some(next)).unwrap();
        assert_eq!(closed.state(), SprintState::Closed);
        assert_eq!(closed.revision(), 3);
        assert_eq!(closed.updated_at(), later);
        assert!(matches!(
            event,
            SprintEvent::SprintClosed { revision: 3, move_to: Some(to), .. } if to == next
        ));
        assert!(!format!("{event:?}").contains("goal"));
        assert_eq!(
            closed.close(id(), actor, later, None).map(|_| ()),
            Err(SprintViolation::SprintClosed)
        );
    }

    #[test]
    fn starting_requires_both_dates_and_rejects_active_or_closed_sprints() {
        let now = Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap();
        let organization = OrganizationId::new(id());
        let project = ProjectId::new(id());
        let actor = AccountId::new(id());
        let (planned, _) = Sprint::create(
            SprintId::new(id()),
            organization,
            project,
            SprintAttributes {
                name: "Sprint 1",
                goal: None,
                start_date: Some("2026-12-01"),
                end_date: None,
            },
            SprintCreation {
                event_id: id(),
                actor,
                now,
            },
        )
        .unwrap();
        assert_eq!(
            planned.start(id(), actor, now),
            Err(SprintViolation::DatesRequired)
        );

        for state in [SprintState::Active, SprintState::Closed] {
            let sprint = Sprint::restore(
                planned.id(),
                planned.organization_id(),
                planned.project_id(),
                planned.name().clone(),
                planned.goal().cloned(),
                Some(SprintDate::parse("2026-12-01").unwrap()),
                Some(SprintDate::parse("2026-12-14").unwrap()),
                state,
                planned.revision(),
                planned.created_at(),
                planned.updated_at(),
            );
            let expected = if state == SprintState::Active {
                SprintViolation::SprintAlreadyActive
            } else {
                SprintViolation::SprintClosed
            };
            assert_eq!(sprint.start(id(), actor, now), Err(expected));
        }
    }

    #[test]
    fn editing_an_active_sprint_requires_both_dates() {
        let now = Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap();
        let organization = OrganizationId::new(id());
        let project = ProjectId::new(id());
        let actor = AccountId::new(id());
        let (planned, _) = Sprint::create(
            SprintId::new(id()),
            organization,
            project,
            SprintAttributes {
                name: "Sprint 1",
                goal: None,
                start_date: Some("2026-12-01"),
                end_date: Some("2026-12-14"),
            },
            SprintCreation {
                event_id: id(),
                actor,
                now,
            },
        )
        .unwrap();
        let active = Sprint::restore(
            planned.id(),
            planned.organization_id(),
            planned.project_id(),
            planned.name().clone(),
            planned.goal().cloned(),
            planned.start_date(),
            planned.end_date(),
            SprintState::Active,
            planned.revision(),
            planned.created_at(),
            planned.updated_at(),
        );

        assert_eq!(
            active.edit(
                SprintAttributes {
                    name: "Sprint 1",
                    goal: None,
                    start_date: None,
                    end_date: Some("2026-12-14"),
                },
                id(),
                actor,
                now,
            ),
            Err(SprintViolation::DatesRequired)
        );
    }
}
