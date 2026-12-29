//! How a row of `change_event` becomes an entry of the activity of a
//! project (E10-2, D96), or a change its reports count (E10-1, D97), shared
//! by both engines.

use std::str::FromStr;

use ceiba_insights::application::ports::StorageError;
use ceiba_insights::domain::{
    AccountId, Activity, BoardMode, Change, Happening, IssueId, IssueRef, IssueType, ProjectChange,
    Role, SprintId, SprintPlan, Status, StatusGroup, StatusId,
};
use ceiba_kernel::{Id, Timestamp};
use serde_json::Value;

use crate::error::insights_storage_error;

/// The kinds of event the activity tells, as a JSON array: both engines read
/// it in the query. [`Happening`] says what is left out and why.
pub(crate) const ACTIVITY_KINDS: &str = r#"[
    "ProjectCreated", "ProjectEdited", "ProjectRulesChanged",
    "MemberAdded", "MemberRoleChanged", "MemberRemoved",
    "StatusAdded", "StatusRenamed", "StatusCategoryChanged", "StatusRemoved",
    "BoardModeChanged",
    "IssueCreated", "IssueFieldChanged", "IssueTransitioned", "CommentAdded",
    "AttachmentAdded", "AttachmentRemoved", "IssueDeleted",
    "SprintCreated", "SprintEdited", "SprintStarted", "SprintClosed",
    "VersionCreated", "VersionEdited", "VersionReleased"
]"#;

/// The kinds of event the reports count (E10-1, D97), as a JSON array.
pub(crate) const REPORT_KINDS: &str = r#"[
    "WorkflowCreated", "StatusAdded", "StatusRenamed", "StatusCategoryChanged",
    "StatusesReordered", "BoardColumnsConfigured", "StatusRemoved",
    "IssueCreated", "IssueTransitioned", "IssueFieldChanged", "IssueDeleted",
    "SprintStarted", "SprintEdited", "SprintClosed"
]"#;

/// The fields of an issue they count, as a JSON array.
pub(crate) const REPORT_FIELDS: &str = r#"["points", "sprint", "assignee"]"#;

/// The values of a row, after dialect-specific column reads.
pub(crate) struct ActivityColumns {
    pub id: String,
    pub kind: String,
    /// JSON text.
    pub payload: String,
    pub occurred_at: Timestamp,
    /// The number of its issue, which only its creation and its deletion
    /// carry.
    pub issue_number: Option<i64>,
}

/// The fields of a payload, or an error that names the event and the field,
/// never what it says: it reaches the logs.
struct Payload<'a> {
    event: &'a str,
    value: Value,
}

impl Payload<'_> {
    fn invalid(&self, what: &str) -> StorageError {
        insights_storage_error(format!("stored event {}: {what} is not valid", self.event))
    }

    fn text(&self, field: &str) -> Result<String, StorageError> {
        self.value
            .get(field)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| self.invalid(field))
    }

    fn optional_text(&self, field: &str) -> Result<Option<String>, StorageError> {
        match self.value.get(field) {
            None | Some(Value::Null) => Ok(None),
            Some(_) => self.text(field).map(Some),
        }
    }

    fn parsed<T: FromStr>(&self, field: &str) -> Result<T, StorageError> {
        self.text(field)?.parse().map_err(|_| self.invalid(field))
    }

    fn optional<T: FromStr>(&self, field: &str) -> Result<Option<T>, StorageError> {
        self.optional_text(field)?
            .map(|text| text.parse().map_err(|_| self.invalid(field)))
            .transpose()
    }

    fn id(&self, field: &str) -> Result<Id, StorageError> {
        self.parsed(field)
    }

    fn list(&self, field: &str) -> Result<&Vec<Value>, StorageError> {
        self.value
            .get(field)
            .and_then(Value::as_array)
            .ok_or_else(|| self.invalid(field))
    }

    fn account(&self, field: &str) -> Result<AccountId, StorageError> {
        self.id(field).map(AccountId::new)
    }

    fn role(&self) -> Result<Role, StorageError> {
        match self.text("role")?.as_str() {
            "admin" => Ok(Role::Admin),
            "member" => Ok(Role::Member),
            "read_only" => Ok(Role::ReadOnly),
            _ => Err(self.invalid("role")),
        }
    }

    fn group(&self) -> Result<StatusGroup, StorageError> {
        match self.text("category")?.as_str() {
            "to_do" => Ok(StatusGroup::ToDo),
            "in_progress" => Ok(StatusGroup::InProgress),
            "done" => Ok(StatusGroup::Done),
            _ => Err(self.invalid("category")),
        }
    }

    fn board_mode(&self) -> Result<BoardMode, StorageError> {
        match self.text("mode")?.as_str() {
            "sprint" => Ok(BoardMode::Sprint),
            "kanban" => Ok(BoardMode::Kanban),
            _ => Err(self.invalid("mode")),
        }
    }

    fn issue_type(&self) -> Result<IssueType, StorageError> {
        match self.text("type")?.as_str() {
            "epic" => Ok(IssueType::Epic),
            "story" => Ok(IssueType::Story),
            "task" => Ok(IssueType::Task),
            "bug" => Ok(IssueType::Bug),
            "subtask" => Ok(IssueType::Subtask),
            _ => Err(self.invalid("type")),
        }
    }
}

