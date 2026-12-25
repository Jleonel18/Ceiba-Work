//! The columns a saved filter shows in the list, in the order chosen (E8-2).

/// A column of the list of issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Column {
    Type,
    Key,
    Title,
    Status,
    Assignee,
    Reporter,
    Priority,
    Points,
    Labels,
    Sprint,
    Version,
    Parent,
    Start,
    Due,
    Created,
    Updated,
}

impl Column {
    pub const ALL: [Self; 16] = [
        Self::Type,
        Self::Key,
        Self::Title,
        Self::Status,
        Self::Assignee,
        Self::Reporter,
        Self::Priority,
        Self::Points,
        Self::Labels,
        Self::Sprint,
        Self::Version,
        Self::Parent,
        Self::Start,
        Self::Due,
        Self::Created,
        Self::Updated,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Key => "key",
            Self::Title => "title",
            Self::Status => "status",
            Self::Assignee => "assignee",
            Self::Reporter => "reporter",
            Self::Priority => "priority",
            Self::Points => "points",
            Self::Labels => "labels",
            Self::Sprint => "sprint",
            Self::Version => "version",
            Self::Parent => "parent",
            Self::Start => "start",
            Self::Due => "due",
            Self::Created => "created",
            Self::Updated => "updated",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|column| column.as_str() == text)
    }
}

/// One to sixteen columns, none twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Columns(Vec<Column>);

impl Columns {
    pub const MAX: usize = Column::ALL.len();

    pub fn new(columns: Vec<Column>) -> Option<Self> {
        let repeated = columns
            .iter()
            .enumerate()
            .any(|(position, column)| columns[..position].contains(column));
        (!columns.is_empty() && !repeated).then_some(Self(columns))
    }

    /// Columns by their names, as they travel and are stored.
    pub fn parse<S: AsRef<str>>(names: &[S]) -> Option<Self> {
        let columns = names
            .iter()
            .map(|name| Column::parse(name.as_ref()))
            .collect::<Option<Vec<_>>>()?;
        Self::new(columns)
    }

    pub fn as_slice(&self) -> &[Column] {
        &self.0
    }
}

impl Default for Columns {
    fn default() -> Self {
        Self(vec![
            Column::Key,
            Column::Type,
            Column::Title,
            Column::Status,
            Column::Assignee,
            Column::Priority,
            Column::Due,
        ])
    }
}
