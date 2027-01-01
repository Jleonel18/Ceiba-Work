//! How a row of `change_event` becomes a domain event again, shared by both
//! engines: the inverse of [`event_row`](crate::event_row), used to deliver
//! stored events to their subscribers (D29).

use ceiba_identity::domain::{AccountId, IdentityEvent, OrganizationId, OrganizationName};
use ceiba_issues::domain::IssueEvent;
use ceiba_kernel::{DeliveryError, Id, Language, PendingEvent, Timestamp};
use ceiba_planning::domain::{
    AccountId as PlanningAccountId, OrganizationId as PlanningOrganizationId,
    ProjectId as PlanningProjectId, SprintEvent, SprintId, SprintName, VersionEvent, VersionId,
    VersionName,
};
use ceiba_projects::domain::{
    AccountId as ProjectAccountId, OrganizationId as ProjectOrganizationId, ProjectEvent,
    ProjectId, ProjectKey, ProjectName,
};
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, ProjectId as WorkflowProjectId, RetirementMark, StatusId,
    StatusName, WorkflowEvent,
};
use serde_json::Value;

use crate::error::delivery_error;
use crate::organization_row::role_from_text as organization_role_from_text;
use crate::project_row::{role_from_text, template_from_text};

/// The values of one row of `change_event`, as read.
pub(crate) struct StoredEvent {
    pub id: String,
    pub kind: String,
    /// JSON text.
    pub payload: String,
    pub occurred_at: Timestamp,
}

/// Decodes a stored identity event. A kind with no decoder here or a
/// payload that does not have the expected shape is an error, never a
/// panic: the log is only read, and what it holds is not trusted.
pub(crate) fn decode_identity_event(
    stored: &StoredEvent,
) -> Result<PendingEvent<IdentityEvent>, DeliveryError> {
    let payload: Value = serde_json::from_str(&stored.payload)
        .map_err(|error| malformed(stored, format!("payload is not JSON: {error}")))?;
    let event_id = parse_id(&stored.id)
        .ok_or_else(|| malformed(stored, "identifier is not a UUID".to_owned()))?;
    let occurred_at = stored.occurred_at;
    let field = |name: &str| -> Result<Id, DeliveryError> {
        payload
            .get(name)
            .and_then(Value::as_str)
            .and_then(parse_id)
            .ok_or_else(|| malformed(stored, format!("field {name:?} is not an identifier")))
    };
    let organization = || field("organization_id").map(OrganizationId::new);
    let account = |name: &str| field(name).map(AccountId::new);

    let organizations = || -> Result<Vec<OrganizationId>, DeliveryError> {
        payload
            .get("organization_ids")
            .and_then(Value::as_array)
            .and_then(|ids| {
                ids.iter()
                    .map(|id| id.as_str().and_then(parse_id).map(OrganizationId::new))
                    .collect()
            })
            .ok_or_else(|| {
                malformed(
                    stored,
                    "field \"organization_ids\" is not a list of identifiers".to_owned(),
                )
            })
    };

    let event = match stored.kind.as_str() {
        "AccountDeactivated" => IdentityEvent::AccountDeactivated {
            event_id,
            account_id: account("account_id")?,
            organization_ids: organizations()?,
            occurred_at,
        },
        "AccountReactivated" => IdentityEvent::AccountReactivated {
            event_id,
            account_id: account("account_id")?,
            organization_ids: organizations()?,
            occurred_at,
        },
        "OrganizationFounded" => {
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| malformed(stored, "field \"name\" is not text".to_owned()))?;
            IdentityEvent::OrganizationFounded {
                event_id,
                organization_id: organization()?,
                name: OrganizationName::new(name)
                    .map_err(|_| malformed(stored, "organization name is not valid".to_owned()))?,
                account_id: account("account_id")?,
                occurred_at,
            }
        }
        "MemberJoinedOrganization" => IdentityEvent::MemberJoinedOrganization {
            event_id,
            organization_id: organization()?,
            account_id: account("account_id")?,
            occurred_at,
        },
        "MemberLeft" => IdentityEvent::MemberLeft {
            event_id,
            organization_id: organization()?,
            account_id: account("account_id")?,
            occurred_at,
        },
        "MemberExpelled" => IdentityEvent::MemberExpelled {
            event_id,
            organization_id: organization()?,
            account_id: account("account_id")?,
            expelled_by: account("expelled_by")?,
            occurred_at,
        },
        "MemberReadmitted" => IdentityEvent::MemberReadmitted {
            event_id,
            organization_id: organization()?,
            account_id: account("account_id")?,
            readmitted_by: account("readmitted_by")?,
            occurred_at,
        },
        "OrganizationRoleChanged" => {
            let role = payload
                .get("role")
                .and_then(Value::as_str)
                .and_then(|text| organization_role_from_text(text).ok())
                .ok_or_else(|| malformed(stored, "field \"role\" is not a role".to_owned()))?;
            IdentityEvent::OrganizationRoleChanged {
                event_id,
                organization_id: organization()?,
                account_id: account("account_id")?,
                role,
                changed_by: account("changed_by")?,
                occurred_at,
            }
        }
        other => {
            return Err(delivery_error(format!(
                "event {}: kind {other:?} cannot be delivered",
                stored.id
            )));
        }
    };
    Ok(PendingEvent {
        id: event_id,
        event,
        // The inbox that read the row knows the failures; it sets this.
        attempts: 0,
    })
}

