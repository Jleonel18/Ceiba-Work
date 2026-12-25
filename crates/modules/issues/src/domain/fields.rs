//! The fields an issue gets after it is created (E4-2): the assignee, the
//! priority, the points, the epic it hangs from, its labels and its dates.
//!
//! They are value objects: they check their own rules, so a change of an
//! issue cannot leave one of them half valid.

use std::fmt;

use ceiba_kernel::is_storable;
use time::{Date, Month};

/// The priority of an issue, from the lowest to the highest (E4-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Lowest,
    Low,
    Medium,
    High,
    Highest,
}

impl Priority {
    /// Every priority, from the lowest to the highest.
    pub const ALL: [Self; 5] = [
        Self::Lowest,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Highest,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lowest => "lowest",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Highest => "highest",
        }
    }

    /// The priority written as the API writes it; `None` for another word.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "lowest" => Some(Self::Lowest),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "highest" => Some(Self::Highest),
            _ => None,
        }
    }
}

impl fmt::Display for Priority {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The points of an issue: a whole number, zero or more (E4-2). An epic has
/// none (D40).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IssuePoints(u32);

impl IssuePoints {
    pub fn new(points: u32) -> Self {
        Self(points)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for IssuePoints {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// A civil date, without a time or a time zone, written `2026-12-31`
/// (E4-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IssueDate(Date);

impl IssueDate {
    /// A date as it travels in the API; anything else is malformed.
    pub fn parse(text: &str) -> Result<Self, DateViolation> {
        let mut parts = text.split('-');
        let (Some(year), Some(month), Some(day), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(DateViolation::Malformed);
        };
        // Only digits: parsing a number alone would also take a sign, and
        // «+026-+1-+5» would be a date.
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if year.len() != 4
            || month.len() != 2
            || day.len() != 2
            || !(digits(year) && digits(month) && digits(day))
        {
            return Err(DateViolation::Malformed);
        }
        let year: i32 = year.parse().map_err(|_| DateViolation::Malformed)?;
        let month: u8 = month.parse().map_err(|_| DateViolation::Malformed)?;
        let day: u8 = day.parse().map_err(|_| DateViolation::Malformed)?;
        let month = Month::try_from(month).map_err(|_| DateViolation::Malformed)?;
        Date::from_calendar_date(year, month, day)
            .map(Self)
            .map_err(|_| DateViolation::Malformed)
    }

    pub fn date(self) -> Date {
        self.0
    }
}

impl fmt::Display for IssueDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let date = self.0;
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        )
    }
}

/// Why a date is not one (E4-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateViolation {
    /// Not a date written `YYYY-MM-DD`.
    Malformed,
}

/// How many labels an issue may have (E4-2).
pub const MAX_LABELS: usize = 10;

/// How many characters a label may have (E4-2).
pub const MAX_LABEL_CHARS: usize = 32;

/// A label of an issue, kept without spaces at the sides (E4-2).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Label(String);

impl Label {
    pub fn new(text: &str) -> Result<Self, LabelViolation> {
        let text = text.trim();
        if text.is_empty() {
            return Err(LabelViolation::Empty);
        }
        if text.chars().count() > MAX_LABEL_CHARS {
            return Err(LabelViolation::TooLong);
        }
        // A comma separates labels in the interface; a label that carried
        // one could not be written back without splitting it (E4-2).
        if text.contains(',') || !is_storable(text) {
            return Err(LabelViolation::InvalidCharacter);
        }
        Ok(Self(text.to_owned()))
    }

