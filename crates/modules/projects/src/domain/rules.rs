/// What an admin of a project decides about how it works (E2-6, D86). The
/// project keeps them; the modules that own what they are about ask for
/// them and enforce them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectRules {
    /// Whether a sprint starts while another one is active.
    pub parallel_sprints: bool,
    /// Whether deleting an issue deletes its subtasks too; otherwise an
    /// issue with subtasks is not deleted.
    pub delete_with_subtasks: bool,
    /// Whether a version is released while it has open issues, which then
    /// leave it.
    pub release_with_open_issues: bool,
}

impl Default for ProjectRules {
    /// Those a project is born with (D9).
    fn default() -> Self {
        Self {
            parallel_sprints: false,
            delete_with_subtasks: true,
            release_with_open_issues: true,
        }
    }
}
