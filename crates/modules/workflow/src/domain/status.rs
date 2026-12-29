use ceiba_kernel::Id;

/// Identifier of a [`Status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StatusId(Id);

impl StatusId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// The group a status belongs to (E5-1): reports, the board and the rules
/// only look at the group, never at the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusCategory {
    ToDo,
    InProgress,
    Done,
}

impl StatusCategory {
    /// Every group, in the order the workflow shows them.
    pub const ALL: [Self; 3] = [Self::ToDo, Self::InProgress, Self::Done];
}

/// Why a name is not a valid status name, nor a valid column name: both
/// follow the same rules (D98).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusNameViolation {
    /// Empty, or only spaces.
    Empty,
    /// More than [`StatusName::MAX_CHARS`] characters.
    TooLong,
    /// The NUL character, which not every storage engine can keep.
    InvalidCharacter,
}

/// The name of a status: 1 to 40 characters, without spaces at the sides
/// (D37). Two names are the same name when they only differ in case.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatusName(String);

impl StatusName {
    pub const MAX_CHARS: usize = 40;

    pub fn new(text: &str) -> Result<Self, StatusNameViolation> {
        valid_name(text).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether both are the same name for the workflow: equal when case is
    /// ignored («Hecho», «hecho» and «HECHO»).
    pub fn same_as(&self, other: &Self) -> bool {
        self.folded() == other.folded()
    }

    /// The name with its case folded. Lowercasing alone is not enough: the
    /// final sigma «ς» and «σ» are both «Σ» in capitals, and «ß» is «SS».
    /// Going through the capitals first joins them, without a dependency
    /// for full Unicode case folding.
    fn folded(&self) -> String {
        self.0.to_uppercase().to_lowercase()
    }
}

/// The text of a name as it is kept, or why it is not one.
fn valid_name(text: &str) -> Result<String, StatusNameViolation> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(StatusNameViolation::Empty);
    }
    if trimmed.chars().count() > StatusName::MAX_CHARS {
        return Err(StatusNameViolation::TooLong);
    }
    if !ceiba_kernel::is_storable(trimmed) {
        return Err(StatusNameViolation::InvalidCharacter);
    }
    Ok(trimmed.to_owned())
}

/// The name of a column of the board (E5-5): the same rules as a status
/// name. It may repeat the name of another column or of a status (D98).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ColumnName(String);

impl ColumnName {
    pub fn new(text: &str) -> Result<Self, StatusNameViolation> {
        valid_name(text).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A column with a single status is called like it (D98).
impl From<&StatusName> for ColumnName {
    fn from(name: &StatusName) -> Self {
        Self(name.0.clone())
    }
}

/// The mark of a status that is being removed (D42): the revision of the
/// workflow saved with it. Revisions only grow, so a later mark of the same
/// status is always greater, and the issues module decides once per mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RetirementMark(u32);

impl RetirementMark {
    pub fn new(revision: u32) -> Self {
        Self(revision)
    }

    pub fn revision(&self) -> u32 {
        self.0
    }
}

/// A status of a workflow, with its group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    id: StatusId,
    name: StatusName,
    category: StatusCategory,
    /// Set while the status is being removed (D42).
    retiring: Option<RetirementMark>,
}

impl Status {
    /// A status that is not being removed.
    pub fn new(id: StatusId, name: StatusName, category: StatusCategory) -> Self {
        Self {
            id,
            name,
            category,
            retiring: None,
        }
    }

    /// Rebuilds a stored status, for the adapters.
    pub fn restore(
        id: StatusId,
        name: StatusName,
        category: StatusCategory,
        retiring: Option<RetirementMark>,
    ) -> Self {
        Self {
            id,
            name,
            category,
            retiring,
        }
    }

    pub fn id(&self) -> StatusId {
        self.id
    }

    pub fn name(&self) -> &StatusName {
        &self.name
    }

    pub fn category(&self) -> StatusCategory {
        self.category
    }

    /// The mark of its removal, while it is being removed (D42).
    pub fn retiring(&self) -> Option<RetirementMark> {
        self.retiring
    }

    pub fn is_retiring(&self) -> bool {
        self.retiring.is_some()
    }

    pub(super) fn mark_retiring(&mut self, mark: Option<RetirementMark>) {
        self.retiring = mark;
    }

    pub(super) fn rename(&mut self, name: StatusName) {
        self.name = name;
    }

    pub(super) fn move_to(&mut self, category: StatusCategory) {
        self.category = category;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_kept_without_spaces_at_the_sides() {
        assert_eq!(
            StatusName::new("  En revisión  ").map(|name| name.as_str().to_owned()),
            Ok("En revisión".to_owned())
        );
    }

    #[test]
    fn a_name_has_one_to_forty_characters() {
        assert_eq!(StatusName::new(""), Err(StatusNameViolation::Empty));
        assert_eq!(StatusName::new("   "), Err(StatusNameViolation::Empty));
        // Characters, not bytes: 40 accented letters are still valid.
        assert!(StatusName::new(&"é".repeat(40)).is_ok());
        assert_eq!(
            StatusName::new(&"é".repeat(41)),
            Err(StatusNameViolation::TooLong)
        );
    }

    #[test]
    fn a_name_never_holds_the_nul_character() {
        assert_eq!(
            StatusName::new("En\0curso"),
            Err(StatusNameViolation::InvalidCharacter)
        );
    }

    #[test]
    fn names_that_only_differ_in_case_are_the_same() {
        let done = StatusName::new("Revisión").unwrap_or_else(|_| unreachable!());
        let shouted = StatusName::new("REVISIÓN").unwrap_or_else(|_| unreachable!());
        let other = StatusName::new("Revisado").unwrap_or_else(|_| unreachable!());
        assert!(done.same_as(&shouted));
        assert!(!done.same_as(&other));
    }

    #[test]
    fn names_are_compared_with_their_case_folded() {
        let name = |text: &str| StatusName::new(text).unwrap_or_else(|_| unreachable!());
        // Lowercase «Σ» is «σ», never the final «ς»; both are the same letter.
        assert!(name("Σ").same_as(&name("ς")));
        assert!(name("ΟΔΟΣ").same_as(&name("οδος")));
        assert!(name("Straße").same_as(&name("STRASSE")));
        assert!(name("En curso").same_as(&name("EN CURSO")));
        assert!(!name("En curso").same_as(&name("En cursos")));
    }
}
