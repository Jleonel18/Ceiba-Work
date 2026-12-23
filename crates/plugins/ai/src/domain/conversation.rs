/// The most characters of a question.
pub const MAX_QUESTION_LENGTH: usize = 4_000;

/// The most characters of an earlier answer, with its ideas. No model
/// writes one this long: whoever asks does not decide how much is sent.
const MAX_ANSWER_LENGTH: usize = 40_000;

/// The latest turns the model is told; what was said before is forgotten.
pub const MAX_TURNS: usize = 21;

/// What an idea would be if it were created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdeaKind {
    Epic,
    Story,
    Task,
    Bug,
}

impl IdeaKind {
    pub const ALL: [Self; 4] = [Self::Epic, Self::Story, Self::Task, Self::Bug];

    /// The name of the type of issue.
    pub fn id(self) -> &'static str {
        match self {
            Self::Epic => "epic",
            Self::Story => "story",
            Self::Task => "task",
            Self::Bug => "bug",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.id() == id)
    }
}

/// An issue the model proposes. It is not one until a person creates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Idea {
    pub kind: IdeaKind,
    pub title: String,
    /// In Markdown.
    pub description: String,
}

impl Idea {
    /// `None` without a title. A title is one line.
    pub fn new(kind: IdeaKind, title: &str, description: &str) -> Option<Self> {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        (!title.is_empty()).then(|| Self {
            kind,
            title,
            description: description.trim().to_owned(),
        })
    }
}

/// What the model answers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    /// In Markdown.
    pub text: String,
    pub ideas: Vec<Idea>,
}

/// Something said in a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turn {
    Person(String),
    Assistant(Reply),
}

impl Turn {
    fn is_person(&self) -> bool {
        matches!(self, Self::Person(_))
    }

    fn length(&self) -> usize {
        match self {
            Self::Person(text) => text.chars().count(),
            Self::Assistant(reply) => {
                let ideas = reply.ideas.iter();
                let ideas = ideas
                    .map(|idea| idea.title.chars().count() + idea.description.chars().count())
                    .sum::<usize>();
                reply.text.chars().count() + ideas
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationViolation {
    /// It asks nothing.
    Empty,
    TooLong,
    /// The person and the assistant do not take turns, or the person does
    /// not have the last word.
    OutOfOrder,
}

/// What was said until now, which ends with the question to answer. The
/// person's browser keeps it: Ceiba does not store it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation(Vec<Turn>);

impl Conversation {
    pub fn new(mut turns: Vec<Turn>) -> Result<Self, ConversationViolation> {
        let in_order = turns
            .iter()
            .rev()
            .enumerate()
            .all(|(place, turn)| turn.is_person() == place.is_multiple_of(2));
        match turns.last() {
            None => return Err(ConversationViolation::Empty),
            Some(_) if !in_order => return Err(ConversationViolation::OutOfOrder),
            Some(_) => {}
        }
        // An odd number of the latest: the first is of the person.
        turns.drain(..turns.len().saturating_sub(MAX_TURNS));
        if !turns[0].is_person() {
            turns.remove(0);
        }
        for turn in &turns {
            let most = match turn {
                Turn::Person(text) if text.trim().is_empty() => {
                    return Err(ConversationViolation::Empty);
                }
                Turn::Person(_) => MAX_QUESTION_LENGTH,
                Turn::Assistant(_) => MAX_ANSWER_LENGTH,
            };
            if turn.length() > most {
                return Err(ConversationViolation::TooLong);
            }
        }
        Ok(Self(turns))
    }

    pub fn turns(&self) -> &[Turn] {
        &self.0
    }

    /// What the person asks now.
    pub fn question(&self) -> &str {
        match self.0.last() {
            Some(Turn::Person(text)) => text,
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn person(text: &str) -> Turn {
        Turn::Person(text.to_owned())
    }

    fn assistant(text: &str) -> Turn {
        Turn::Assistant(Reply {
            text: text.to_owned(),
            ideas: Vec::new(),
        })
    }

    #[test]
    fn the_person_starts_and_ends_and_they_take_turns() {
        let refused = |turns| Conversation::new(turns).unwrap_err();
        assert_eq!(refused(vec![]), ConversationViolation::Empty);
        for turns in [
            vec![assistant("a")],
            vec![person("a"), assistant("b")],
            vec![person("a"), person("b")],
        ] {
            assert_eq!(refused(turns), ConversationViolation::OutOfOrder);
        }
        let kept = Conversation::new(vec![assistant("hello"), person("a")]).unwrap();
        assert_eq!(kept.turns(), [person("a")]);
    }

    #[test]
    fn only_the_latest_turns_are_kept() {
        let mut turns: Vec<_> = (0..40)
            .flat_map(|turn| [person(&turn.to_string()), assistant("yes")])
            .collect();
        turns.push(person("last"));
        let kept = Conversation::new(turns).unwrap();
        assert_eq!(kept.turns().len(), MAX_TURNS);
        assert_eq!(kept.turns()[0], person("30"));
        assert_eq!(kept.question(), "last");
    }

    #[test]
    fn an_answer_that_no_model_gave_is_not_sent() {
        let long = "a".repeat(MAX_ANSWER_LENGTH + 1);
        let turns = vec![person("a"), assistant(&long), person("b")];
        let refused = Conversation::new(turns).unwrap_err();
        assert_eq!(refused, ConversationViolation::TooLong);
    }
}