/// A row that does not read is a storage error.
pub(crate) fn activity_from_columns(columns: &ActivityColumns) -> Result<Activity, StorageError> {
    let value = serde_json::from_str(&columns.payload)
        .map_err(|_| insights_storage_error(format!("stored event {}: not JSON", columns.id)))?;
    let payload = Payload {
        event: &columns.id,
        value,
    };
    let name = || payload.text("name");
    let issue = || {
        let number = columns
            .issue_number
            .and_then(|number| u32::try_from(number).ok())
            .ok_or_else(|| payload.invalid("the number of its issue"))?;
        Ok::<_, StorageError>(IssueRef {
            id: IssueId::new(payload.id("issue_id")?),
            number,
        })
    };
    // Who did it is `account_id`, except where that is whom it was done to.
    let mut by = "account_id";
    let what = match columns.kind.as_str() {
        "ProjectCreated" => Happening::ProjectCreated,
        "ProjectEdited" => {
            by = "edited_by";
            Happening::ProjectEdited
        }
        "ProjectRulesChanged" => {
            by = "changed_by";
            Happening::ProjectRulesChanged
        }
        "MemberAdded" => {
            by = "added_by";
            Happening::MemberAdded {
                account: payload.account("account_id")?,
                role: payload.role()?,
            }
        }
        "MemberRoleChanged" => {
            by = "changed_by";
            Happening::MemberRoleChanged {
                account: payload.account("account_id")?,
                role: payload.role()?,
            }
        }
        "MemberRemoved" => {
            by = "removed_by";
            Happening::MemberRemoved {
                account: payload.account("account_id")?,
            }
        }
        "StatusAdded" => Happening::StatusAdded { name: name()? },
        "StatusRenamed" => Happening::StatusRenamed {
            from: payload.text("from")?,
            to: payload.text("to")?,
        },
        "StatusCategoryChanged" => Happening::StatusRegrouped {
            name: name()?,
            group: payload.group()?,
        },
        "StatusRemoved" => Happening::StatusRemoved { name: name()? },
        "BoardModeChanged" => Happening::BoardModeChanged {
            mode: payload.board_mode()?,
        },
        "IssueCreated" => Happening::IssueCreated {
            issue: issue()?,
            issue_type: payload.issue_type()?,
            title: payload.text("title")?,
        },
        "IssueFieldChanged" => {
            let field = payload.text("field")?;
            // The description never shows its values, even if an older row
            // stored them (D45).
            let (old, new) = if field == "description" {
                (None, None)
            } else {
                (
                    payload.optional_text("old_value")?,
                    payload.optional_text("new_value")?,
                )
            };
            Happening::IssueChanged {
                issue: issue()?,
                field,
                old,
                new,
            }
        }
        "IssueTransitioned" => Happening::IssueMoved {
            issue: issue()?,
            from: payload.text("from_status_name")?,
            to: payload.text("to_status_name")?,
        },
        "CommentAdded" => Happening::IssueCommented { issue: issue()? },
        "AttachmentAdded" => Happening::FileAttached {
            issue: issue()?,
            file_name: payload.text("file_name")?,
        },
        "AttachmentRemoved" => Happening::FileRemoved {
            issue: issue()?,
            file_name: payload.text("file_name")?,
        },
        "IssueDeleted" => Happening::IssueDeleted {
            issue: issue()?,
            title: payload.text("title")?,
        },
        "SprintCreated" => Happening::SprintCreated { name: name()? },
        "SprintEdited" => Happening::SprintEdited { name: name()? },
        "SprintStarted" => Happening::SprintStarted { name: name()? },
        "SprintClosed" => Happening::SprintClosed { name: name()? },
        "VersionCreated" => Happening::VersionCreated { name: name()? },
        "VersionEdited" => Happening::VersionEdited { name: name()? },
        "VersionReleased" => Happening::VersionReleased { name: name()? },
        _ => return Err(payload.invalid("its kind")),
    };
    Ok(Activity {
        id: columns
            .id
            .parse()
            .map_err(|_| payload.invalid("its identifier"))?,
        actor: payload.account(by)?,
        at: columns.occurred_at,
        what,
    })
}

