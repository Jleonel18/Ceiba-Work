//! What an assistant can do. Nothing deletes.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use ceiba_kernel::Id;
use serde_json::{Map, Value, json};

use super::arguments::Arguments;
use super::ports::{Core, CoreError};
use crate::domain::{Caller, Issue, Member, NewIssue, Project, Sprint, Status};

/// Issues a search shows when it does not say how many, and at most.
const SHOWN: usize = 50;
const MOST_SHOWN: usize = 200;
/// The latest comments shown with an issue.
const COMMENTS_SHOWN: usize = 50;

const TYPES: [&str; 5] = ["epic", "story", "task", "bug", "subtask"];
/// The types the backlog leaves out (D57).
const NOT_IN_BACKLOG: [&str; 2] = ["epic", "subtask"];
const SPRINT: &str = "The name of a planned or active sprint, or its id if two have the same name; null for the backlog";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    ListProjects,
    ViewProject,
    SearchIssues,
    ViewIssue,
    CreateIssue,
    EditIssue,
    MoveIssue,
    CommentOnIssue,
}

impl Tool {
    pub(super) const ALL: [Self; 8] = [
        Self::ListProjects,
        Self::ViewProject,
        Self::SearchIssues,
        Self::ViewIssue,
        Self::CreateIssue,
        Self::EditIssue,
        Self::MoveIssue,
        Self::CommentOnIssue,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::ListProjects => "list_projects",
            Self::ViewProject => "view_project",
            Self::SearchIssues => "search_issues",
            Self::ViewIssue => "view_issue",
            Self::CreateIssue => "create_issue",
            Self::EditIssue => "edit_issue",
            Self::MoveIssue => "move_issue",
            Self::CommentOnIssue => "comment_on_issue",
        }
    }

    pub(super) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    /// Whether it changes something, which a token may not allow.
    pub(super) fn changes(self) -> bool {
        match self {
            Self::ListProjects | Self::ViewProject | Self::SearchIssues | Self::ViewIssue => false,
            Self::CreateIssue | Self::EditIssue | Self::MoveIssue | Self::CommentOnIssue => true,
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::ListProjects => "Lists the projects of the person, with their keys.",
            Self::ViewProject => {
                "Shows a project: its statuses in the order of the board, its members and its \
                 planned and active sprints."
            }
            Self::SearchIssues => {
                "Finds the issues of a project that meet every filter given, without their \
                 descriptions. With no filter, all of them."
            }
            Self::ViewIssue => {
                "Shows everything about an issue: its description, its subtasks or children, its \
                 latest comments and its revision, which edit_issue may need."
            }
            Self::CreateIssue => {
                "Creates an issue in the first status of the project. To set its assignee, \
                 priority or other fields, use edit_issue afterwards."
            }
            Self::EditIssue => {
                "Changes the fields given of an issue and leaves the rest as they are; null \
                 empties one. To change its description or its labels, view it first and give its \
                 revision. To change its status, use move_issue."
            }
            Self::MoveIssue => "Moves an issue to another status of its project.",
            Self::CommentOnIssue => "Writes a comment on an issue.",
        }
    }

    /// The fields it takes, and which of them it needs.
    fn fields(self) -> (Value, &'static [&'static str]) {
        let project =
            json!({ "type": "string", "description": "The key of the project, such as SHOP" });
        let issue =
            json!({ "type": "string", "description": "The key of the issue, such as SHOP-12" });
        match self {
            Self::ListProjects => (json!({}), &[]),
            Self::ViewProject => (json!({ "project": project }), &["project"]),
            Self::SearchIssues => (
                json!({
                    "project": project,
                    "text": { "type": "string", "description": "Text in the key, the title or the description, whatever the case" },
                    "status": { "type": "string", "description": "The name of a status" },
                    "assignee": { "type": ["string", "null"], "description": "A username, or null for the issues of nobody" },
                    "type": { "type": "string", "enum": TYPES },
                    "sprint": { "type": ["string", "null"], "description": SPRINT },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MOST_SHOWN, "description": "50 if it is not given" },
                }),
                &["project"],
            ),
            Self::ViewIssue => (json!({ "issue": issue }), &["issue"]),
            Self::CreateIssue => (
                json!({
                    "project": project,
                    "title": { "type": "string" },
                    "type": { "type": "string", "enum": TYPES, "description": "task if it is not given" },
                    "description": { "type": "string", "description": "In Markdown" },
                    "parent": { "type": "string", "description": "The key of the epic it belongs to or, for a subtask, of its issue" },
                }),
                &["project", "title"],
            ),
            Self::EditIssue => (
                json!({
                    "issue": issue,
                    "revision": { "type": "integer", "minimum": 1, "description": "The revision that view_issue or create_issue gave. Needed with description or labels; if the issue changed since, nothing is saved" },
                    "title": { "type": "string" },
                    "description": { "type": ["string", "null"], "description": "In Markdown. It replaces the whole description" },
                    "parent": { "type": ["string", "null"], "description": "The key of another issue" },
                    "assignee": { "type": ["string", "null"], "description": "The username of a member" },
                    "priority": { "type": ["string", "null"], "enum": ["lowest", "low", "medium", "high", "highest", null] },
                    "points": { "type": ["integer", "null"], "minimum": 0 },
                    "labels": { "type": "array", "items": { "type": "string" }, "description": "All the labels it will have" },
                    "start_date": { "type": ["string", "null"], "description": "YYYY-MM-DD" },
                    "due_date": { "type": ["string", "null"], "description": "YYYY-MM-DD" },
                    "sprint": { "type": ["string", "null"], "description": SPRINT },
                    "blocked_by": { "type": "array", "items": { "type": "string" }, "description": "The keys of all the issues that must be done before it; an empty list for none" },
                }),
                &["issue"],
            ),
            Self::MoveIssue => (
                json!({
                    "issue": issue,
                    "status": { "type": "string", "description": "The name of the status" },
                }),
                &["issue", "status"],
            ),
            Self::CommentOnIssue => (
                json!({
                    "issue": issue,
                    "text": { "type": "string", "description": "In Markdown" },
                }),
                &["issue", "text"],
            ),
        }
    }

    pub(super) fn described(self) -> Value {
        let (properties, required) = self.fields();
        json!({
            "name": self.name(),
            "description": self.description(),
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            },
            "annotations": {
                "readOnlyHint": !self.changes(),
                // It replaces and empties what was there.
                "destructiveHint": self == Self::EditIssue,
                "openWorldHint": false,
            },
        })
    }
}