/// Decodes a stored project event. Only the kinds a subscriber asks for
/// have a decoder: `ProjectCreated`, for the workflow of a new project
/// (D37), and the membership events (`MemberAdded`, `MemberRoleChanged`,
/// `MemberRemoved`), for the copy of the writers of issues (D46). A
/// `ProjectCreated` stored before it carried the language reads as Spanish.
pub(crate) fn decode_project_event(
    stored: &StoredEvent,
) -> Result<PendingEvent<ProjectEvent>, DeliveryError> {
    let payload: Value = serde_json::from_str(&stored.payload)
        .map_err(|error| malformed(stored, format!("payload is not JSON: {error}")))?;
    let event_id = parse_id(&stored.id)
        .ok_or_else(|| malformed(stored, "identifier is not a UUID".to_owned()))?;
    let field = |name: &str| -> Result<Id, DeliveryError> {
        payload
            .get(name)
            .and_then(Value::as_str)
            .and_then(parse_id)
            .ok_or_else(|| malformed(stored, format!("field {name:?} is not an identifier")))
    };
    let text = |name: &str| -> Result<&str, DeliveryError> {
        payload
            .get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| malformed(stored, format!("field {name:?} is not text")))
    };
    let role = |text: &str| {
        role_from_text(text).map_err(|_| malformed(stored, format!("unknown role {text:?}")))
    };
    let event = match stored.kind.as_str() {
        "ProjectCreated" => ProjectEvent::ProjectCreated {
            event_id,
            project_id: ProjectId::new(field("project_id")?),
            organization_id: ProjectOrganizationId::new(field("organization_id")?),
            key: ProjectKey::new(text("key")?)
                .map_err(|_| malformed(stored, "project key is not valid".to_owned()))?,
            name: ProjectName::new(text("name")?)
                .map_err(|_| malformed(stored, "project name is not valid".to_owned()))?,
            template: text("template").and_then(|text| {
                template_from_text(text)
                    .map_err(|_| malformed(stored, format!("unknown template {text:?}")))
            })?,
            language: match payload.get("language") {
                None => Language::Spanish,
                Some(value) => value
                    .as_str()
                    .and_then(|tag| tag.parse().ok())
                    .ok_or_else(|| malformed(stored, "unknown language".to_owned()))?,
            },
            account_id: ProjectAccountId::new(field("account_id")?),
            occurred_at: stored.occurred_at,
        },
        "MemberAdded" => ProjectEvent::MemberAdded {
            event_id,
            project_id: ProjectId::new(field("project_id")?),
            account_id: ProjectAccountId::new(field("account_id")?),
            role: role(text("role")?)?,
            added_by: ProjectAccountId::new(field("added_by")?),
            occurred_at: stored.occurred_at,
        },
        "MemberRoleChanged" => ProjectEvent::MemberRoleChanged {
            event_id,
            project_id: ProjectId::new(field("project_id")?),
            account_id: ProjectAccountId::new(field("account_id")?),
            role: role(text("role")?)?,
            changed_by: ProjectAccountId::new(field("changed_by")?),
            occurred_at: stored.occurred_at,
        },
        "MemberRemoved" => ProjectEvent::MemberRemoved {
            event_id,
            project_id: ProjectId::new(field("project_id")?),
            account_id: ProjectAccountId::new(field("account_id")?),
            removed_by: ProjectAccountId::new(field("removed_by")?),
            occurred_at: stored.occurred_at,
        },
        other => {
            return Err(malformed(
                stored,
                format!("no decoder for project event kind {other:?}"),
            ));
        }
    };
    Ok(PendingEvent {
        id: event_id,
        event,
        attempts: 0,
    })
}