/// A change the reports count, from its event. A row that does not read is a
/// storage error.
pub(crate) fn change_from_columns(
    id: &str,
    kind: &str,
    payload: &str,
    occurred_at: Timestamp,
) -> Result<ProjectChange, StorageError> {
    let value = serde_json::from_str(payload)
        .map_err(|_| insights_storage_error(format!("stored event {id}: not JSON")))?;
    let payload = Payload { event: id, value };
    let issue = || payload.id("issue_id").map(IssueId::new);
    let status = |field| payload.id(field).map(StatusId::new);
    let sprint = || payload.id("sprint_id").map(SprintId::new);
    let plan = || {
        Ok::<_, StorageError>(SprintPlan {
            name: payload.text("name")?,
            // One that is only planned may have none; the reports look only
            // at those that started.
            end: payload.optional_text("end_date")?.unwrap_or_default(),
        })
    };
    let what = match kind {
        "WorkflowCreated" => {
            let statuses = payload.list("statuses")?.iter().map(|status| {
                let status = Payload {
                    event: id,
                    value: status.clone(),
                };
                Ok(Status {
                    id: StatusId::new(status.id("status_id")?),
                    name: status.text("name")?,
                    group: status.group()?,
                })
            });
            Change::WorkflowCreated(statuses.collect::<Result<_, StorageError>>()?)
        }
        "StatusAdded" => Change::StatusAdded(Status {
            id: status("status_id")?,
            name: payload.text("name")?,
            group: payload.group()?,
        }),
        "StatusRenamed" => Change::StatusRenamed {
            status: status("status_id")?,
            name: payload.text("to")?,
        },
        "StatusCategoryChanged" => Change::StatusRegrouped {
            status: status("status_id")?,
            group: payload.group()?,
        },
        "StatusesReordered" => {
            let order = payload.list("order")?.iter().map(|status| {
                let id = status.as_str().and_then(|status| status.parse().ok());
                id.map(StatusId::new)
                    .ok_or_else(|| payload.invalid("order"))
            });
            Change::StatusesReordered(order.collect::<Result<_, _>>()?)
        }
        // Configuring the columns may order the statuses too (D98).
        "BoardColumnsConfigured" => {
            let mut order = Vec::new();
            for column in payload.list("columns")? {
                let statuses = column.get("statuses").and_then(Value::as_array);
                for status in statuses.ok_or_else(|| payload.invalid("columns"))? {
                    let id = status.as_str().and_then(|status| status.parse().ok());
                    order.push(StatusId::new(id.ok_or_else(|| payload.invalid("columns"))?));
                }
            }
            Change::StatusesReordered(order)
        }
        "StatusRemoved" => Change::StatusRemoved(status("status_id")?),
        "IssueCreated" => Change::IssueCreated {
            issue: issue()?,
            issue_type: payload.issue_type()?,
            status: status("status_id")?,
        },
        "IssueTransitioned" => Change::IssueMoved {
            issue: issue()?,
            to: status("to_status_id")?,
        },
        "IssueFieldChanged" => match payload.text("field")?.as_str() {
            "points" => Change::IssueEstimated {
                issue: issue()?,
                points: payload.optional("new_value")?,
            },
            "sprint" => Change::IssuePlanned {
                issue: issue()?,
                sprint: payload.optional("new_value")?.map(SprintId::new),
            },
            "assignee" => Change::IssueAssigned {
                issue: issue()?,
                assignee: payload.optional("new_value")?.map(AccountId::new),
            },
            _ => return Err(payload.invalid("field")),
        },
        "IssueDeleted" => Change::IssueDeleted(issue()?),
        "SprintStarted" => Change::SprintStarted {
            sprint: sprint()?,
            plan: plan()?,
        },
        "SprintEdited" => Change::SprintEdited {
            sprint: sprint()?,
            plan: plan()?,
        },
        "SprintClosed" => Change::SprintClosed(sprint()?),
        _ => return Err(payload.invalid("its kind")),
    };
    Ok(ProjectChange {
        at: occurred_at,
        what,
    })
}

