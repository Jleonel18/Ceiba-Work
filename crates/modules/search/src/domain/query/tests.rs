//! Properties of the language over many queries and texts: what is written
//! reads back, errors say where they are and nothing makes reading panic.

#![allow(clippy::unwrap_used)]

use super::words::is_reserved;
use super::{MAX_NESTING, Query, QueryProblem};
use crate::domain::Language;

const BOTH: [Language; 2] = [Language::English, Language::Spanish];

/// A small deterministic generator (xorshift), so that a failure repeats.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }

    fn pick<'a>(&mut self, options: &[&'a str]) -> &'a str {
        options[self.below(options.len())]
    }
}

/// Texts that need quotes, escapes or neither.
const TEXTS: &[&str] = &[
    "luis",
    "PC-12",
    "2026-12-24",
    "\"En curso\"",
    "'José Núñez'",
    "\"y\"",
    "\"NOT\"",
    "\"vacío\"",
    "\"\"",
    "\"a \\\"quoted\\\" word\"",
    "\"back\\\\slash\\n\"",
    "\"(x, y) = z\"",
    "\"🌳 árbol\"",
    "Á.B_c",
    "-x",
    "yo",
    "hoy",
];

const DATES: &[&str] = &[
    "2026-12-24",
    "today()",
    "hoy() - 7d",
    "today()+2w",
    "HOY() -3S",
    "today() - 0d",
];

fn value(random: &mut Random, field: &str) -> String {
    let value = match field {
        "type" => random.pick(&["epic", "Historia", "tarea", "bug", "SUBTAREA"]),
        "group" => random.pick(&["todo", "\"por hacer\"", "en_curso", "Done"]),
        "priority" => random.pick(&["lowest", "\"más baja\"", "media", "alta", "más_alta"]),
        "points" => random.pick(&["0", "8", "4294967295"]),
        "due" | "creada" => random.pick(DATES),
        "asignado" if random.below(4) == 0 => "currentUser()",
        "sprint" if random.below(4) == 0 => "sprintActivo()",
        _ => random.pick(TEXTS),
    };
    value.to_owned()
}

fn test(random: &mut Random) -> String {
    let field = random.pick(&[
        "clave", "type", "estado", "group", "asignado", "reporter", "priority", "points",
        "etiqueta", "sprint", "version", "padre", "due", "creada", "title",
    ]);
    let ordered = ["priority", "points", "due", "creada"].contains(&field);
    let empties = [
        "asignado", "priority", "points", "etiqueta", "sprint", "version", "padre", "due",
    ]
    .contains(&field);
    match random.below(5) {
        0 if empties => format!(
            "{field} {}",
            random.pick(&["IS EMPTY", "is not empty", "ESTÁ VACÍO", "no esta vacio"])
        ),
        1 => {
            let values: Vec<_> = (0..=random.below(2))
                .map(|_| value(random, field))
                .collect();
            let keyword = random.pick(&["IN", "en", "NOT IN", "NO EN"]);
            format!("{field} {keyword} ({})", values.join(", "))
        }
        2 if ordered => {
            let operator = random.pick(&[">", ">=", "<", "<="]);
            format!("{field} {operator} {}", value(random, field))
        }
        3 if field == "title" => {
            let operator = random.pick(&["~", "!~"]);
            format!("{field} {operator} {}", random.pick(TEXTS))
        }
        _ => {
            let operator = random.pick(&["=", "!="]);
            format!("{field} {operator} {}", value(random, field))
        }
    }
}

fn condition(random: &mut Random, depth: usize) -> String {
    let shape = if depth == 0 { 0 } else { random.below(6) };
    let not = random.pick(&["NOT ", "no "]);
    match shape {
        1 => format!("{not}({})", condition(random, depth - 1)),
        2 => format!("{not}{}", test(random)),
        3 => format!("({})", condition(random, depth - 1)),
        4 | 5 => {
            let join = if shape == 4 {
                random.pick(&[" AND ", " y "])
            } else {
                random.pick(&[" OR ", " o "])
            };
            let parts: Vec<_> = (0..2 + random.below(2))
                .map(|_| condition(random, depth - 1))
                .collect();
            parts.join(join)
        }
        _ => test(random),
    }
}

fn order(random: &mut Random) -> String {
    if random.below(2) == 0 {
        return String::new();
    }
    let mut fields = vec![
        "key",
        "tipo",
        "status",
        "prioridad",
        "due",
        "título",
        "rank",
    ];
    let sorts: Vec<_> = (0..1 + random.below(5))
        .map(|_| {
            let field = fields.remove(random.below(fields.len()));
            format!("{field}{}", random.pick(&["", " ASC", " desc"]))
        })
        .collect();
    let keyword = random.pick(&["ORDER BY", "ordenar por"]);
    format!(" {keyword} {}", sorts.join(", "))
}