fn refused<T>(reason: impl Into<String>) -> Result<T, CoreError> {
    Err(CoreError::Refused(reason.into()))
}

fn same(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
}

/// The one called `name`, or a refusal that says which ones there are.
fn named<'a, T>(
    all: &'a [T],
    name: &str,
    what: &str,
    name_of: impl Fn(&T) -> &str,
) -> Result<&'a T, CoreError> {
    let exact = all.iter().find(|one| name_of(one) == name);
    if let Some(found) = exact.or_else(|| all.iter().find(|one| same(name_of(one), name))) {
        return Ok(found);
    }
    let there_are: Vec<_> = all.iter().map(&name_of).collect();
    refused(if there_are.is_empty() {
        format!("There is no {what} {name}: the project has none.")
    } else {
        format!(
            "There is no {what} {name}. There are: {}.",
            there_are.join(", ")
        )
    })
}

fn status_named<'a>(project: &'a Project, name: &str) -> Result<&'a Status, CoreError> {
    named(&project.statuses, name, "status", |status| &status.name)
}

fn member_named<'a>(project: &'a Project, name: &str) -> Result<&'a Member, CoreError> {
    named(&project.members, name, "member", |member| &member.username)
}

fn sprint_named<'a>(project: &'a Project, name: &str) -> Result<&'a Sprint, CoreError> {
    let sprints = &project.sprints;
    if let Some(sprint) = sprints.iter().find(|one| one.id.to_string() == name.trim()) {
        return Ok(sprint);
    }
    let found = named(sprints, name, "open sprint", |sprint| &sprint.name)?;
    // Names can be repeated: none is chosen for the assistant.
    let repeated: Vec<_> = sprints
        .iter()
        .filter(|one| one.name == found.name || found.name != name && same(&one.name, &found.name))
        .map(|one| {
            let start = one.start_date.as_deref().unwrap_or("no start date");
            format!("{} ({}, {start})", one.id, one.state)
        })
        .collect();
    if repeated.len() > 1 {
        return refused(format!(
            "There are {} open sprints called {}. Give the id of one instead: {}.",
            repeated.len(),
            found.name,
            repeated.join(", ")
        ));
    }
    Ok(found)
}

