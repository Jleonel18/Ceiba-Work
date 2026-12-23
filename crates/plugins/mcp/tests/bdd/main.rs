//! Scenarios of the MCP plugin (E14-7).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Mutex;

use ceiba_kernel::{Id, IdGenerator, SystemClock, UuidV7Generator};
use ceiba_mcp::application::ports::{Core, CoreError, StorageError};
use ceiba_mcp::application::{Answer, AnswerStatus, Incoming, Serve, ServeError};
use ceiba_mcp::domain::{
    Caller, Comment, Issue, Member, NewIssue, Project, ProjectSummary, Sprint, Status,
};
use cucumber::{World, given, then, when};
use serde_json::{Value, json};

fn new_id() -> Id {
    UuidV7Generator::new(SystemClock).generate()
}

/// What the modules would answer, with one project at most.
#[derive(Debug, Default)]
struct FakeCore {
    chosen: bool,
    /// The project turned it off (E11-3).
    off: bool,
    project: Option<Project>,
    /// The key it had before (E2-4).
    old_key: Option<String>,
    /// Who left the project.
    left: Vec<(Id, String)>,
    issues: Mutex<Vec<Issue>>,
    comments: Mutex<Vec<(Id, Comment)>>,
}

impl FakeCore {
    fn change(&self, id: Id, change: impl FnOnce(&mut Issue)) -> Issue {
        let mut issues = self.issues.lock().unwrap();
        let issue = issues.iter_mut().find(|issue| issue.id == id).unwrap();
        change(issue);
        issue.revision += 1;
        issue.clone()
    }
}

impl Core for FakeCore {
    async fn is_chosen(&self, _: Id) -> Result<bool, StorageError> {
        Ok(self.chosen)
    }

    async fn is_on(&self, _: Id, _: Id) -> Result<bool, StorageError> {
        Ok(self.chosen && !self.off)
    }

    async fn projects(&self, _: &Caller) -> Result<Vec<ProjectSummary>, CoreError> {
        let projects = self.project.iter().map(|project| ProjectSummary {
            id: project.id,
            key: project.key.clone(),
            name: project.name.clone(),
            role: project.role,
        });
        Ok(projects.collect())
    }

    async fn project(&self, _: &Caller, key: &str) -> Result<Project, CoreError> {
        let project = self.project.clone();
        project
            .filter(|project| {
                project.key.eq_ignore_ascii_case(key) || self.old_key.as_deref() == Some(key)
            })
            .ok_or_else(|| CoreError::Refused(format!("There is no project {key}.")))
    }

    async fn issues(&self, _: &Caller, _: &Project) -> Result<Vec<Issue>, CoreError> {
        Ok(self.issues.lock().unwrap().clone())
    }

    async fn comments(
        &self,
        _: &Caller,
        _: &Project,
        issue: &Issue,
    ) -> Result<Vec<Comment>, CoreError> {
        let comments = self.comments.lock().unwrap();
        let of_issue = comments.iter().filter(|(id, _)| *id == issue.id);
        Ok(of_issue.map(|(_, comment)| comment.clone()).collect())
    }

    async fn username(&self, account: Id) -> Result<Option<String>, CoreError> {
        let left = self.left.iter().find(|(id, _)| *id == account);
        Ok(left.map(|(_, name)| name.clone()))
    }

    async fn create(
        &self,
        caller: &Caller,
        project: &Project,
        new: NewIssue,
    ) -> Result<Issue, CoreError> {
        if new.title.is_empty() {
            return Err(CoreError::Refused("rechazado por Ceiba".to_owned()));
        }
        let mut issues = self.issues.lock().unwrap();
        let mut created = issue(issues.len(), &new.title, project.statuses[0].id);
        created.issue_type = ["epic", "story", "task", "bug", "subtask"]
            .into_iter()
            .find(|known| *known == new.issue_type)
            .unwrap();
        created.description = new.description;
        created.parent = new.parent;
        created.reporter = caller.account;
        issues.push(created.clone());
        Ok(created)
    }

    async fn edit(&self, _: &Caller, _: &Project, edited: Issue) -> Result<Issue, CoreError> {
        Ok(self.change(edited.id, |issue| {
            assert_eq!(issue.revision, edited.revision);
            *issue = edited;
        }))
    }

