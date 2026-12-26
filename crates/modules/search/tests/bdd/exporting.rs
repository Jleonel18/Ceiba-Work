//! Steps of the scenarios about exporting the issues of a query (E8-5).

use ceiba_search::application::ports::SearchAction;
use ceiba_search::application::{ExportIssues, ExportIssuesError, ExportedIssues};
use ceiba_search::domain::{Language, Separator};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::support::SearchWorld;

pub fn language(word: &str) -> Language {
    match word {
        "español" => Language::Spanish,
        "inglés" => Language::English,
        other => panic!("unknown language {other:?}"),
    }
}

/// The text of the doc string of a step, without the line breaks around it.
pub fn docstring(step: &Step) -> String {
    let text = step.docstring.as_ref().expect("the step has a doc string");
    text.trim_matches('\n').to_owned()
}

/// A second reader, to check what is written without the one of the module.
pub fn parse(csv: &str) -> Vec<Vec<String>> {
    let text = csv.strip_prefix('\u{feff}').unwrap_or(csv);
    let mut records = vec![vec![String::new()]];
    let mut quoted = false;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        let record = records.last_mut().unwrap();
        match character {
            '"' if quoted && characters.peek() == Some(&'"') => {
                record.last_mut().unwrap().push('"');
                characters.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => record.push(String::new()),
            '\r' if !quoted && characters.peek() == Some(&'\n') => {
                characters.next();
                records.push(vec![String::new()]);
            }
            other => record.last_mut().unwrap().push(other),
        }
    }
    records.pop_if(|record| record.len() == 1 && record[0].is_empty());
    records
}

fn grant(world: &mut SearchWorld, username: &str, actions: &[SearchAction]) {
    let account = world.account(username);
    world
        .access
        .grant(account, world.organization, world.project, actions);
}

fn exported(world: &SearchWorld) -> &ExportedIssues {
    match &world.csv.exported {
        Some(Ok(exported)) => exported,
        other => panic!("nothing was exported: {other:?}"),
    }
}

fn refusal(world: &SearchWorld) -> &ExportIssuesError {
    match &world.csv.exported {
        Some(Err(error)) => error,
        other => panic!("the export was not rejected: {other:?}"),
    }
}

/// The cell of the issue with that key, in the column with that header.
fn cell(world: &SearchWorld, key: &str, column: &str) -> String {
    let records = parse(&exported(world).csv);
    let position = |name: &str| records[0].iter().position(|header| header == name);
    let key_column = position("Clave").or_else(|| position("Key")).unwrap();
    let row = records[1..]
        .iter()
        .find(|record| record[key_column] == key)
        .unwrap_or_else(|| panic!("no issue {key:?} in the file"));
    row[position(column).unwrap_or_else(|| panic!("no column {column:?}"))].clone()
}

#[given(expr = "que la clave del proyecto es {string}")]
fn project_key(world: &mut SearchWorld, key: String) {
    world.searchable.project_key = key;
}

#[given(expr = "que {string} puede exportar")]
fn may_export(world: &mut SearchWorld, username: String) {
    grant(
        world,
        &username,
        &[SearchAction::View, SearchAction::Export],
    );
}

#[given(expr = "que {string} solo lee y puede exportar")]
fn reader_may_export(world: &mut SearchWorld, username: String) {
    grant(
        world,
        &username,
        &[SearchAction::View, SearchAction::Export],
    );
}

#[given(expr = "que {string} es miembro sin permiso para exportar")]
fn may_not_export(world: &mut SearchWorld, username: String) {
    grant(world, &username, &[SearchAction::View]);
}

#[given(regex = r#"^que "([^"]+)" se llama «(.*)»$"#)]
fn titled(world: &mut SearchWorld, key: String, title: String) {
    let issues = &mut world.searchable.issues;
    let issue = issues.iter_mut().find(|issue| issue.key == key).unwrap();
    issue.title = title;
}

