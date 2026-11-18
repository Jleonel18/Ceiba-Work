//! The project codes of the server (E3-5) come from the random source of the system.

#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use ceiba_projects::application::ports::ProjectCodeGenerator;
use ceiba_projects::domain::ProjectCode;
use ceiba_security::RandomProjectCodeGenerator;

fn codes(how_many: usize) -> Vec<String> {
    let generator = RandomProjectCodeGenerator;
    (0..how_many)
        .map(|_| generator.generate().unwrap().to_string())
        .collect()
}

#[test]
fn a_generated_code_is_a_valid_project_code() {
    for code in codes(100) {
        let parsed = ProjectCode::parse(&code).unwrap();
        assert_eq!(parsed.to_string(), code);
    }
}

#[test]
fn generated_codes_do_not_repeat() {
    let generated = codes(1000);
    let distinct: HashSet<_> = generated.iter().collect();
    assert_eq!(distinct.len(), generated.len());
}

/// 12 000 symbols: each of the 32 is expected about 375 times, so missing
/// one means the source is broken, not unlucky.
#[test]
fn every_symbol_of_the_alphabet_shows_up() {
    let seen: HashSet<char> = codes(1000)
        .iter()
        .flat_map(|code| code.chars())
        .filter(|symbol| *symbol != '-')
        .collect();
    assert_eq!(seen.len(), 32, "{seen:?}");
}