    async fn move_to(
        &self,
        _: &Caller,
        _: &Project,
        issue: &Issue,
        status: &Status,
    ) -> Result<Issue, CoreError> {
        Ok(self.change(issue.id, |issue| issue.status = status.id))
    }

    async fn comment(
        &self,
        _: &Caller,
        _: &Project,
        issue: &Issue,
        text: String,
    ) -> Result<(), CoreError> {
        let comment = Comment {
            author: "ana".to_owned(),
            text,
            written_at: "2026-01-01T00:00:00Z".to_owned(),
        };
        self.comments.lock().unwrap().push((issue.id, comment));
        Ok(())
    }
}

/// A new task, after `before` others.
fn issue(before: usize, title: &str, status: Id) -> Issue {
    Issue {
        id: new_id(),
        number: u32::try_from(before).unwrap() + 1,
        issue_type: "task",
        title: title.to_owned(),
        description: None,
        status,
        parent: None,
        assignee: None,
        reporter: new_id(),
        priority: None,
        points: None,
        labels: Vec::new(),
        start_date: None,
        due_date: None,
        sprint: None,
        blocked_by: Vec::new(),
        revision: 1,
        created_at: "2026-01-01T00:00:00Z".to_owned(),
        updated_at: "2026-01-01T00:00:00Z".to_owned(),
    }
}

#[derive(Debug, Default, World)]
struct McpWorld {
    core: FakeCore,
    caller: Option<Caller>,
    /// The version the client says in each request, if it says one.
    version: Option<String>,
    /// A header it sends with another value.
    header: Option<(String, String)>,
    answer: Option<Result<Answer, ServeError>>,
}

impl McpWorld {
    async fn send(&mut self, body: &Value, version: Option<&str>) {
        let mut headers = [
            ("mcp-protocol-version", version.map(str::to_owned)),
            ("mcp-method", body["method"].as_str().map(str::to_owned)),
            (
                "mcp-name",
                body.pointer("/params/name")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            ),
        ];
        if let Some((name, value)) = &self.header {
            let header = headers.iter_mut().find(|(known, _)| known == name).unwrap();
            header.1 = Some(value.clone());
        }
        let [version, method, name] = &headers;
        let incoming = Incoming {
            body,
            version: version.1.as_deref(),
            method: method.1.as_deref(),
            name: name.1.as_deref(),
        };
        let answer = Serve::new(&self.core)
            .execute(&self.caller.unwrap(), incoming)
            .await;
        self.answer = Some(answer);
    }

    async fn request(&mut self, method: &str, mut params: Value) {
        let version = self.version.clone();
        if version.as_deref().is_some_and(|version| version >= "2026") {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": version,
                "io.modelcontextprotocol/clientCapabilities": {},
            });
        }
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        self.send(&body, version.as_deref()).await;
    }

    fn message(&self) -> (u16, &Value) {
        match self.answer.as_ref().unwrap().as_ref().unwrap() {
            Answer::Message(status, message) => {
                let status = match status {
                    AnswerStatus::Ok => 200,
                    AnswerStatus::BadRequest => 400,
                    AnswerStatus::NotFound => 404,
                };
                (status, message)
            }
            Answer::Accepted => panic!("a notification"),
        }
    }

    /// What the last tool said, and whether it failed.
    fn told(&self) -> (&str, bool) {
        let (_, message) = self.message();
        let result = &message["result"];
        let text = result["content"][0]["text"].as_str().expect("a result");
        (text, result["isError"].as_bool().unwrap())
    }

    fn numbered(&self, number: u32) -> Issue {
        let issues = self.core.issues.lock().unwrap();
        issues
            .iter()
            .find(|issue| issue.number == number)
            .unwrap()
            .clone()
    }

    fn project(&self) -> &Project {
        self.core.project.as_ref().unwrap()
    }

    fn status(&self, name: &str) -> Id {
        let mut statuses = self.project().statuses.iter();
        statuses.find(|status| status.name == name).unwrap().id
    }

    fn member(&self, name: &str) -> Id {
        let mut members = self.project().members.iter();
        members.find(|member| member.username == name).unwrap().id
    }
}

#[given("que la organización usa el plugin de MCP")]
async fn uses_plugin(world: &mut McpWorld) {
    world.core.chosen = true;
}

#[given(expr = "que el proyecto {string} tiene apagado el plugin de MCP")]
async fn turned_off(world: &mut McpWorld, _key: String) {
    world.core.off = true;
}