/// Decodes a stored sprint event. Only the kinds a subscriber asks for have
/// a decoder: `SprintClosed`, for the reaction of issues that moves the
/// unfinished issues of the sprint (E6-3, D56). Any other kind is an error,
/// never a panic.
pub(crate) fn decode_sprint_event(
    stored: &StoredEvent,
) -> Result<PendingEvent<SprintEvent>, DeliveryError> {
    let payload: Value = serde_json::from_str(&stored.payload)
        .map_err(|error| malformed(stored, format!("payload is not JSON: {error}")))?;
    let event_id = parse_id(&stored.id)
        .ok_or_else(|| malformed(stored, "identifier is not a UUID".to_owned()))?;
    let field = |name: &str| -> Result<Id, DeliveryError> {
        payload
            .get(name)
            .and_then(Value::as_str)
            .and_then(parse_id)
            .ok_or_else(|| malformed(stored, format!("field {name:?} is not an identifier")))
    };
    let event = match stored.kind.as_str() {
        "SprintClosed" => {
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                // Not checked again: the reaction does not use the name, and
                // a rule of names changed since must not stop the delivery.
                .map(SprintName::stored)
                .ok_or_else(|| malformed(stored, "field \"name\" is not text".to_owned()))?;
            let revision = payload
                .get("revision")
                .and_then(Value::as_u64)
                .ok_or_else(|| malformed(stored, "field \"revision\" is not one".to_owned()))?;
            let move_to = match payload.get("move_to") {
                None | Some(Value::Null) => None,
                Some(_) => Some(SprintId::new(field("move_to")?)),
            };
            SprintEvent::SprintClosed {
                event_id,
                organization_id: PlanningOrganizationId::new(field("organization_id")?),
                project_id: PlanningProjectId::new(field("project_id")?),
                sprint_id: SprintId::new(field("sprint_id")?),
                revision,
                name,
                move_to,
                account_id: PlanningAccountId::new(field("account_id")?),
                occurred_at: stored.occurred_at,
            }
        }
        other => {
            return Err(malformed(
                stored,
                format!("no decoder for sprint event kind {other:?}"),
            ));
        }
    };
    Ok(PendingEvent {
        id: event_id,
        event,
        attempts: 0,
    })
}

/// Decodes a stored version event: only `VersionReleased` has a decoder, for
/// the reaction of issues that moves its open issues (E7-1, D84), as
/// [`decode_sprint_event`] does.
pub(crate) fn decode_version_event(
    stored: &StoredEvent,
) -> Result<PendingEvent<VersionEvent>, DeliveryError> {
    let payload: Value = serde_json::from_str(&stored.payload)
        .map_err(|error| malformed(stored, format!("payload is not JSON: {error}")))?;
    let event_id = parse_id(&stored.id)
        .ok_or_else(|| malformed(stored, "identifier is not a UUID".to_owned()))?;
    let field = |name: &str| -> Result<Id, DeliveryError> {
        payload
            .get(name)
            .and_then(Value::as_str)
            .and_then(parse_id)
            .ok_or_else(|| malformed(stored, format!("field {name:?} is not an identifier")))
    };
    let event = match stored.kind.as_str() {
        "VersionReleased" => {
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                // Not checked again: the reaction does not use the name, and
                // a rule of names changed since must not stop the delivery.
                .map(VersionName::stored)
                .ok_or_else(|| malformed(stored, "field \"name\" is not text".to_owned()))?;
            let revision = payload
                .get("revision")
                .and_then(Value::as_u64)
                .ok_or_else(|| malformed(stored, "field \"revision\" is not one".to_owned()))?;
            let move_to = match payload.get("move_to") {
                None | Some(Value::Null) => None,
                Some(_) => Some(VersionId::new(field("move_to")?)),
            };
            VersionEvent::VersionReleased {
                event_id,
                organization_id: PlanningOrganizationId::new(field("organization_id")?),
                project_id: PlanningProjectId::new(field("project_id")?),
                version_id: VersionId::new(field("version_id")?),
                revision,
                name,
                move_to,
                account_id: PlanningAccountId::new(field("account_id")?),
                occurred_at: stored.occurred_at,
            }
        }
        other => {
            return Err(malformed(
                stored,
                format!("no decoder for version event kind {other:?}"),
            ));
        }
    };
    Ok(PendingEvent {
        id: event_id,
        event,
        attempts: 0,
    })
}

