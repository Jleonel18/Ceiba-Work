//! The release notes of a version (E7-2, D85): what its issues say, read
//! again every time. Nobody writes them and nothing stores them.

use std::fmt::Write;

use crate::gateway::{BoardIssue, IssueType, Version, VersionState};
use crate::screens::board::Board;

/// The notes open over the tab of the versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenNotes {
    pub(crate) version: String,
    /// The text last copied, and whether it reached the clipboard.
    pub(crate) copied: Option<(String, bool)>,
}

/// What the dialog of the notes shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotesView {
    Loading,
    Failed,
    Ready(Box<ReleaseNotes>),
}

/// An issue in the notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotesIssue {
    pub key: String,
    pub title: String,
}

/// The issues of one type, by number; never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotesGroup {
    pub issue_type: IssueType,
    pub issues: Vec<NotesIssue>,
}

/// The notes of a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseNotes {
    pub version: Version,
    pub groups: Vec<NotesGroup>,
    /// How many issues of the version are not done and so are left out.
    pub left: usize,
}

/// The types in the notes, in order. A subtask goes with its parent (D84).
const TYPES: [IssueType; 4] = [
    IssueType::Epic,
    IssueType::Story,
    IssueType::Task,
    IssueType::Bug,
];

impl ReleaseNotes {
    /// The notes of `version` with the issues the board read. Those of an
    /// unreleased version have only what is done. A released one has every
    /// issue in it, even one reopened since: the open ones were moved away
    /// when it was released, except while `moving`.
    pub(crate) fn of(version: &Version, board: &Board, moving: bool) -> Self {
        let delivered = version.state == VersionState::Released && !moving;
        let (inside, left): (Vec<&BoardIssue>, Vec<&BoardIssue>) = board
            .issues()
            .iter()
            .filter(|issue| {
                issue.version.as_deref() == Some(version.id.as_str())
                    && TYPES.contains(&issue.issue_type)
            })
            .partition(|issue| delivered || board.is_done(issue));
        let groups = TYPES
            .into_iter()
            .filter_map(|issue_type| {
                let mut issues: Vec<&BoardIssue> = inside
                    .iter()
                    .copied()
                    .filter(|issue| issue.issue_type == issue_type)
                    .collect();
                issues.sort_by_key(|issue| issue.number);
                (!issues.is_empty()).then(|| NotesGroup {
                    issue_type,
                    issues: issues
                        .into_iter()
                        .map(|issue| NotesIssue {
                            key: issue.key.clone(),
                            title: issue.title.clone(),
                        })
                        .collect(),
                })
            })
            .collect();
        Self {
            version: version.clone(),
            groups,
            left: left.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// Whether the version is not released yet, so they may still change.
    pub fn is_draft(&self) -> bool {
        self.version.state == VersionState::Unreleased
    }

    /// The notes as Markdown: `heading` names each type, and `date` is the
    /// line that says when it was released, if it was. What people wrote is
    /// escaped.
    pub fn markdown(
        &self,
        project: &str,
        heading: impl Fn(IssueType) -> &'static str,
        date: Option<&str>,
    ) -> String {
        let mut text = format!("# {} {}\n", line(project), line(&self.version.name));
        if let Some(date) = date {
            let _ = write!(text, "\n{date}\n");
        }
        if let Some(description) = &self.version.description {
            let _ = write!(text, "\n{}\n", paragraphs(description));
        }
        for group in &self.groups {
            let _ = write!(text, "\n## {}\n\n", heading(group.issue_type));
            for issue in &group.issues {
                let _ = writeln!(text, "- {} · {}", issue.key, line(&issue.title));
            }
        }
        text
    }
}

/// Plain text inside a line of Markdown.
fn line(text: &str) -> String {
    escaped(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Plain text with its own lines. A `#` that starts one is not a heading;
/// lists stay lists.
fn paragraphs(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|text| {
            let text = escaped(text.trim());
            if text.starts_with('#') {
                format!("\\{text}")
            } else {
                text
            }
        })
        .collect();
    lines.join("\n")
}

fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        if matches!(
            letter,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '~' | '&'
        ) {
            escaped.push('\\');
        }
        escaped.push(letter);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_wrote_is_read_as_they_wrote_it() {
        let notes = ReleaseNotes {
            version: Version {
                id: "1".to_owned(),
                name: "1.0_beta".to_owned(),
                description: Some("# Uno\n- dos <b>\n\ntres".to_owned()),
                release_date: None,
                state: VersionState::Released,
                released_at: None,
                revision: 2,
            },
            groups: vec![NotesGroup {
                issue_type: IssueType::Bug,
                issues: vec![NotesIssue {
                    key: "PC-1".to_owned(),
                    title: "El *botón* de\n[salir](x) & `más`".to_owned(),
                }],
            }],
            left: 0,
        };
        assert_eq!(
            notes.markdown("Portal", |_| "Bugs", Some("Released on Dec 24, 2026")),
            "# Portal 1.0\\_beta\n\
             \n\
             Released on Dec 24, 2026\n\
             \n\
             \\# Uno\n\
             - dos \\<b\\>\n\
             \n\
             tres\n\
             \n\
             ## Bugs\n\
             \n\
             - PC-1 · El \\*botón\\* de \\[salir\\](x) \\& \\`más\\`\n"
        );
    }
}