#[then(expr = "la respuesta no contiene {string}")]
async fn answer_lacks(world: &mut McpWorld, unexpected: String) {
    let (text, failed) = world.told();
    assert!(!failed && !text.contains(&unexpected), "{text}");
}

#[then("la herramienta se niega porque el proyecto lo tiene apagado")]
async fn refuses_project(world: &mut McpWorld) {
    let (text, failed) = world.told();
    assert!(
        failed && text.contains("turned off in the project TIE"),
        "{text}"
    );
}

#[then("no cambia nada")]
async fn nothing_changes(world: &mut McpWorld) {
    let issues = world.core.issues.lock().unwrap();
    // The second one was assigned in the background.
    let revisions: Vec<_> = issues.iter().map(|issue| issue.revision).collect();
    assert_eq!(revisions, [1, 2]);
    assert!(world.core.comments.lock().unwrap().is_empty());
}

#[given("que la organización no usa el plugin de MCP")]
async fn does_not_use_plugin(world: &mut McpWorld) {
    world.core.chosen = false;
}

#[given(
    expr = "el proyecto {string} {string} con los estados {string}, {string} y {string} y los miembros {string} y {string}"
)]
#[allow(clippy::too_many_arguments)]
async fn project(
    world: &mut McpWorld,
    key: String,
    name: String,
    to_do: String,
    in_progress: String,
    done: String,
    admin: String,
    member: String,
) {
    let status = |name, category| Status {
        id: new_id(),
        name,
        category,
    };
    let member_of = |username, role| Member {
        id: new_id(),
        username,
        role,
    };
    world.core.project = Some(Project {
        id: new_id(),
        key,
        name,
        role: "admin",
        statuses: vec![
            status(to_do, "to_do"),
            status(in_progress, "in_progress"),
            status(done, "done"),
        ],
        members: vec![member_of(admin, "admin"), member_of(member, "member")],
        sprints: Vec::new(),
    });
}

#[given(expr = "la tarea {int} {string} en {string}")]
async fn issue_in(world: &mut McpWorld, number: u32, title: String, status: String) {
    let status = world.status(&status);
    let mut issues = world.core.issues.lock().unwrap();
    let new = issue(issues.len(), &title, status);
    assert_eq!(new.number, number);
    issues.push(new);
}

#[given(expr = "la tarea {int} {string} en {string} asignada a {string}")]
async fn issue_assigned(
    world: &mut McpWorld,
    number: u32,
    title: String,
    status: String,
    assignee: String,
) {
    issue_in(world, number, title, status).await;
    let assignee = world.member(&assignee);
    let id = world.numbered(number).id;
    world
        .core
        .change(id, |issue| issue.assignee = Some(assignee));
}

#[given(expr = "la tarea {int} {string} en {string} de tipo {string}")]
async fn issue_of_type(
    world: &mut McpWorld,
    number: u32,
    title: String,
    status: String,
    issue_type: String,
) {
    issue_in(world, number, title, status).await;
    let id = world.numbered(number).id;
    world.core.change(id, |issue| {
        issue.issue_type = ["epic", "subtask"]
            .into_iter()
            .find(|known| *known == issue_type)
            .unwrap();
    });
}

#[given(expr = "que la tarea {int} está en un sprint ya cerrado")]
async fn in_closed_sprint(world: &mut McpWorld, number: u32) {
    let id = world.numbered(number).id;
    world.core.change(id, |issue| issue.sprint = Some(new_id()));
}

#[given(expr = "que el proyecto tiene dos sprints abiertos llamados {string}")]
async fn two_sprints(world: &mut McpWorld, name: String) {
    let sprint = |state| Sprint {
        id: new_id(),
        name: name.clone(),
        state,
        goal: None,
        start_date: None,
        end_date: None,
    };
    world.core.project.as_mut().unwrap().sprints = vec![sprint("active"), sprint("planned")];
}

#[when(expr = "el asistente pone la tarea {int} en el segundo sprint por su identificador")]
async fn plans_by_id(world: &mut McpWorld, number: u32) {
    let sprint = world.project().sprints[1].id.to_string();
    let issue = format!("TIE-{number}");
    let params = json!({ "name": "edit_issue", "arguments": { "issue": issue, "sprint": sprint } });
    world.request("tools/call", params).await;
}