/// Decodes a stored workflow event. Only the kinds a subscriber asks for
/// have a decoder: `StatusRetiring`, for the reaction that ends a removal
/// left halfway (D42). Any other kind is an error, never a panic.
pub(crate) fn decode_workflow_event(
    stored: &StoredEvent,
) -> Result<PendingEvent<WorkflowEvent>, DeliveryError> {
    let payload: Value = serde_json::from_str(&stored.payload)
        .map_err(|error| malformed(stored, format!("payload is not JSON: {error}")))?;
    let event_id = parse_id(&stored.id)
        .ok_or_else(|| malformed(stored, "identifier is not a UUID".to_owned()))?;
    let field = |name: &str| -> Result<Id, DeliveryError> {
        payload
            .get(name)
            .and_then(Value::as_str)
            .and_then(parse_id)
            .ok_or_else(|| malformed(stored, format!("field {name:?} is not an identifier")))
    };
    let event = match stored.kind.as_str() {
        "StatusRetiring" => {
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| malformed(stored, "field \"name\" is not text".to_owned()))?;
            let mark = payload
                .get("mark")
                .and_then(Value::as_u64)
                .and_then(|mark| u32::try_from(mark).ok())
                .ok_or_else(|| malformed(stored, "field \"mark\" is not a revision".to_owned()))?;
            WorkflowEvent::StatusRetiring {
                event_id,
                project_id: WorkflowProjectId::new(field("project_id")?),
                status_id: StatusId::new(field("status_id")?),
                name: StatusName::new(name)
                    .map_err(|_| malformed(stored, "status name is not valid".to_owned()))?,
                mark: RetirementMark::new(mark),
                account_id: WorkflowAccountId::new(field("account_id")?),
                occurred_at: stored.occurred_at,
            }
        }
        other => {
            return Err(malformed(
                stored,
                format!("no decoder for workflow event kind {other:?}"),
            ));
        }
    };
    Ok(PendingEvent {
        id: event_id,
        event,
        attempts: 0,
    })
}

fn parse_id(text: &str) -> Option<Id> {
    text.parse().ok()
}

fn malformed(stored: &StoredEvent, reason: String) -> DeliveryError {
    delivery_error(format!(
        "stored event {} ({}) is malformed: {reason}",
        stored.id, stored.kind
    ))
}

