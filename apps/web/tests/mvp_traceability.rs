//! Every story of the MVP of the server is tested on every layer it has
//! (E13-3, D58).
//!
//! The stories are those of `docs/historias-de-usuario.md` whose column
//! «Sprint» is S1 to S6. Each one needs, unless it is excused below with its
//! reason:
//!
//! - a Gherkin scenario tagged with its ID against the use cases of a module
//!   (`crates/modules/*/tests/features`, D16);
//! - one against the API (`crates/adapters/http/tests/features`, D27);
//! - one against the state of the interface (`crates/ui/tests/features`, D34);
//! - a browser smoke test in `apps/web/smoke/` that walks it and says so in a
//!   `// Covers:` line of its opening comment (D34, D58). A story only
//!   mentioned elsewhere in the comment does not count.
//!
//! A tag counts on the feature or on one of its scenarios. This says that
//! every story has tests on each layer, not that those tests are complete.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Stories excused from a layer, with the reason.
const EXCUSED: &[(&str, Layer, &str)] = &[
    (
        "E13-5",
        Layer::Module,
        "the language is chosen and remembered by the interface only (D35)",
    ),
    (
        "E13-5",
        Layer::Api,
        "the API answers codes without text; it has no language (D27, D35)",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    Module,
    Api,
    Interface,
    Smoke,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Whether `word` is a story ID such as `E4-1`.
fn is_story_id(word: &str) -> bool {
    let Some(rest) = word.strip_prefix('E') else {
        return false;
    };
    let Some((epic, number)) = rest.split_once('-') else {
        return false;
    };
    !epic.is_empty()
        && !number.is_empty()
        && epic.chars().all(|c| c.is_ascii_digit())
        && number.chars().all(|c| c.is_ascii_digit())
}

/// The stories of the MVP of the server: a row of a table of stories whose
/// sprint starts with S1 to S6 (`S2 · parcial`, `S3–S6`).
fn mvp_stories() -> Vec<String> {
    let text = read(&root().join("docs/historias-de-usuario.md"));
    text.lines()
        .filter_map(|line| {
            let mut cells = line.split('|').map(str::trim).skip(1);
            let id = cells.next()?;
            let sprint = cells.next()?;
            let number: u32 = sprint
                .strip_prefix('S')?
                .chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .ok()?;
            (is_story_id(id) && (1..=6).contains(&number)).then(|| id.to_owned())
        })
        .collect()
}

/// The `.feature` files under `dir`, at any depth.
fn feature_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            feature_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "feature") {
            found.push(path);
        }
    }
}

/// The story IDs tagged in the features of `dirs`, on a feature or on a
/// scenario.
fn tagged(dirs: &[PathBuf]) -> BTreeSet<String> {
    let mut files = Vec::new();
    for dir in dirs {
        feature_files(dir, &mut files);
    }
    files
        .iter()
        .flat_map(|file| {
            read(file)
                .lines()
                .filter(|line| line.trim_start().starts_with('@'))
                .flat_map(|line| {
                    line.split_whitespace()
                        .filter_map(|tag| tag.strip_prefix('@'))
                        .filter(|tag| is_story_id(tag))
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The story IDs the smoke tests say they walk, in the `// Covers:` lines
/// of their opening comment.
fn named_by_smoke_tests() -> BTreeSet<String> {
    let dir = root().join("apps/web/smoke");
    let entries = fs::read_dir(&dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "js"))
        .flat_map(|path| {
            read(&path)
                .lines()
                .take_while(|line| line.starts_with("//"))
                .filter_map(|line| line.strip_prefix("// Covers:"))
                .flat_map(|line| {
                    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                        .filter(|word| is_story_id(word))
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn module_dirs() -> Vec<PathBuf> {
    let modules = root().join("crates/modules");
    fs::read_dir(&modules)
        .unwrap_or_else(|error| panic!("{}: {error}", modules.display()))
        .flatten()
        .map(|entry| entry.path().join("tests/features"))
        .collect()
}

/// The stories each layer tests.
fn layers() -> [(Layer, BTreeSet<String>); 4] {
    [
        (Layer::Module, tagged(&module_dirs())),
        (
            Layer::Api,
            tagged(&[root().join("crates/adapters/http/tests/features")]),
        ),
        (
            Layer::Interface,
            tagged(&[root().join("crates/ui/tests/features")]),
        ),
        (Layer::Smoke, named_by_smoke_tests()),
    ]
}

fn excused(story: &str, layer: Layer) -> bool {
    EXCUSED
        .iter()
        .any(|(id, excused_layer, _)| *id == story && *excused_layer == layer)
}

#[test]
fn the_stories_of_the_mvp_are_read_from_the_table() {
    let stories = mvp_stories();
    // The MVP of the server of D23 (29 stories when D58 closed it). The
    // exact number is not checked, so that a story Notion moves into or out
    // of S1 to S6 does not break the build; these show the table is read.
    for id in ["E1-1", "E1-11", "E3-5", "E6-4", "E13-3", "E13-5"] {
        assert!(
            stories.iter().any(|story| story == id),
            "{id} is missing: is the table of docs/historias-de-usuario.md still `| ID | Sprint | …`? {stories:?}"
        );
    }
    let unique: BTreeSet<&String> = stories.iter().collect();
    assert_eq!(
        unique.len(),
        stories.len(),
        "a story is listed twice: {stories:?}"
    );
    assert!(
        !stories.iter().any(|story| story == "E13-1"),
        "E13-1 is the local mode, S7"
    );
}

#[test]
fn every_story_of_the_mvp_is_tested_on_every_layer() {
    let layers = layers();
    let missing: Vec<String> = mvp_stories()
        .iter()
        .flat_map(|story| {
            layers
                .iter()
                .filter(|(layer, found)| !found.contains(story) && !excused(story, *layer))
                .map(move |(layer, _)| format!("{story}: {layer:?}"))
        })
        .collect();
    assert!(missing.is_empty(), "stories without tests: {missing:#?}");
}

#[test]
fn every_excuse_is_still_needed() {
    let stories = mvp_stories();
    let layers = layers();
    for (story, layer, reason) in EXCUSED {
        assert!(
            stories.iter().any(|id| id == story),
            "{story} is excused ({reason}) but is not in the MVP"
        );
        let tested = layers
            .iter()
            .any(|(found_layer, found)| found_layer == layer && found.contains(*story));
        assert!(
            !tested,
            "{story} is excused from {layer:?} ({reason}) but has tests there: remove the excuse"
        );
    }
}