#[then(expr = "la tarea {int} está en el segundo sprint")]
async fn in_second_sprint(world: &mut McpWorld, number: u32) {
    let second = world.project().sprints[1].id;
    assert_eq!(world.numbered(number).sprint, Some(second));
}

#[given(expr = "que la tarea {int} está asignada a {string}, que ya no está en el proyecto")]
async fn assigned_to_who_left(world: &mut McpWorld, number: u32, name: String) {
    let left = new_id();
    world.core.left.push((left, name));
    let id = world.numbered(number).id;
    world.core.change(id, |issue| issue.assignee = Some(left));
}

#[given(expr = "que otra persona cambia la descripción de la tarea {int} a {string}")]
async fn someone_describes(world: &mut McpWorld, number: u32, description: String) {
    let id = world.numbered(number).id;
    world
        .core
        .change(id, |issue| issue.description = Some(description));
}

#[then(expr = "la tarea {int} tiene la descripción {string}")]
async fn has_description(world: &mut McpWorld, number: u32, description: String) {
    assert_eq!(world.numbered(number).description, Some(description));
}

#[given(expr = "que el proyecto tuvo antes la clave {string}")]
async fn had_key(world: &mut McpWorld, key: String) {
    world.core.old_key = Some(key);
}

#[then(expr = "solo la herramienta {string} se anuncia como destructiva")]
async fn only_destructive(world: &mut McpWorld, expected: String) {
    world.request("tools/list", json!({})).await;
    let (_, message) = world.message();
    let tools = message["result"]["tools"].as_array().unwrap().iter();
    let destructive: Vec<_> = tools
        .filter(|tool| tool["annotations"]["destructiveHint"] == true)
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(destructive, [expected]);
}

#[given(expr = "que {string} comentó en la tarea {int} {string}")]
async fn commented(world: &mut McpWorld, author: String, number: u32, text: String) {
    let comment = Comment {
        author,
        text,
        written_at: "2026-01-01T00:00:00Z".to_owned(),
    };
    let id = world.numbered(number).id;
    world.core.comments.lock().unwrap().push((id, comment));
}

#[given(expr = "un asistente con el token de {string} con el acceso {string}")]
async fn assistant(world: &mut McpWorld, _name: String, access: String) {
    world.caller = Some(Caller {
        account: new_id(),
        organization: new_id(),
        may_change: access == "write",
    });
}

#[given(expr = "un cliente de la versión {string}")]
async fn client(world: &mut McpWorld, version: String) {
    world.version = Some(version);
}

#[given(expr = "un cliente de la versión {string} que manda la cabecera {string} con {string}")]
async fn client_with_header(world: &mut McpWorld, version: String, name: String, value: String) {
    world.version = Some(version);
    world.header = Some((name, value));
}

#[when(regex = r#"^el asistente usa "([a-z_]+)" con (\{.*\})$"#)]
async fn uses(world: &mut McpWorld, tool: String, arguments: String) {
    let arguments: Value = serde_json::from_str(&arguments).unwrap();
    let params = json!({ "name": tool, "arguments": arguments });
    world.request("tools/call", params).await;
}

#[when(regex = r"^el cliente manda ([\[{].*)$")]
async fn sends(world: &mut McpWorld, body: String) {
    let body = serde_json::from_str(&body).unwrap();
    world.send(&body, None).await;
}

#[when(regex = r#"^el cliente manda con la cabecera de la versión "([^"]+)" (\{.*)$"#)]
async fn sends_with_version(world: &mut McpWorld, version: String, body: String) {
    let body = serde_json::from_str(&body).unwrap();
    world.send(&body, Some(&version)).await;
}

#[when(expr = "el cliente pide {string}")]
async fn asks(world: &mut McpWorld, method: String) {
    world.request(&method, json!({})).await;
}

#[when(expr = "el cliente llama a la herramienta {string}")]
async fn calls(world: &mut McpWorld, tool: String) {
    world.request("tools/call", json!({ "name": tool })).await;
}

#[then(expr = "la respuesta contiene {string}")]
async fn answer_has(world: &mut McpWorld, expected: String) {
    let (text, failed) = world.told();
    assert!(!failed && text.contains(&expected), "{text}");
}

#[then(expr = "encuentra las tareas {string}")]
async fn finds(world: &mut McpWorld, expected: String) {
    let (text, failed) = world.told();
    assert!(!failed, "{text}");
    let found: Value = serde_json::from_str(text).unwrap();
    let issues = found["issues"].as_array().unwrap().iter();
    let keys: Vec<_> = issues.map(|issue| issue["key"].as_str().unwrap()).collect();
    assert_eq!(keys.join(", "), expected);
}