#[test]
fn what_is_written_reads_back_as_the_same_query() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let mut read = 0;
    for _ in 0..3000 {
        let text = format!("{}{}", condition(&mut random, 3), order(&mut random));
        let query = match Query::parse(&text) {
            Ok(query) => query,
            // Only the longest ones may be refused.
            Err(error) => {
                assert_eq!(error.problem, QueryProblem::TooLong, "{text}");
                continue;
            }
        };
        read += 1;
        for language in BOTH {
            let written = query.written(language);
            assert_eq!(Query::parse(&written).as_ref(), Ok(&query), "{written}");
        }
    }
    assert!(read > 2500, "only {read} queries were read");
}

#[test]
fn positions_count_characters_not_bytes() {
    for before in ["título = 'ñandú 🌳'", "etiqueta = \"👨‍👩‍👧\"", "clave = é"] {
        let text = format!("{before} y ¿");
        let error = Query::parse(&text).unwrap_err();
        assert_eq!(error.at, text.chars().count() - 1, "{text}");
        assert_eq!(error.term.as_deref(), Some("¿"));
    }
}

#[test]
fn escapes_keep_quotes_and_backslashes() {
    let query = Query::parse(r#"title = 'it\'s \"x\" \\ \n'"#).unwrap();
    assert_eq!(
        query.written(Language::English),
        r#"title = "it's \"x\" \\ \\n""#
    );
    for unclosed in [r#"title = "a\""#, r#"title = "a\"#, "title = '"] {
        let error = Query::parse(unclosed).unwrap_err();
        assert_eq!((error.problem, error.at), (QueryProblem::UnclosedText, 8));
    }
}

#[test]
fn nesting_bombs_do_not_overflow_the_stack() {
    for bomb in ["(", "NOT ", "NOT (", "title IN ("] {
        let error = Query::parse(&bomb.repeat(100_000)).unwrap_err();
        assert_eq!(error.problem, QueryProblem::TooLong);
    }
    let error = Query::parse(&"(".repeat(2000)).unwrap_err();
    assert_eq!(
        (error.problem, error.at),
        (QueryProblem::TooComplex, MAX_NESTING)
    );
    let error = Query::parse(&"NOT ".repeat(500)).unwrap_err();
    assert_eq!((error.problem, error.at), (QueryProblem::Unexpected, 4));
}

#[test]
fn no_text_makes_reading_panic() {
    const PIECES: &[&str] = &[
        "(",
        ")",
        ",",
        "=",
        "!=",
        "!",
        ">",
        "<=",
        "~",
        "+",
        "-",
        "\"",
        "'",
        "\\",
        " ",
        "title",
        "due",
        "today",
        "yo",
        "not",
        "no",
        "in",
        "is",
        "empty",
        "and",
        "o",
        "order",
        "by",
        "7d",
        "-7",
        "d",
        "é",
        "🌳",
        "\u{301}",
        "\0",
        "2026-13-99",
        "999999999999",
    ];
    let mut random = Random(0x2545_f491_4f6c_dd1d);
    for _ in 0..5000 {
        let mut text = String::new();
        for _ in 0..random.below(16) {
            text.push_str(random.pick(PIECES));
            if random.below(2) == 0 {
                text.push(' ');
            }
        }
        match Query::parse(&text) {
            Ok(query) => {
                for language in BOTH {
                    let written = query.written(language);
                    assert_eq!(Query::parse(&written).as_ref(), Ok(&query), "{text:?}");
                }
            }
            Err(error) => assert!(error.at <= text.chars().count(), "{text:?}"),
        }
    }
    // And some that get far into a query.
    for _ in 0..3000 {
        let mut text = test(&mut random);
        let cut = random.below(text.chars().count());
        let kept: String = text.chars().take(cut).collect();
        text = format!("{kept}{}{}", random.pick(PIECES), random.pick(PIECES));
        if let Err(error) = Query::parse(&text) {
            assert!(error.at <= text.chars().count(), "{text:?}");
        }
    }
}

#[test]
fn reserved_words_are_written_quoted() {
    for word in ["y", "O", "en", "está", "Vacío", "order", "POR"] {
        assert!(is_reserved(word), "{word}");
        let query = Query::parse(&format!("estado = \"{word}\"")).unwrap();
        assert_eq!(
            query.written(Language::English),
            format!("status = \"{word}\"")
        );
    }
}

#[test]
fn a_query_too_long_once_written_points_inside_what_was_typed() {
    let text = vec!["vence>hoy()"; 100].join("o ");
    let error = Query::parse(&text).unwrap_err();
    assert_eq!(
        (error.problem, error.at),
        (QueryProblem::TooLong, text.chars().count())
    );
}
