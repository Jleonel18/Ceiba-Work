use ceiba_kernel::Language;

/// What a person wants of the emails of an organization (E15-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preference {
    /// Whether they want them.
    pub wanted: bool,
    /// The language they are written in.
    pub language: Language,
}

/// Whoever has not said otherwise gets them, in Spanish: the organization
/// chose the plugin for that.
impl Default for Preference {
    fn default() -> Self {
        Self {
            wanted: true,
            language: Language::default(),
        }
    }
}