#[then(expr = "la herramienta falla y explica {string}")]
async fn fails(world: &mut McpWorld, expected: String) {
    let (text, failed) = world.told();
    assert!(failed && text.contains(&expected), "{text}");
}

#[then(expr = "la tarea {int} tiene el título {string} y el tipo {string}")]
async fn has_title(world: &mut McpWorld, number: u32, title: String, issue_type: String) {
    let issue = world.numbered(number);
    assert_eq!((issue.title, issue.issue_type), (title, &*issue_type));
}

#[then(expr = "la tarea {int} tiene la prioridad {string}")]
async fn has_priority(world: &mut McpWorld, number: u32, priority: String) {
    assert_eq!(world.numbered(number).priority, Some(priority));
}

#[then(expr = "la tarea {int} está asignada a {string}")]
async fn is_assigned(world: &mut McpWorld, number: u32, name: String) {
    assert_eq!(world.numbered(number).assignee, Some(world.member(&name)));
}

#[then(expr = "la tarea {int} no está asignada")]
async fn is_not_assigned(world: &mut McpWorld, number: u32) {
    assert_eq!(world.numbered(number).assignee, None);
}

#[then(expr = "a la tarea {int} la bloquea la tarea {int}")]
async fn is_blocked(world: &mut McpWorld, number: u32, blocker: u32) {
    let blocker = world.numbered(blocker).id;
    assert_eq!(world.numbered(number).blocked_by, [blocker]);
}

#[then(expr = "la tarea {int} está en {string}")]
async fn is_in(world: &mut McpWorld, number: u32, status: String) {
    assert_eq!(world.numbered(number).status, world.status(&status));
}

fn comments_of(world: &McpWorld, number: u32) -> Vec<String> {
    let id = world.numbered(number).id;
    let comments = world.core.comments.lock().unwrap();
    let of_issue = comments.iter().filter(|(issue, _)| *issue == id);
    of_issue.map(|(_, comment)| comment.text.clone()).collect()
}

#[then(expr = "la tarea {int} tiene el comentario {string}")]
async fn has_comment(world: &mut McpWorld, number: u32, text: String) {
    assert_eq!(comments_of(world, number), [text]);
}

#[then(expr = "la tarea {int} no tiene comentarios")]
async fn has_no_comments(world: &mut McpWorld, number: u32) {
    assert_eq!(comments_of(world, number), Vec::<String>::new());
}

#[then(expr = "el asistente tiene las herramientas {string}")]
async fn has_tools(world: &mut McpWorld, expected: String) {
    world.request("tools/list", json!({})).await;
    let (_, message) = world.message();
    let tools = message["result"]["tools"].as_array().unwrap().iter();
    let names: Vec<_> = tools.map(|tool| tool["name"].as_str().unwrap()).collect();
    assert_eq!(names.join(", "), expected);
}

#[then("el plugin no responde porque está apagado")]
async fn is_off(world: &mut McpWorld) {
    assert_eq!(world.answer, Some(Err(ServeError::NotChosen)));
}

#[then("la notificación se acepta")]
async fn accepted(world: &mut McpWorld) {
    assert_eq!(world.answer, Some(Ok(Answer::Accepted)));
}

#[then(expr = "la respuesta tiene el estado {int}")]
async fn has_status(world: &mut McpWorld, expected: u16) {
    let (status, message) = world.message();
    assert_eq!(status, expected, "{message}");
}

#[then(expr = "la respuesta tiene el estado {int} y {string} es {string}")]
async fn has_value(world: &mut McpWorld, expected: u16, path: String, value: String) {
    let (status, message) = world.message();
    assert_eq!(status, expected, "{message}");
    let found = message.pointer(&path).and_then(Value::as_str);
    assert_eq!(found, Some(&*value), "{message}");
}

#[then(expr = "la respuesta tiene el estado {int} y el error {int}")]
async fn has_error(world: &mut McpWorld, expected: u16, code: i64) {
    let (status, message) = world.message();
    assert_eq!(status, expected, "{message}");
    assert_eq!(message["error"]["code"], code, "{message}");
}

fn main() {
    futures::executor::block_on(
        McpWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit("tests/features"),
    );
}