fn key(project: &Project, number: u32) -> String {
    format!("{}-{number}", project.key)
}

/// The key of a project and the number of an issue in it.
fn split_key(text: &str) -> Result<(&str, u32), CoreError> {
    let split = text.trim().rsplit_once('-');
    match split.and_then(|(project, number)| Some((project, number.parse().ok()?))) {
        Some((project, number)) if !project.is_empty() => Ok((project, number)),
        _ => refused(format!(
            "{text} is not the key of an issue: use a key such as SHOP-12."
        )),
    }
}

/// The usernames of the people some issues name.
type People = HashMap<Id, Option<String>>;

/// What an issue is, in a list.
fn brief(project: &Project, people: &People, issues: &[Issue], issue: &Issue) -> Value {
    let username = |id: Id| people.get(&id).and_then(Option::as_deref);
    let status = project
        .statuses
        .iter()
        .find(|status| status.id == issue.status);
    let parent = issue
        .parent
        .and_then(|id| issues.iter().find(|other| other.id == id))
        .map(|parent| key(project, parent.number));
    let sprint = issue
        .sprint
        .and_then(|id| project.sprints.iter().find(|sprint| sprint.id == id))
        .map(|sprint| sprint.name.as_str());
    // The project only has its open ones.
    let in_closed_sprint = issue.sprint.is_some() && sprint.is_none();
    let blocked_by: Vec<_> = issue
        .blocked_by
        .iter()
        .filter_map(|id| issues.iter().find(|other| other.id == *id))
        .map(|blocker| key(project, blocker.number))
        .collect();
    json!({
        "key": key(project, issue.number),
        "type": issue.issue_type,
        "title": issue.title,
        "status": status.map(|status| status.name.as_str()),
        "parent": parent,
        "assignee": issue.assignee.and_then(username),
        "reporter": username(issue.reporter),
        "priority": issue.priority,
        "points": issue.points,
        "labels": issue.labels,
        "start_date": issue.start_date,
        "due_date": issue.due_date,
        "sprint": sprint,
        "in_closed_sprint": in_closed_sprint,
        "blocked_by": blocked_by,
        "updated_at": issue.updated_at,
    })
}

/// The tools at work, in the name of one person.
pub(super) struct Toolbox<'a, K> {
    core: &'a K,
    caller: &'a Caller,
}