#[given(expr = "que {string} tiene este texto como descripción")]
fn described(world: &mut SearchWorld, key: String, step: &Step) {
    let issues = &mut world.searchable.issues;
    let issue = issues.iter_mut().find(|issue| issue.key == key).unwrap();
    issue.description = Some(docstring(step));
}

#[when(regex = r#"^"([^"]+)" exporta «(.*)» en (español|inglés)$"#)]
async fn export(world: &mut SearchWorld, username: String, text: String, tongue: String) {
    export_as(world, &username, &text, &tongue, Separator::Comma).await;
}

#[when(regex = r#"^"([^"]+)" exporta «(.*)» en (español|inglés) con (coma|punto y coma)$"#)]
async fn export_with(
    world: &mut SearchWorld,
    username: String,
    text: String,
    tongue: String,
    separator: String,
) {
    let separator = match separator.as_str() {
        "coma" => Separator::Comma,
        _ => Separator::Semicolon,
    };
    export_as(world, &username, &text, &tongue, separator).await;
}

async fn export_as(
    world: &mut SearchWorld,
    username: &str,
    text: &str,
    tongue: &str,
    separator: Separator,
) {
    let actor = world.account(username);
    world.issues.put(world.project, world.searchable.clone());
    let exported = ExportIssues::new(&world.issues, &world.access, &world.clock)
        .execute(
            actor,
            world.organization,
            world.project,
            text,
            language(tongue),
            separator,
        )
        .await;
    world.csv.exported = Some(exported);
}

#[then(expr = "el archivo se llama {string}")]
fn file_name(world: &mut SearchWorld, name: String) {
    assert_eq!(format!("{}.csv", exported(world).project_key), name);
}

#[then(regex = r"^la cabecera del archivo es «(.*)»$")]
fn header(world: &mut SearchWorld, expected: String) {
    assert_eq!(parse(&exported(world).csv)[0].join(","), expected);
}

#[then(expr = "el archivo lista, en este orden, {string}")]
fn lists(world: &mut SearchWorld, keys: String) {
    let records = parse(&exported(world).csv);
    let listed: Vec<_> = records[1..]
        .iter()
        .map(|record| record[0].as_str())
        .collect();
    assert_eq!(listed.join(", "), keys);
}

#[then(expr = "en el archivo, {string} tiene")]
fn has_cells(world: &mut SearchWorld, key: String, step: &Step) {
    for row in &step.table.as_ref().expect("the step has a table").rows[1..] {
        assert_eq!(cell(world, &key, &row[0]), row[1], "column {:?}", row[0]);
    }
}

#[then(expr = "en el archivo, {string} tiene esta descripción")]
fn has_description(world: &mut SearchWorld, key: String, step: &Step) {
    assert_eq!(cell(world, &key, "Descripción"), docstring(step));
}

#[then("el archivo empieza con la marca de UTF-8 y sus filas terminan en CRLF")]
fn spreadsheet_friendly(world: &mut SearchWorld) {
    let csv = &exported(world).csv;
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.ends_with("\r\n"));
    let first = csv.split('\n').next().unwrap();
    assert!(first.ends_with('\r'));
}

#[then(regex = r"^el archivo contiene «(.*)»$")]
fn contains(world: &mut SearchWorld, expected: String) {
    let csv = &exported(world).csv;
    assert!(csv.contains(&expected), "{csv:?}");
}

#[then("no se exporta porque no tiene permiso")]
fn not_allowed(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &ExportIssuesError::NotAllowed);
}

#[then("no se exporta porque el proyecto no se encuentra")]
fn not_found(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &ExportIssuesError::NotFound);
}

#[then("no se exporta porque la búsqueda no se entiende")]
fn not_a_query(world: &mut SearchWorld) {
    assert!(matches!(refusal(world), ExportIssuesError::Query(_)));
}

#[then(expr = "no se exporta porque el proyecto no conoce {string}")]
fn unknown(world: &mut SearchWorld, term: String) {
    let ExportIssuesError::UnknownValue(unknown) = refusal(world) else {
        panic!("not an unknown value: {:?}", world.csv.exported);
    };
    assert_eq!(unknown.term, term);
}