/// Every kind the activity tells, from the event its module writes to what
/// is read back.
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_issues::domain as issues;
    use ceiba_kernel::{Id, Language, Timestamp};
    use ceiba_planning::domain as planning;
    use ceiba_projects::domain as projects;
    use ceiba_workflow::domain as workflow;

    use super::{
        ACTIVITY_KINDS, ActivityColumns, REPORT_FIELDS, REPORT_KINDS, activity_from_columns,
        change_from_columns,
    };
    use crate::event_row::{
        EventRow, issue_event_row, project_event_row, sprint_event_row, version_event_row,
        workflow_event_row,
    };
    use ceiba_insights::domain::{
        AccountId, BoardMode, Change, Happening, IssueId, IssueRef, IssueType, Role, SprintId,
        SprintPlan, Status, StatusGroup, StatusId,
    };

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-12-29T10:00:00.123Z").unwrap()
    }

    fn new_id() -> Id {
        Id::new_v7(now())
    }

    /// Reads the row back, checking who did it, and gives its kind and what
    /// happened.
    fn read(row: EventRow, actor: Id, number: Option<i64>) -> (&'static str, Happening) {
        let entry = activity_from_columns(&ActivityColumns {
            id: row.id.clone(),
            kind: row.kind.to_owned(),
            payload: row.payload,
            occurred_at: row.occurred_at,
            issue_number: number,
        })
        .unwrap();
        assert_eq!(entry.id.to_string(), row.id);
        assert_eq!(entry.at, now());
        assert_eq!(entry.actor, AccountId::new(actor), "{}", row.kind);
        (row.kind, entry.what)
    }

    fn of_projects(actor: Id) -> Vec<((&'static str, Happening), Happening)> {
        let (event_id, occurred_at) = (new_id(), now());
        let project_id = projects::ProjectId::new(new_id());
        let organization_id = projects::OrganizationId::new(new_id());
        let person = new_id();
        let account_id = projects::AccountId::new(person);
        let by = projects::AccountId::new(actor);
        let account = AccountId::new(person);
        let key = projects::ProjectKey::new("APP").unwrap();
        let name = projects::ProjectName::new("Aplicación").unwrap();
        [
            (
                projects::ProjectEvent::ProjectCreated {
                    event_id,
                    project_id,
                    organization_id,
                    key: key.clone(),
                    name: name.clone(),
                    template: projects::ProjectTemplate::Scrum,
                    language: Language::Spanish,
                    account_id: by,
                    occurred_at,
                },
                Happening::ProjectCreated,
            ),
            (
                projects::ProjectEvent::ProjectEdited {
                    event_id,
                    project_id,
                    previous_key: key.clone(),
                    key,
                    name,
                    description: None,
                    edited_by: by,
                    occurred_at,
                },
                Happening::ProjectEdited,
            ),
            (
                projects::ProjectEvent::ProjectRulesChanged {
                    event_id,
                    project_id,
                    rules: projects::ProjectRules::default(),
                    changed_by: by,
                    occurred_at,
                },
                Happening::ProjectRulesChanged,
            ),
            (
                projects::ProjectEvent::MemberAdded {
                    event_id,
                    project_id,
                    account_id,
                    role: projects::Role::ReadOnly,
                    added_by: by,
                    occurred_at,
                },
                Happening::MemberAdded {
                    account,
                    role: Role::ReadOnly,
                },
            ),
            (
                projects::ProjectEvent::MemberRoleChanged {
                    event_id,
                    project_id,
                    account_id,
                    role: projects::Role::Admin,
                    changed_by: by,
                    occurred_at,
                },
                Happening::MemberRoleChanged {
                    account,
                    role: Role::Admin,
                },
            ),
            (
                projects::ProjectEvent::MemberRemoved {
                    event_id,
                    project_id,
                    account_id,
                    removed_by: by,
                    occurred_at,
                },
                Happening::MemberRemoved { account },
            ),
        ]
        .into_iter()
        .map(|(event, expected)| (read(project_event_row(&event), actor, None), expected))
        .collect()
    }

    fn of_workflow(actor: Id) -> Vec<((&'static str, Happening), Happening)> {
        let (event_id, occurred_at) = (new_id(), now());
        let project_id = workflow::ProjectId::new(new_id());
        let status_id = workflow::StatusId::new(new_id());
        let account_id = workflow::AccountId::new(actor);
        let status = |name| workflow::StatusName::new(name).unwrap();
        let name = "En revisión".to_owned();
        [
            (
                workflow::WorkflowEvent::StatusAdded {
                    event_id,
                    project_id,
                    status_id,
                    name: status("En revisión"),
                    category: workflow::StatusCategory::InProgress,
                    account_id,
                    occurred_at,
                },
                Happening::StatusAdded { name: name.clone() },
            ),
            (
                workflow::WorkflowEvent::BoardModeChanged {
                    event_id,
                    project_id,
                    mode: workflow::BoardMode::Kanban,
                    account_id,
                    occurred_at,
                },
                Happening::BoardModeChanged {
                    mode: BoardMode::Kanban,
                },
            ),
            (
                workflow::WorkflowEvent::StatusRenamed {
                    event_id,
                    project_id,
                    status_id,
                    from: status("Revisar"),
                    to: status("En revisión"),
                    account_id,
                    occurred_at,
                },
                Happening::StatusRenamed {
                    from: "Revisar".to_owned(),
                    to: name.clone(),
                },
            ),
            (
                workflow::WorkflowEvent::StatusCategoryChanged {
                    event_id,
                    project_id,
                    status_id,
                    name: status("En revisión"),
                    category: workflow::StatusCategory::ToDo,
                    account_id,
                    occurred_at,
                },
                Happening::StatusRegrouped {
                    name: name.clone(),
                    group: StatusGroup::ToDo,
                },
            ),
            (
                workflow::WorkflowEvent::StatusRemoved {
                    event_id,
                    project_id,
                    status_id,
                    name: status("En revisión"),
                    account_id,
                    occurred_at,
                },
                Happening::StatusRemoved { name },
            ),
        ]
        .into_iter()
        .map(|(event, expected)| (read(workflow_event_row(&event), actor, None), expected))
        .collect()
    }

    fn of_issues(actor: Id) -> Vec<((&'static str, Happening), Happening)> {
        let (event_id, occurred_at) = (new_id(), now());
        let organization_id = issues::OrganizationId::new(new_id());
        let project_id = issues::ProjectId::new(new_id());
        let which = new_id();
        let issue_id = issues::IssueId::new(which);
        let account_id = issues::AccountId::new(actor);
        let status = || issues::StatusId::new(new_id());
        let number = issues::IssueNumber::new(12).unwrap();
        let issue = IssueRef {
            id: IssueId::new(which),
            number: 12,
        };
        let changed =
            |field, old: Option<&str>, new: Option<&str>| issues::IssueEvent::IssueFieldChanged {
                event_id,
                organization_id,
                project_id,
                issue_id,
                revision: 3,
                field,
                old_value: old.map(str::to_owned),
                new_value: new.map(str::to_owned),
                account_id,
                occurred_at,
            };
        [
            (
                issues::IssueEvent::IssueCreated {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    number,
                    key: issues::IssueKey::new(issues::ProjectKey::new("APP"), number),
                    issue_type: issues::IssueType::Bug,
                    title: issues::IssueTitle::new("El botón no responde").unwrap(),
                    status_id: status(),
                    status_name: "Por hacer".to_owned(),
                    parent_id: None,
                    account_id,
                    occurred_at,
                },
                Happening::IssueCreated {
                    issue,
                    issue_type: IssueType::Bug,
                    title: "El botón no responde".to_owned(),
                },
            ),
            (
                changed(issues::IssueField::DueDate, None, Some("2026-12-31")),
                Happening::IssueChanged {
                    issue,
                    field: "due_date".to_owned(),
                    old: None,
                    new: Some("2026-12-31".to_owned()),
                },
            ),
            // Even if an older release stored the text (D45).
            (
                changed(issues::IssueField::Description, Some("a"), Some("b")),
                Happening::IssueChanged {
                    issue,
                    field: "description".to_owned(),
                    old: None,
                    new: None,
                },
            ),
            (
                issues::IssueEvent::IssueTransitioned {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    revision: 2,
                    from_status_id: status(),
                    from_status_name: "Por hacer".to_owned(),
                    to_status_id: status(),
                    to_status_name: "En curso".to_owned(),
                    account_id,
                    occurred_at,
                },
                Happening::IssueMoved {
                    issue,
                    from: "Por hacer".to_owned(),
                    to: "En curso".to_owned(),
                },
            ),
            (
                issues::IssueEvent::CommentAdded {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    comment_id: issues::CommentId::new(new_id()),
                    account_id,
                    occurred_at,
                },
                Happening::IssueCommented { issue },
            ),
            (
                issues::IssueEvent::AttachmentAdded {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    attachment_id: issues::AttachmentId::new(new_id()),
                    file_name: "plano.png".to_owned(),
                    account_id,
                    occurred_at,
                },
                Happening::FileAttached {
                    issue,
                    file_name: "plano.png".to_owned(),
                },
            ),
            (
                issues::IssueEvent::AttachmentRemoved {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    attachment_id: issues::AttachmentId::new(new_id()),
                    file_name: "plano.png".to_owned(),
                    account_id,
                    occurred_at,
                },
                Happening::FileRemoved {
                    issue,
                    file_name: "plano.png".to_owned(),
                },
            ),
            (
                issues::IssueEvent::IssueDeleted {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    number,
                    title: issues::IssueTitle::new("El botón no responde").unwrap(),
                    account_id,
                    occurred_at,
                },
                Happening::IssueDeleted {
                    issue,
                    title: "El botón no responde".to_owned(),
                },
            ),
        ]
        .into_iter()
        .map(|(event, expected)| (read(issue_event_row(&event), actor, Some(12)), expected))
        .collect()
    }

    fn of_planning(actor: Id) -> Vec<((&'static str, Happening), Happening)> {
        let (event_id, occurred_at) = (new_id(), now());
        let organization_id = planning::OrganizationId::new(new_id());
        let project_id = planning::ProjectId::new(new_id());
        let sprint_id = planning::SprintId::new(new_id());
        let version_id = planning::VersionId::new(new_id());
        let account_id = planning::AccountId::new(actor);
        let day = planning::SprintDate::parse("2026-12-29").unwrap();
        let sprint = || planning::SprintName::new("Sprint 1").unwrap();
        let version = || planning::VersionName::new("1.0").unwrap();
        let name = || "Sprint 1".to_owned();
        let sprints = [
            (
                planning::SprintEvent::SprintCreated {
                    event_id,
                    organization_id,
                    project_id,
                    sprint_id,
                    name: sprint(),
                    start_date: None,
                    end_date: None,
                    account_id,
                    occurred_at,
                },
                Happening::SprintCreated { name: name() },
            ),
            (
                planning::SprintEvent::SprintEdited {
                    event_id,
                    organization_id,
                    project_id,
                    sprint_id,
                    revision: 2,
                    name: sprint(),
                    start_date: Some(day),
                    end_date: None,
                    account_id,
                    occurred_at,
                },
                Happening::SprintEdited { name: name() },
            ),
            (
                planning::SprintEvent::SprintStarted {
                    event_id,
                    organization_id,
                    project_id,
                    sprint_id,
                    revision: 3,
                    name: sprint(),
                    start_date: day,
                    end_date: day,
                    account_id,
                    occurred_at,
                },
                Happening::SprintStarted { name: name() },
            ),
            (
                planning::SprintEvent::SprintClosed {
                    event_id,
                    organization_id,
                    project_id,
                    sprint_id,
                    revision: 4,
                    name: sprint(),
                    move_to: None,
                    account_id,
                    occurred_at,
                },
                Happening::SprintClosed { name: name() },
            ),
        ]
        .into_iter()
        .map(|(event, expected)| (read(sprint_event_row(&event), actor, None), expected));
        let name = || "1.0".to_owned();
        let versions = [
            (
                planning::VersionEvent::VersionCreated {
                    event_id,
                    organization_id,
                    project_id,
                    version_id,
                    name: version(),
                    release_date: None,
                    account_id,
                    occurred_at,
                },
                Happening::VersionCreated { name: name() },
            ),
            (
                planning::VersionEvent::VersionEdited {
                    event_id,
                    organization_id,
                    project_id,
                    version_id,
                    revision: 2,
                    name: version(),
                    release_date: Some(day),
                    account_id,
                    occurred_at,
                },
                Happening::VersionEdited { name: name() },
            ),
            (
                planning::VersionEvent::VersionReleased {
                    event_id,
                    organization_id,
                    project_id,
                    version_id,
                    revision: 3,
                    name: version(),
                    move_to: None,
                    account_id,
                    occurred_at,
                },
                Happening::VersionReleased { name: name() },
            ),
        ]
        .into_iter()
        .map(|(event, expected)| (read(version_event_row(&event), actor, None), expected));
        sprints.chain(versions).collect()
    }

    #[test]
    fn every_kind_is_read_as_its_module_writes_it() {
        let actor = new_id();
        let all: Vec<_> = [of_projects, of_workflow, of_issues, of_planning]
            .into_iter()
            .flat_map(|of| of(actor))
            .collect();
        for ((kind, read), expected) in &all {
            assert_eq!(read, expected, "{kind}");
        }
        // None is told without being checked here.
        let kinds: Vec<String> = serde_json::from_str(ACTIVITY_KINDS).unwrap();
        for kind in kinds {
            assert!(all.iter().any(|((read, _), _)| *read == kind), "{kind}");
        }
    }

    /// Reads the row back as what the reports count.
    fn counted(row: EventRow, expected: Change) -> &'static str {
        let change = change_from_columns(&row.id, row.kind, &row.payload, row.occurred_at).unwrap();
        assert_eq!(change.at, now());
        assert_eq!(change.what, expected, "{}", row.kind);
        row.kind
    }

    fn workflow_changes() -> Vec<&'static str> {
        let (event_id, occurred_at) = (new_id(), now());
        let project_id = workflow::ProjectId::new(new_id());
        let account_id = workflow::AccountId::new(new_id());
        let (one, other) = (new_id(), new_id());
        let status_id = workflow::StatusId::new(one);
        let status = StatusId::new(one);
        let name = |name| workflow::StatusName::new(name).unwrap();
        let category = workflow::StatusCategory::InProgress;
        let added = Status {
            id: status,
            name: "En curso".to_owned(),
            group: StatusGroup::InProgress,
        };
        [
            (
                workflow::WorkflowEvent::WorkflowCreated {
                    event_id,
                    project_id,
                    template: workflow::WorkflowTemplate::Scrum,
                    statuses: vec![workflow::Status::new(status_id, name("En curso"), category)],
                    default_done: status_id,
                    account_id,
                    occurred_at,
                },
                Change::WorkflowCreated(vec![added.clone()]),
            ),
            (
                workflow::WorkflowEvent::StatusAdded {
                    event_id,
                    project_id,
                    status_id,
                    name: name("En curso"),
                    category,
                    account_id,
                    occurred_at,
                },
                Change::StatusAdded(added),
            ),
            (
                workflow::WorkflowEvent::StatusRenamed {
                    event_id,
                    project_id,
                    status_id,
                    from: name("En curso"),
                    to: name("Haciendo"),
                    account_id,
                    occurred_at,
                },
                Change::StatusRenamed {
                    status,
                    name: "Haciendo".to_owned(),
                },
            ),
            (
                workflow::WorkflowEvent::StatusCategoryChanged {
                    event_id,
                    project_id,
                    status_id,
                    name: name("Haciendo"),
                    category: workflow::StatusCategory::Done,
                    account_id,
                    occurred_at,
                },
                Change::StatusRegrouped {
                    status,
                    group: StatusGroup::Done,
                },
            ),
            (
                workflow::WorkflowEvent::StatusesReordered {
                    event_id,
                    project_id,
                    order: vec![workflow::StatusId::new(other), status_id],
                    account_id,
                    occurred_at,
                },
                Change::StatusesReordered(vec![StatusId::new(other), status]),
            ),
            (
                workflow::WorkflowEvent::BoardColumnsConfigured {
                    event_id,
                    project_id,
                    columns: vec![
                        workflow::ConfiguredColumn {
                            name: None,
                            statuses: vec![status_id],
                            wip_limit: None,
                        },
                        workflow::ConfiguredColumn {
                            name: Some(workflow::ColumnName::new("Desarrollo").unwrap()),
                            statuses: vec![workflow::StatusId::new(other)],
                            wip_limit: workflow::WipLimit::new(3).ok(),
                        },
                    ],
                    account_id,
                    occurred_at,
                },
                Change::StatusesReordered(vec![status, StatusId::new(other)]),
            ),
            (
                workflow::WorkflowEvent::StatusRemoved {
                    event_id,
                    project_id,
                    status_id,
                    name: name("Haciendo"),
                    account_id,
                    occurred_at,
                },
                Change::StatusRemoved(status),
            ),
        ]
        .into_iter()
        .map(|(event, expected)| counted(workflow_event_row(&event), expected))
        .collect()
    }

    fn issue_changes() -> Vec<&'static str> {
        let (event_id, occurred_at) = (new_id(), now());
        let organization_id = issues::OrganizationId::new(new_id());
        let project_id = issues::ProjectId::new(new_id());
        let account_id = issues::AccountId::new(new_id());
        let number = issues::IssueNumber::new(12).unwrap();
        let (which, from, to) = (new_id(), new_id(), new_id());
        let issue_id = issues::IssueId::new(which);
        let issue = IssueId::new(which);
        let changed = |field, new: Option<String>| issues::IssueEvent::IssueFieldChanged {
            event_id,
            organization_id,
            project_id,
            issue_id,
            revision: 3,
            field,
            old_value: None,
            new_value: new,
            account_id,
            occurred_at,
        };
        [
            (
                issues::IssueEvent::IssueCreated {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    number,
                    key: issues::IssueKey::new(issues::ProjectKey::new("APP"), number),
                    issue_type: issues::IssueType::Story,
                    title: issues::IssueTitle::new("Pagar").unwrap(),
                    status_id: issues::StatusId::new(from),
                    status_name: "Por hacer".to_owned(),
                    parent_id: None,
                    account_id,
                    occurred_at,
                },
                Change::IssueCreated {
                    issue,
                    issue_type: IssueType::Story,
                    status: StatusId::new(from),
                },
            ),
            (
                issues::IssueEvent::IssueTransitioned {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    revision: 2,
                    from_status_id: issues::StatusId::new(from),
                    from_status_name: "Por hacer".to_owned(),
                    to_status_id: issues::StatusId::new(to),
                    to_status_name: "Hecho".to_owned(),
                    account_id,
                    occurred_at,
                },
                Change::IssueMoved {
                    issue,
                    to: StatusId::new(to),
                },
            ),
            (
                changed(issues::IssueField::Points, Some("13".to_owned())),
                Change::IssueEstimated {
                    issue,
                    points: Some(13),
                },
            ),
            (
                changed(issues::IssueField::Sprint, Some(to.to_string())),
                Change::IssuePlanned {
                    issue,
                    sprint: Some(SprintId::new(to)),
                },
            ),
            (
                changed(issues::IssueField::Assignee, None),
                Change::IssueAssigned {
                    issue,
                    assignee: None,
                },
            ),
            (
                issues::IssueEvent::IssueDeleted {
                    event_id,
                    organization_id,
                    project_id,
                    issue_id,
                    number,
                    title: issues::IssueTitle::new("Pagar").unwrap(),
                    account_id,
                    occurred_at,
                },
                Change::IssueDeleted(issue),
            ),
        ]
        .into_iter()
        .map(|(event, expected)| counted(issue_event_row(&event), expected))
        .collect()
    }

    fn sprint_changes() -> Vec<&'static str> {
        let (event_id, occurred_at) = (new_id(), now());
        let organization_id = planning::OrganizationId::new(new_id());
        let project_id = planning::ProjectId::new(new_id());
        let account_id = planning::AccountId::new(new_id());
        let which = new_id();
        let sprint_id = planning::SprintId::new(which);
        let sprint = SprintId::new(which);
        let day = planning::SprintDate::parse("2027-01-08").unwrap();
        let name = || planning::SprintName::new("Sprint 1").unwrap();
        let plan = |end: &str| SprintPlan {
            name: "Sprint 1".to_owned(),
            end: end.to_owned(),
        };
        [
            (
                planning::SprintEvent::SprintEdited {
                    event_id,
                    organization_id,
                    project_id,
                    sprint_id,
                    revision: 2,
                    name: name(),
                    start_date: None,
                    end_date: None,
                    account_id,
                    occurred_at,
                },
                Change::SprintEdited {
                    sprint,
                    plan: plan(""),
                },
            ),
            (
                planning::SprintEvent::SprintStarted {
                    event_id,
                    organization_id,
                    project_id,
                    sprint_id,
                    revision: 3,
                    name: name(),
                    start_date: day,
                    end_date: day,
                    account_id,
                    occurred_at,
                },
                Change::SprintStarted {
                    sprint,
                    plan: plan("2027-01-08"),
                },
            ),
            (
                planning::SprintEvent::SprintClosed {
                    event_id,
                    organization_id,
                    project_id,
                    sprint_id,
                    revision: 4,
                    name: name(),
                    move_to: None,
                    account_id,
                    occurred_at,
                },
                Change::SprintClosed(sprint),
            ),
        ]
        .into_iter()
        .map(|(event, expected)| counted(sprint_event_row(&event), expected))
        .collect()
    }

    #[test]
    fn every_change_the_reports_count_is_read_as_its_module_writes_it() {
        let read: Vec<_> = [workflow_changes, issue_changes, sprint_changes]
            .into_iter()
            .flat_map(|of| of())
            .collect();
        // None is asked for without being checked here.
        let kinds: Vec<String> = serde_json::from_str(REPORT_KINDS).unwrap();
        for kind in &kinds {
            assert!(read.iter().any(|read| read == kind), "{kind}");
        }
        let fields: Vec<String> = serde_json::from_str(REPORT_FIELDS).unwrap();
        assert_eq!(
            fields,
            [
                issues::IssueField::Points,
                issues::IssueField::Sprint,
                issues::IssueField::Assignee
            ]
            .map(|field| field.as_str())
        );
    }

    #[test]
    fn a_row_that_does_not_read_is_an_error_that_does_not_tell_its_text() {
        let columns = |payload: &str, number| ActivityColumns {
            id: new_id().to_string(),
            kind: "IssueCreated".to_owned(),
            payload: payload.to_owned(),
            occurred_at: now(),
            issue_number: number,
        };
        let payload = r#"{"issue_id":"secreto","type":"task","title":"secreto","account_id":"x"}"#;
        for (payload, number) in [("secreto", None), (payload, None), (payload, Some(1))] {
            let error = activity_from_columns(&columns(payload, number)).unwrap_err();
            assert!(!error.message.contains("secreto"), "{}", error.message);
        }
    }
}