impl<'a, K> Toolbox<'a, K>
where
    K: Core + Sync,
{
    pub(super) fn new(core: &'a K, caller: &'a Caller) -> Self {
        Self { core, caller }
    }

    pub(super) async fn run(
        &self,
        tool: Tool,
        arguments: &Map<String, Value>,
    ) -> Result<Value, CoreError> {
        let arguments = Arguments(arguments);
        let (fields, _) = tool.fields();
        let known: Vec<_> = fields
            .as_object()
            .map(|fields| fields.keys().map(String::as_str).collect())
            .unwrap_or_default();
        arguments.only(&known)?;
        match tool {
            Tool::ListProjects => self.list_projects().await,
            Tool::ViewProject => self.view_project(arguments).await,
            Tool::SearchIssues => self.search_issues(arguments).await,
            Tool::ViewIssue => self.view_issue(arguments).await,
            Tool::CreateIssue => self.create_issue(arguments).await,
            Tool::EditIssue => self.edit_issue(arguments).await,
            Tool::MoveIssue => self.move_issue(arguments).await,
            Tool::CommentOnIssue => self.comment_on_issue(arguments).await,
        }
    }

    async fn list_projects(&self) -> Result<Value, CoreError> {
        let mut projects = Vec::new();
        for project in self.core.projects(self.caller).await? {
            if self.is_on(project.id).await? {
                projects.push(
                    json!({ "key": project.key, "name": project.name, "your_role": project.role }),
                );
            }
        }
        Ok(json!({ "projects": projects }))
    }

    async fn is_on(&self, project: Id) -> Result<bool, CoreError> {
        let organization = self.caller.organization;
        Ok(self.core.is_on(organization, project).await?)
    }

    /// The project of that key, if the person is of it and it uses the
    /// plugin (E11-3). Every tool gets its project here.
    async fn open(&self, key: &str) -> Result<Project, CoreError> {
        let project = self.core.project(self.caller, key).await?;
        if !self.is_on(project.id).await? {
            return refused(format!(
                "Connected assistants are turned off in the project {}. An admin of the project \
                 turns them on in its tab Plugins.",
                project.key
            ));
        }
        Ok(project)
    }

    async fn project(&self, arguments: Arguments<'_>) -> Result<Project, CoreError> {
        let key = arguments.text("project")?;
        self.open(key.trim()).await
    }

    /// Who the issues name. Whoever left the project is still their assignee
    /// or their reporter.
    async fn people(
        &self,
        project: &Project,
        issues: impl IntoIterator<Item = &Issue>,
    ) -> Result<People, CoreError> {
        let members = project.members.iter();
        let mut people: People = members
            .map(|member| (member.id, Some(member.username.clone())))
            .collect();
        let named: Vec<_> = issues
            .into_iter()
            .flat_map(|issue| issue.assignee.into_iter().chain([issue.reporter]))
            .collect();
        for id in named {
            if let Entry::Vacant(unknown) = people.entry(id) {
                unknown.insert(self.core.username(id).await?);
            }
        }
        Ok(people)
    }

    async fn view_project(&self, arguments: Arguments<'_>) -> Result<Value, CoreError> {
        let project = self.project(arguments).await?;
        let statuses: Vec<_> = project
            .statuses
            .iter()
            .map(|status| json!({ "name": status.name, "category": status.category }))
            .collect();
        let members: Vec<_> = project
            .members
            .iter()
            .map(|member| json!({ "username": member.username, "role": member.role }))
            .collect();
        let sprints: Vec<_> = project
            .sprints
            .iter()
            .map(|sprint| {
                json!({
                    "id": sprint.id.to_string(),
                    "name": sprint.name,
                    "state": sprint.state,
                    "goal": sprint.goal,
                    "start_date": sprint.start_date,
                    "end_date": sprint.end_date,
                })
            })
            .collect();
        Ok(json!({
            "key": project.key,
            "name": project.name,
            "your_role": project.role,
            "statuses": statuses,
            "members": members,
            "sprints": sprints,
        }))
    }

    async fn search_issues(&self, arguments: Arguments<'_>) -> Result<Value, CoreError> {
        let text = arguments
            .maybe_text("text")?
            .map(|text| text.to_lowercase());
        let issue_type = arguments
            .maybe_text("type")?
            .map(|name| named(&TYPES, &name, "type", |known| known).copied())
            .transpose()?;
        let status = arguments.maybe_text("status")?;
        let assignee = arguments.clearable_text("assignee")?;
        let sprint = arguments.clearable_text("sprint")?;
        let limit = arguments
            .number("limit")?
            .unwrap_or(SHOWN)
            .clamp(1, MOST_SHOWN);
        let project = self.project(arguments).await?;
        let status = status
            .map(|name| status_named(&project, &name).map(|status| status.id))
            .transpose()?;
        let assignee = assignee
            .map(|name| {
                name.map(|name| member_named(&project, &name).map(|member| member.id))
                    .transpose()
            })
            .transpose()?;
        let sprint = sprint
            .map(|name| {
                name.map(|name| sprint_named(&project, &name).map(|sprint| sprint.id))
                    .transpose()
            })
            .transpose()?;
        let mut issues = self.core.issues(self.caller, &project).await?;
        issues.sort_by_key(|issue| issue.number);
        let has_text = |issue: &Issue| {
            text.as_ref().is_none_or(|text| {
                let description = issue.description.as_deref().unwrap_or_default();
                key(&project, issue.number).to_lowercase() == *text
                    || issue.title.to_lowercase().contains(text)
                    || description.to_lowercase().contains(text)
            })
        };
        let found: Vec<_> = issues
            .iter()
            .filter(|issue| status.is_none_or(|status| issue.status == status))
            .filter(|issue| assignee.is_none_or(|assignee| issue.assignee == assignee))
            .filter(|issue| sprint.is_none_or(|sprint| issue.sprint == sprint))
            .filter(|issue| sprint != Some(None) || !NOT_IN_BACKLOG.contains(&issue.issue_type))
            .filter(|issue| issue_type.is_none_or(|known| issue.issue_type == known))
            .filter(|issue| has_text(issue))
            .collect();
        let shown = found.iter().take(limit).copied();
        let people = self.people(&project, shown.clone()).await?;
        let shown: Vec<_> = shown
            .map(|issue| brief(&project, &people, &issues, issue))
            .collect();
        Ok(json!({ "found": found.len(), "issues": shown }))
    }

    /// The issue the arguments name, with its project and the rest of its
    /// issues.
    async fn issue(
        &self,
        arguments: Arguments<'_>,
    ) -> Result<(Project, Vec<Issue>, Issue), CoreError> {
        let text = arguments.text("issue")?;
        let (project, number) = split_key(&text)?;
        let project = self.open(project).await?;
        let issues = self.core.issues(self.caller, &project).await?;
        let Some(issue) = issues.iter().find(|issue| issue.number == number).cloned() else {
            return refused(format!("There is no issue {}.", key(&project, number)));
        };
        Ok((project, issues, issue))
    }

    /// Another issue of the project, named by its key, also with one the
    /// project had before (E2-4).
    async fn other(
        &self,
        project: &Project,
        issues: &[Issue],
        text: &str,
    ) -> Result<Id, CoreError> {
        let (of, number) = split_key(text)?;
        let is_of_project = same(of, &project.key)
            || match self.core.project(self.caller, of).await {
                Ok(other) => other.id == project.id,
                Err(CoreError::Refused(_)) => false,
                Err(error) => return Err(error),
            };
        let mut issues = issues.iter();
        match issues.find(|issue| is_of_project && issue.number == number) {
            Some(other) => Ok(other.id),
            None => refused(format!("There is no issue {text} in {}.", project.key)),
        }
    }

    async fn view_issue(&self, arguments: Arguments<'_>) -> Result<Value, CoreError> {
        let (project, issues, issue) = self.issue(arguments).await?;
        let comments = self.core.comments(self.caller, &project, &issue).await?;
        let latest: Vec<_> = comments
            .iter()
            .skip(comments.len().saturating_sub(COMMENTS_SHOWN))
            .map(|comment| {
                json!({
                    "author": comment.author,
                    "text": comment.text,
                    "written_at": comment.written_at,
                })
            })
            .collect();
        let children = issues.iter().filter(|other| other.parent == Some(issue.id));
        let people = self
            .people(&project, children.clone().chain([&issue]))
            .await?;
        let children: Vec<_> = children
            .map(|child| brief(&project, &people, &issues, child))
            .collect();
        let blocks: Vec<_> = issues
            .iter()
            .filter(|other| other.blocked_by.contains(&issue.id))
            .map(|other| key(&project, other.number))
            .collect();
        let mut shown = brief(&project, &people, &issues, &issue);
        if let Some(shown) = shown.as_object_mut() {
            shown.insert("revision".to_owned(), json!(issue.revision));
            shown.insert("description".to_owned(), json!(issue.description));
            shown.insert("created_at".to_owned(), json!(issue.created_at));
            shown.insert("blocks".to_owned(), json!(blocks));
            shown.insert("children".to_owned(), json!(children));
            shown.insert("comments".to_owned(), json!(latest));
            shown.insert("comments_in_total".to_owned(), json!(comments.len()));
        }
        Ok(shown)
    }

    async fn create_issue(&self, arguments: Arguments<'_>) -> Result<Value, CoreError> {
        let title = arguments.text("title")?;
        let issue_type = arguments.maybe_text("type")?;
        let description = arguments.maybe_text("description")?;
        let parent = arguments.maybe_text("parent")?;
        let project = self.project(arguments).await?;
        let mut issues = Vec::new();
        let parent = match parent {
            None => None,
            Some(parent) => {
                issues = self.core.issues(self.caller, &project).await?;
                Some(self.other(&project, &issues, &parent).await?)
            }
        };
        let new = NewIssue {
            issue_type: issue_type.unwrap_or_else(|| "task".to_owned()),
            title,
            description,
            parent,
        };
        let created = self.core.create(self.caller, &project, new).await?;
        let people = self.people(&project, [&created]).await?;
        let mut shown = brief(&project, &people, &issues, &created);
        if let Some(shown) = shown.as_object_mut() {
            shown.insert("revision".to_owned(), json!(created.revision));
        }
        Ok(shown)
    }

    async fn edit_issue(&self, arguments: Arguments<'_>) -> Result<Value, CoreError> {
        let given = |name: &str| arguments.0.contains_key(name);
        let mut fields = arguments.0.keys();
        if fields.all(|key| key == "issue" || key == "revision") && given("issue") {
            return refused("Nothing to change: give at least one field besides issue.");
        }
        let revision = arguments.number("revision")?;
        if revision.is_none() && (given("description") || given("labels")) {
            return refused(
                "revision is missing: description and labels replace what is there. View the \
                 issue and give its revision.",
            );
        }
        let (project, issues, mut issue) = self.issue(arguments).await?;
        if revision.is_some_and(|read| u64::try_from(read) != Ok(issue.revision)) {
            return refused(
                "The issue changed since that revision and nothing was saved. View it again and \
                 start from what it says now.",
            );
        }
        if let Some(title) = arguments.maybe_text("title")? {
            issue.title = title;
        }
        if let Some(description) = arguments.clearable_text("description")? {
            issue.description = description;
        }
        if let Some(parent) = arguments.clearable_text("parent")? {
            issue.parent = match parent {
                None => None,
                Some(parent) => Some(self.other(&project, &issues, &parent).await?),
            };
        }
        if let Some(assignee) = arguments.clearable_text("assignee")? {
            issue.assignee = assignee
                .map(|name| member_named(&project, &name).map(|member| member.id))
                .transpose()?;
        }
        if let Some(priority) = arguments.clearable_text("priority")? {
            issue.priority = priority;
        }
        if let Some(points) = arguments.clearable_number("points")? {
            issue.points = points;
        }
        if let Some(labels) = arguments.texts("labels")? {
            issue.labels = labels;
        }
        if let Some(date) = arguments.clearable_text("start_date")? {
            issue.start_date = date;
        }
        if let Some(date) = arguments.clearable_text("due_date")? {
            issue.due_date = date;
        }
        if let Some(sprint) = arguments.clearable_text("sprint")? {
            issue.sprint = sprint
                .map(|name| sprint_named(&project, &name).map(|sprint| sprint.id))
                .transpose()?;
        }
        if let Some(blockers) = arguments.texts("blocked_by")? {
            issue.blocked_by.clear();
            for blocker in &blockers {
                let blocker = self.other(&project, &issues, blocker).await?;
                issue.blocked_by.push(blocker);
            }
        }
        let edited = self.core.edit(self.caller, &project, issue).await?;
        let people = self.people(&project, [&edited]).await?;
        Ok(brief(&project, &people, &issues, &edited))
    }

    async fn move_issue(&self, arguments: Arguments<'_>) -> Result<Value, CoreError> {
        let status = arguments.text("status")?;
        let (project, issues, issue) = self.issue(arguments).await?;
        let status = status_named(&project, &status)?;
        let moved = self
            .core
            .move_to(self.caller, &project, &issue, status)
            .await?;
        let people = self.people(&project, [&moved]).await?;
        Ok(brief(&project, &people, &issues, &moved))
    }

    async fn comment_on_issue(&self, arguments: Arguments<'_>) -> Result<Value, CoreError> {
        let text = arguments.text("text")?;
        let (project, _, issue) = self.issue(arguments).await?;
        self.core
            .comment(self.caller, &project, &issue, text)
            .await?;
        Ok(json!({ "commented_on": key(&project, issue.number) }))
    }
}