/// Decodes a stored issue event for the subscribers of issues (E9-1).
pub(crate) fn decode_issue_event(
    stored: &StoredEvent,
) -> Result<PendingEvent<IssueEvent>, DeliveryError> {
    let event = crate::event_row::decode_issue_event(
        &stored.kind,
        &stored.id,
        &stored.payload,
        stored.occurred_at,
    )
    .map_err(|error| malformed(stored, error.message))?;
    Ok(PendingEvent {
        id: event.id(),
        event,
        attempts: 0,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::event_row::{event_row, project_event_row};
    use ceiba_projects::domain::ProjectTemplate;

    #[test]
    fn every_template_reads_back() {
        for template in [
            ProjectTemplate::Scrum,
            ProjectTemplate::Kanban,
            ProjectTemplate::BugTracking,
        ] {
            let mut event = project_created(Language::Spanish);
            if let ProjectEvent::ProjectCreated { template: of, .. } = &mut event {
                *of = template;
            }
            let decoded = decode_project_event(&stored_project_event(&event)).unwrap();
            assert_eq!(decoded.event, event);
        }
    }

    fn project_created(language: Language) -> ProjectEvent {
        ProjectEvent::ProjectCreated {
            event_id: new_id(),
            project_id: ProjectId::new(new_id()),
            organization_id: ProjectOrganizationId::new(new_id()),
            key: ProjectKey::new("APP").unwrap(),
            name: ProjectName::new("Aplicación móvil").unwrap(),
            template: ProjectTemplate::Scrum,
            language,
            account_id: ProjectAccountId::new(new_id()),
            occurred_at: now(),
        }
    }

    #[test]
    fn a_closed_sprint_reads_back_with_where_its_issues_go() {
        use crate::event_row::sprint_event_row;
        for move_to in [None, Some(SprintId::new(new_id()))] {
            let event = SprintEvent::SprintClosed {
                event_id: new_id(),
                organization_id: PlanningOrganizationId::new(new_id()),
                project_id: PlanningProjectId::new(new_id()),
                sprint_id: SprintId::new(new_id()),
                revision: 3,
                name: SprintName::new("Sprint 1").unwrap(),
                move_to,
                account_id: PlanningAccountId::new(new_id()),
                occurred_at: now(),
            };
            let row = sprint_event_row(&event);
            let stored = StoredEvent {
                id: row.id,
                kind: row.kind.to_owned(),
                payload: row.payload,
                occurred_at: row.occurred_at,
            };
            let decoded = decode_sprint_event(&stored).unwrap();
            assert_eq!(decoded.id, event.id());
            assert_eq!(decoded.event, event);
        }
    }

    #[test]
    fn a_released_version_reads_back_with_where_its_issues_go() {
        use crate::event_row::version_event_row;
        for move_to in [None, Some(VersionId::new(new_id()))] {
            let event = VersionEvent::VersionReleased {
                event_id: new_id(),
                organization_id: PlanningOrganizationId::new(new_id()),
                project_id: PlanningProjectId::new(new_id()),
                version_id: VersionId::new(new_id()),
                revision: 3,
                // Longer than the rules allow now: an old event is still read.
                name: VersionName::stored(&"x".repeat(VersionName::MAX_CHARS + 1)),
                move_to,
                account_id: PlanningAccountId::new(new_id()),
                occurred_at: now(),
            };
            let row = version_event_row(&event);
            let stored = StoredEvent {
                id: row.id,
                kind: row.kind.to_owned(),
                payload: row.payload,
                occurred_at: row.occurred_at,
            };
            let decoded = decode_version_event(&stored).unwrap();
            assert_eq!(decoded.id, event.id());
            assert_eq!(decoded.event, event);
        }
    }

    #[test]
    fn a_closed_sprint_reads_back_whatever_the_rules_of_names_are_now() {
        use crate::event_row::sprint_event_row;
        let event = SprintEvent::SprintClosed {
            event_id: new_id(),
            organization_id: PlanningOrganizationId::new(new_id()),
            project_id: PlanningProjectId::new(new_id()),
            sprint_id: SprintId::new(new_id()),
            revision: 3,
            name: SprintName::stored(&"x".repeat(SprintName::MAX_CHARS + 1)),
            move_to: None,
            account_id: PlanningAccountId::new(new_id()),
            occurred_at: now(),
        };
        let row = sprint_event_row(&event);
        let stored = StoredEvent {
            id: row.id,
            kind: row.kind.to_owned(),
            payload: row.payload,
            occurred_at: row.occurred_at,
        };
        assert_eq!(decode_sprint_event(&stored).unwrap().event, event);
    }

    fn stored_project_event(event: &ProjectEvent) -> StoredEvent {
        let row = project_event_row(event);
        StoredEvent {
            id: row.id,
            kind: row.kind.to_owned(),
            payload: row.payload,
            occurred_at: row.occurred_at,
        }
    }

    #[test]
    fn a_retiring_status_survives_a_round_trip() {
        use crate::event_row::workflow_event_row;
        let event = WorkflowEvent::StatusRetiring {
            event_id: new_id(),
            project_id: WorkflowProjectId::new(new_id()),
            status_id: StatusId::new(new_id()),
            name: StatusName::new("En revisión").unwrap(),
            mark: RetirementMark::new(7),
            account_id: WorkflowAccountId::new(new_id()),
            occurred_at: now(),
        };
        let row = workflow_event_row(&event);
        let stored = StoredEvent {
            id: row.id,
            kind: row.kind.to_owned(),
            payload: row.payload,
            occurred_at: row.occurred_at,
        };
        let decoded = decode_workflow_event(&stored).unwrap();
        assert_eq!(decoded.id, event.id());
        assert_eq!(decoded.event, event);
        // A kind no subscriber asks for has no decoder.
        let other = StoredEvent {
            kind: "StatusRenamed".to_owned(),
            ..stored
        };
        assert!(decode_workflow_event(&other).is_err());
    }

    #[test]
    fn a_project_creation_survives_a_round_trip_in_either_language() {
        for language in [Language::Spanish, Language::English] {
            let event = project_created(language);
            let decoded = decode_project_event(&stored_project_event(&event)).unwrap();
            assert_eq!(decoded.id, event.id());
            assert_eq!(decoded.event, event);
        }
    }

    #[test]
    fn the_membership_events_survive_a_round_trip() {
        use ceiba_projects::domain::Role;
        let (project, account, admin) = (
            ProjectId::new(new_id()),
            ProjectAccountId::new(new_id()),
            ProjectAccountId::new(new_id()),
        );
        for event in [
            ProjectEvent::MemberAdded {
                event_id: new_id(),
                project_id: project,
                account_id: account,
                role: Role::Member,
                added_by: admin,
                occurred_at: now(),
            },
            ProjectEvent::MemberRoleChanged {
                event_id: new_id(),
                project_id: project,
                account_id: account,
                role: Role::ReadOnly,
                changed_by: admin,
                occurred_at: now(),
            },
            ProjectEvent::MemberRemoved {
                event_id: new_id(),
                project_id: project,
                account_id: account,
                removed_by: admin,
                occurred_at: now(),
            },
        ] {
            let decoded = decode_project_event(&stored_project_event(&event)).unwrap();
            assert_eq!(decoded.id, event.id());
            assert_eq!(decoded.event, event);
        }
        // An unknown role is malformed.
        let event = ProjectEvent::MemberAdded {
            event_id: new_id(),
            project_id: project,
            account_id: account,
            role: Role::Admin,
            added_by: admin,
            occurred_at: now(),
        };
        let mut stored = stored_project_event(&event);
        let mut payload: Value = serde_json::from_str(&stored.payload).unwrap();
        payload["role"] = Value::from("owner");
        stored.payload = payload.to_string();
        assert!(decode_project_event(&stored).is_err());
    }

    #[test]
    fn a_project_creation_stored_without_language_reads_as_spanish() {
        let mut stored = stored_project_event(&project_created(Language::English));
        let mut payload: Value = serde_json::from_str(&stored.payload).unwrap();
        payload.as_object_mut().unwrap().remove("language");
        stored.payload = payload.to_string();
        let ProjectEvent::ProjectCreated { language, .. } =
            decode_project_event(&stored).unwrap().event
        else {
            panic!("expected a project creation");
        };
        assert_eq!(language, Language::Spanish);
        // An unknown language is malformed, not Spanish.
        payload["language"] = Value::from("fr");
        stored.payload = payload.to_string();
        assert!(decode_project_event(&stored).is_err());
    }

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-16T15:00:00.123Z").unwrap()
    }

    fn new_id() -> Id {
        Id::new_v7(now())
    }

    fn round_trip(event: IdentityEvent) {
        let row = event_row(&event);
        let stored = StoredEvent {
            id: row.id,
            kind: row.kind.to_owned(),
            payload: row.payload,
            occurred_at: row.occurred_at,
        };
        let decoded = decode_identity_event(&stored).unwrap();
        assert_eq!(decoded.id, event.id());
        assert_eq!(decoded.event, event);
    }

    fn account() -> AccountId {
        AccountId::new(new_id())
    }

    #[test]
    fn an_organization_founded_event_survives_the_row() {
        round_trip(IdentityEvent::OrganizationFounded {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            name: OrganizationName::new("Ceiba").unwrap(),
            account_id: account(),
            occurred_at: now(),
        });
    }

    #[test]
    fn a_member_joined_event_survives_the_row() {
        round_trip(IdentityEvent::MemberJoinedOrganization {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            account_id: account(),
            occurred_at: now(),
        });
    }

    #[test]
    fn a_member_left_event_survives_the_row() {
        round_trip(IdentityEvent::MemberLeft {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            account_id: account(),
            occurred_at: now(),
        });
    }

    #[test]
    fn a_member_expelled_event_survives_the_row() {
        round_trip(IdentityEvent::MemberExpelled {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            account_id: account(),
            expelled_by: account(),
            occurred_at: now(),
        });
    }

    #[test]
    fn a_member_readmitted_event_survives_the_row() {
        round_trip(IdentityEvent::MemberReadmitted {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            account_id: account(),
            readmitted_by: account(),
            occurred_at: now(),
        });
    }

    #[test]
    fn a_role_changed_event_survives_the_row() {
        for role in [
            ceiba_identity::domain::OrganizationRole::Admin,
            ceiba_identity::domain::OrganizationRole::Member,
        ] {
            round_trip(IdentityEvent::OrganizationRoleChanged {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                account_id: account(),
                role,
                changed_by: account(),
                occurred_at: now(),
            });
        }
    }

    #[test]
    fn the_activation_events_survive_the_row() {
        for organization_ids in [
            vec![],
            vec![OrganizationId::new(new_id()), OrganizationId::new(new_id())],
        ] {
            round_trip(IdentityEvent::AccountDeactivated {
                event_id: new_id(),
                account_id: account(),
                organization_ids: organization_ids.clone(),
                occurred_at: now(),
            });
            round_trip(IdentityEvent::AccountReactivated {
                event_id: new_id(),
                account_id: account(),
                organization_ids,
                occurred_at: now(),
            });
        }
    }

    #[test]
    fn an_activation_event_with_malformed_organizations_is_an_error() {
        let one = new_id().to_string();
        for organizations in [
            "",
            r#", "organization_ids": "x""#,
            r#", "organization_ids": ["x"]"#,
        ] {
            let payload = format!(r#"{{"account_id": "{one}"{organizations}}}"#);
            for kind in ["AccountDeactivated", "AccountReactivated"] {
                let error = decode_identity_event(&stored(kind, &payload)).unwrap_err();
                assert!(error.message.contains("organization_ids"), "{error:?}");
            }
        }
    }

    fn stored(kind: &str, payload: &str) -> StoredEvent {
        StoredEvent {
            id: new_id().to_string(),
            kind: kind.to_owned(),
            payload: payload.to_owned(),
            occurred_at: now(),
        }
    }

    #[test]
    fn a_kind_with_no_decoder_is_an_error() {
        let error = decode_identity_event(&stored("AccountRegistered", "{}")).unwrap_err();
        assert!(error.message.contains("AccountRegistered"));
    }

    #[test]
    fn a_malformed_payload_is_an_error() {
        for payload in [
            "not json",
            "{}",
            r#"{"organization_id": 7, "account_id": "x"}"#,
            r#"{"organization_id": "nope", "account_id": "nope"}"#,
        ] {
            assert!(decode_identity_event(&stored("MemberJoinedOrganization", payload)).is_err());
        }
        // A well-formed payload with a missing field.
        let one = new_id().to_string();
        let payload = format!(r#"{{"organization_id": "{one}", "account_id": "{one}"}}"#);
        assert!(decode_identity_event(&stored("MemberExpelled", &payload)).is_err());
        // An invalid identifier of the event itself.
        let mut bad_id = stored("MemberJoinedOrganization", &payload);
        bad_id.id = "nope".to_owned();
        assert!(decode_identity_event(&bad_id).is_err());
    }
}
