/// The key of an issue in a text: `TIE-12`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mention {
    /// In upper case, as keys are.
    pub project_key: String,
    pub number: u32,
}

/// The issues a text names, in any case, each as many times as it does. It
/// does not know which projects exist: `UTF-8` is one more.
///
/// The key and the number stand on their own, between anything that is not
/// a letter or a digit: `feature/tie-12-pay` names one, `TIE-12b` does not.
pub fn mentions(text: &str) -> impl Iterator<Item = Mention> + '_ {
    let words: Vec<(usize, &str)> = text
        .split(|character: char| !character.is_alphanumeric())
        .map(|word| (word.as_ptr() as usize - text.as_ptr() as usize, word))
        .collect();
    let pairs: Vec<Mention> = words
        .windows(2)
        .filter_map(|pair| {
            let [(start, key), (number_start, number)] = pair else {
                return None;
            };
            let between = text.get(start + key.len()..*number_start)?;
            let is_key = (2..=10).contains(&key.len())
                && key.starts_with(|first: char| first.is_ascii_alphabetic())
                && key.chars().all(|letter| letter.is_ascii_alphanumeric());
            let is_number =
                !number.starts_with('0') && number.chars().all(|digit| digit.is_ascii_digit());
            (between == "-" && is_key && is_number)
                .then(|| number.parse().ok())
                .flatten()
                .map(|number| Mention {
                    project_key: key.to_ascii_uppercase(),
                    number,
                })
        })
        .collect();
    pairs.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<String> {
        mentions(text)
            .map(|mention| format!("{}-{}", mention.project_key, mention.number))
            .collect()
    }

    #[test]
    fn an_issue_is_named_by_its_key_on_its_own() {
        assert_eq!(found("feature/tie-12-pay"), ["TIE-12"]);
        assert_eq!(
            found("TIE-1,TIE-2: ñandú TIE-3"),
            ["TIE-1", "TIE-2", "TIE-3"]
        );
        assert_eq!(found("fix_app2-7_now"), ["APP2-7"]);
        for text in [
            "", "-", "TIE-", "-12", "TIE-012", "TIE-0", "TIE--12", "TIE 12",
        ] {
            assert_eq!(found(text), Vec::<String>::new(), "{text}");
        }
        for text in ["TIE-12b", "ñTIE-12", "2TIE-12", "TIE-99999999999", "A-1"] {
            assert_eq!(found(text), Vec::<String>::new(), "{text}");
        }
    }
}