    /// A label already checked, as an adapter reads it.
    pub fn restore(text: String) -> Self {
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `text` names this label: without the spaces at the sides and
    /// ignoring case (E4-2).
    pub fn is_named(&self, text: &str) -> bool {
        self.0.to_lowercase() == text.trim().to_lowercase()
    }
}

/// The labels an issue is asked to have when those of `remove` are taken
/// from it and then those of `add` it does not have are added (E8-4).
/// [`Labels::new`] checks the result.
pub fn relabelled(current: &[Label], remove: &[String], add: &[String]) -> Vec<String> {
    let mut labels: Vec<Label> = current
        .iter()
        .filter(|label| !remove.iter().any(|text| label.is_named(text)))
        .cloned()
        .collect();
    for text in add {
        if !labels.iter().any(|label| label.is_named(text)) {
            labels.push(Label::restore(text.clone()));
        }
    }
    labels.into_iter().map(|label| label.0).collect()
}

impl fmt::Display for Label {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Why a label is not one (E4-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelViolation {
    Empty,
    TooLong,
    /// More labels than [`MAX_LABELS`].
    TooMany,
    /// The same label twice, ignoring case.
    Repeated,
    /// A comma, since the interface separates labels with them (E4-2), or
    /// the NUL character, which not every storage engine can keep.
    InvalidCharacter,
}

/// The labels of an issue, in the order they were given, without repeats
/// ignoring case (E4-2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels(Vec<Label>);

impl Labels {
    pub fn new(texts: &[String]) -> Result<Self, LabelViolation> {
        if texts.len() > MAX_LABELS {
            return Err(LabelViolation::TooMany);
        }
        let mut labels: Vec<Label> = Vec::with_capacity(texts.len());
        for text in texts {
            let label = Label::new(text)?;
            if labels.iter().any(|kept| kept.is_named(label.as_str())) {
                return Err(LabelViolation::Repeated);
            }
            labels.push(label);
        }
        // One order for everyone: the storage and the interface see the
        // same list, and comparing two sets does not depend on how they
        // were typed.
        labels.sort_by_key(|label| label.as_str().to_lowercase());
        Ok(Self(labels))
    }

    /// Labels already checked, as an adapter reads them.
    pub fn restore(labels: Vec<Label>) -> Self {
        Self(labels)
    }

    pub fn as_slice(&self) -> &[Label] {
        &self.0
    }

    pub fn iter(&self) -> impl Iterator<Item = &Label> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The labels as one text, for the history of a change.
    pub fn joined(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| {
            self.0
                .iter()
                .map(Label::as_str)
                .collect::<Vec<&str>>()
                .join(", ")
        })
    }
}

/// The field of an issue a change touches (E4-2), as the history names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueField {
    Title,
    Description,
    Assignee,
    Priority,
    Points,
    /// The epic a story, a task or a bug hangs from, or the parent issue of
    /// a subtask.
    Parent,
    Labels,
    StartDate,
    DueDate,
    /// The sprint of a story, a task or a bug (E6-2, D55).
    Sprint,
    /// The version it is delivered in (E7-1, D84).
    Version,
    /// The issues that must be done before it (E4-9, D78).
    BlockedBy,
}

impl IssueField {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Description => "description",
            Self::Assignee => "assignee",
            Self::Priority => "priority",
            Self::Points => "points",
            Self::Parent => "parent",
            Self::Labels => "labels",
            Self::StartDate => "start_date",
            Self::DueDate => "due_date",
            Self::Sprint => "sprint",
            Self::Version => "version",
            Self::BlockedBy => "blocked_by",
        }
    }

    /// Whether a change of this field keeps its values before and after.
    /// The description does not: the history is append-only, so text that
    /// someone removes from a description would stay there for good. Its
    /// change is recorded, with who made it and when, without the text, as
    /// `IssueCreated` leaves it out (D40, D45).
    pub fn keeps_values(self) -> bool {
        !matches!(self, Self::Description)
    }
}

/// One field that a change of an issue modifies (E4-2), with its value
/// before and after as one text, or none for a field that does not keep
/// them ([`IssueField::keeps_values`]). The use case turns each one into an
/// event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChange {
    pub field: IssueField,
    pub old: Option<String>,
    pub new: Option<String>,
}
