use std::collections::BTreeSet;

/// How many people one text mentions at most; the rest are not looked for.
pub const MAX_MENTIONS: usize = 50;

/// The usernames a text mentions as `@username`, once each. The `@` of an
/// email address is not a mention, and the punctuation after a name is not
/// part of it. Whether an account has that name is asked elsewhere.
pub fn mentions(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut before = None;
    for (at, character) in text.char_indices() {
        if character == '@' && !before.is_some_and(|c: char| c.is_alphanumeric() || is_separator(c))
        {
            let name: String = text[at + 1..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || is_separator(*c))
                .collect();
            let name = name.trim_end_matches(is_separator).to_ascii_lowercase();
            if !name.is_empty() {
                found.insert(name);
                if found.len() == MAX_MENTIONS {
                    break;
                }
            }
        }
        before = Some(character);
    }
    found
}

/// What a username may have between its letters and digits.
fn is_separator(character: char) -> bool {
    matches!(character, '.' | '_' | '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        mentions(text).into_iter().collect()
    }

    #[test]
    fn finds_each_username_once_without_the_punctuation_after_it() {
        assert_eq!(
            names("@ana.ruiz, mira esto (@luis). ¿@Luis? — @sara_2..."),
            ["ana.ruiz", "luis", "sara_2"]
        );
        assert_eq!(names("ñ @ana\n@luis"), ["ana", "luis"]);
    }

    #[test]
    fn an_email_address_or_a_lone_sign_is_not_a_mention() {
        assert!(names("ana@ceiba.dev a.@luis @ @. @ñu").is_empty());
    }

    #[test]
    fn looks_for_a_limited_number_of_people() {
        let text: String = (0..80).map(|n| format!("@user{n} ")).collect();
        assert_eq!(names(&text).len(), MAX_MENTIONS);
    }
}
