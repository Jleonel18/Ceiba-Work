//! Steps of the scenarios about reading and writing a query.

use ceiba_search::domain::{Language, Query, QueryProblem};
use cucumber::{then, when};

use crate::support::SearchWorld;

fn query(world: &SearchWorld) -> &Query {
    match &world.read {
        Some(Ok(query)) => query,
        other => panic!("the text was not read as a query: {other:?}"),
    }
}

fn problem(words: &str) -> QueryProblem {
    match words {
        "es demasiado larga" => QueryProblem::TooLong,
        "no se esperaba" => QueryProblem::Unexpected,
        "falta cerrar el texto" => QueryProblem::UnclosedText,
        "no conoce el campo" => QueryProblem::UnknownField,
        "no conoce la función" => QueryProblem::UnknownFunction,
        "no conoce la palabra" => QueryProblem::UnknownWord,
        "el operador no se admite" => QueryProblem::OperatorNotAllowed,
        "el valor no es válido" => QueryProblem::InvalidValue,
        "es demasiado compleja" => QueryProblem::TooComplex,
        other => panic!("unknown problem {other:?}"),
    }
}

#[when(regex = r"^se lee la búsqueda «(.*)»$")]
fn read(world: &mut SearchWorld, text: String) {
    world.read = Some(Query::parse(&text));
}

#[then(regex = r"^en español se escribe «(.*)»$")]
fn written_in_spanish(world: &mut SearchWorld, expected: String) {
    assert_eq!(query(world).written(Language::Spanish), expected);
}

#[then(regex = r"^en inglés se escribe «(.*)»$")]
fn written_in_english(world: &mut SearchWorld, expected: String) {
    assert_eq!(query(world).written(Language::English), expected);
}

#[then("lo escrito en inglés y en español se lee como la misma búsqueda")]
fn reads_back(world: &mut SearchWorld) {
    let query = query(world);
    for language in [Language::English, Language::Spanish] {
        assert_eq!(Query::parse(&query.written(language)).as_ref(), Ok(query));
    }
}

#[then(regex = r"^se rechaza porque (.+) en la posición (\d+) con el término «(.*)»$")]
fn rejected_at(world: &mut SearchWorld, words: String, at: usize, term: String) {
    let Some(Err(error)) = &world.read else {
        panic!("the text was not rejected: {:?}", world.read);
    };
    assert_eq!(
        (error.problem, error.at, error.term.as_deref().unwrap_or("")),
        (problem(&words), at, term.as_str()),
    );
}

#[then(regex = r"^se rechaza porque (es demasiado (?:larga|compleja))$")]
fn rejected(world: &mut SearchWorld, words: String) {
    let Some(Err(error)) = &world.read else {
        panic!("the text was not rejected: {:?}", world.read);
    };
    assert_eq!(error.problem, problem(&words));
}

#[then("la búsqueda se acepta")]
fn accepted(world: &mut SearchWorld) {
    query(world);
}

/// `count` items, joined.
fn repeated(count: usize, separator: &str, item: impl Fn(usize) -> String) -> String {
    (0..count).map(item).collect::<Vec<_>>().join(separator)
}

#[when(regex = r"^se lee una búsqueda con (\d+) (.+)$")]
fn read_at_the_limit(world: &mut SearchWorld, count: usize, what: String) {
    let text = match what.as_str() {
        "caracteres" => {
            let start = "texto ~ ";
            format!("{start}{}", "a".repeat(count - start.len()))
        }
        "comparaciones" => repeated(count, " o ", |_| "tipo=bug".to_owned()),
        "valores en las listas" => format!(
            "clave en ({}) o clave en ({})",
            repeated(count - 1, ",", |n| format!("P-{n}")),
            "P-0"
        ),
        "paréntesis anidados" => format!("{}tipo = bug{}", "(".repeat(count), ")".repeat(count)),
        "criterios de orden" => {
            let fields = ["key", "type", "status", "group", "priority", "points"];
            format!("order by {}", fields[..count].join(", "))
        }
        other => panic!("unknown limit {other:?}"),
    };
    world.read = Some(Query::parse(&text));
}

#[when("se lee una búsqueda corta cuya forma canónica pasa de 2000 caracteres")]
fn read_one_that_grows(world: &mut SearchWorld) {
    let text = repeated(100, "o ", |_| "vence>hoy()".to_owned());
    assert!(text.chars().count() <= 2000);
    world.read = Some(Query::parse(&text));
}
