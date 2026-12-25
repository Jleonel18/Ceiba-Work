//! The words and signs of a query, each with where it is.

use super::tree::Operator;
use super::words::is_word_character;
use super::{QueryError, QueryProblem};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Kind {
    Word(String),
    Quoted(String),
    Open,
    Close,
    Comma,
    Operator(Operator),
    Plus,
    /// A character the language has no use for.
    Unknown,
}

/// A piece of the text, from character `at` to character `end`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) kind: Kind,
    pub(super) at: usize,
    pub(super) end: usize,
}

pub(super) fn tokens(characters: &[char]) -> Result<Vec<Token>, QueryError> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(&character) = characters.get(at) {
        let followed_by = |sign: char| characters.get(at + 1) == Some(&sign);
        let (kind, end) = match character {
            _ if character.is_whitespace() => {
                at += 1;
                continue;
            }
            '(' => (Kind::Open, at + 1),
            ')' => (Kind::Close, at + 1),
            ',' => (Kind::Comma, at + 1),
            '+' => (Kind::Plus, at + 1),
            '=' => (Kind::Operator(Operator::Equal), at + 1),
            '~' => (Kind::Operator(Operator::Matches), at + 1),
            '!' if followed_by('=') => (Kind::Operator(Operator::NotEqual), at + 2),
            '!' if followed_by('~') => (Kind::Operator(Operator::NotMatches), at + 2),
            '>' if followed_by('=') => (Kind::Operator(Operator::GreaterOrEqual), at + 2),
            '>' => (Kind::Operator(Operator::Greater), at + 1),
            '<' if followed_by('=') => (Kind::Operator(Operator::LessOrEqual), at + 2),
            '<' => (Kind::Operator(Operator::Less), at + 1),
            '"' | '\'' => quoted(characters, at)?,
            _ if is_word_character(character) => {
                let length = characters[at..]
                    .iter()
                    .take_while(|next| is_word_character(**next))
                    .count();
                let word = characters[at..at + length].iter().collect();
                (Kind::Word(word), at + length)
            }
            _ => (Kind::Unknown, at + 1),
        };
        tokens.push(Token { kind, at, end });
        at = end;
    }
    Ok(tokens)
}

/// The quoted text that opens at `start`, and where it ends. Only the quotes
/// and the backslash are escaped; any other backslash is itself.
fn quoted(characters: &[char], start: usize) -> Result<(Kind, usize), QueryError> {
    let quote = characters[start];
    let mut text = String::new();
    let mut at = start + 1;
    while let Some(&character) = characters.get(at) {
        match (character, characters.get(at + 1)) {
            ('\\', Some(&escaped @ ('"' | '\'' | '\\'))) => {
                text.push(escaped);
                at += 2;
            }
            _ if character == quote => return Ok((Kind::Quoted(text), at + 1)),
            _ => {
                text.push(character);
                at += 1;
            }
        }
    }
    Err(QueryError {
        problem: QueryProblem::UnclosedText,
        at: start,
        term: None,
    })
}
