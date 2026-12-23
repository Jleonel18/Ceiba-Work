/// The most characters of a question.
pub const MAX_QUESTION_LENGTH: usize = 4_000;

/// The most characters resent of an earlier answer, with its ideas: whoever
/// asks does not decide how much is sent. A longer one is cut.
const MAX_ANSWER_LENGTH: usize = 40_000;

/// The most characters of the title of an issue.
pub const MAX_TITLE_LENGTH: usize = 255;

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
    /// `None` without a title. A title is one line, and is shortened to what
    /// fits in the one of an issue.
    pub fn new(kind: IdeaKind, title: &str, description: &str) -> Option<Self> {
        let mut title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.chars().count() > MAX_TITLE_LENGTH {
            title = title.chars().take(MAX_TITLE_LENGTH - 1).collect();
            title.truncate(title.trim_end().len());
            title.push('…');
        }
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

impl Reply {
    /// Its first characters, and of its ideas those that fit whole after
    /// them.
    fn cut(&mut self, most: usize) {
        if let Some((end, _)) = self.text.char_indices().nth(most) {
            self.text.truncate(end);
        }
        let mut length = self.text.chars().count();
        self.ideas.retain(|idea| {
            length += idea.title.chars().count() + idea.description.chars().count();
            length <= most
        });
    }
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
        for turn in &mut turns {
            match turn {
                Turn::Person(text) if text.trim().is_empty() => {
                    return Err(ConversationViolation::Empty);
                }
                Turn::Person(text) if text.chars().count() > MAX_QUESTION_LENGTH => {
                    return Err(ConversationViolation::TooLong);
                }
                Turn::Person(_) => {}
                Turn::Assistant(reply) => reply.cut(MAX_ANSWER_LENGTH),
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
    fn an_earlier_answer_that_is_too_long_is_cut() {
        let idea = |length| Idea::new(IdeaKind::Task, "t", &"ñ".repeat(length)).unwrap();
        let reply = |text: usize, ideas| {
            Turn::Assistant(Reply {
                text: "ñ".repeat(text),
                ideas,
            })
        };
        let kept = |answer| {
            let turns = vec![person("a"), answer, person("b")];
            Conversation::new(turns).unwrap().turns()[1].clone()
        };
        let whole = reply(MAX_ANSWER_LENGTH - 10, vec![idea(9)]);
        assert_eq!(kept(whole.clone()), whole);
        let long = reply(MAX_ANSWER_LENGTH - 10, vec![idea(9), idea(1)]);
        assert_eq!(kept(long), whole);
        let long = reply(MAX_ANSWER_LENGTH + 1, vec![idea(1)]);
        assert_eq!(kept(long), reply(MAX_ANSWER_LENGTH, Vec::new()));
    }

    #[test]
    fn the_title_of_an_idea_fits_in_an_issue() {
        let title = |length| {
            Idea::new(IdeaKind::Task, &"ñ".repeat(length), "")
                .unwrap()
                .title
        };
        assert_eq!(title(MAX_TITLE_LENGTH), "ñ".repeat(MAX_TITLE_LENGTH));
        let short = title(MAX_TITLE_LENGTH + 1);
        assert_eq!(short.chars().count(), MAX_TITLE_LENGTH);
        assert!(short.ends_with("ñ…"));
    }
}
