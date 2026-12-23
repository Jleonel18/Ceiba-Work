//! A project in words, for a model to read.

use std::cmp::Reverse;
use std::fmt::Write as _;

use crate::domain::{Comment, Issue, Project};

/// The most characters a project takes, some fifty thousand tokens: what
/// each question may cost depends on it.
pub const MAX_BRIEF_LENGTH: usize = 200_000;

/// What the list of issues may take of it; the rest is for descriptions.
const MAX_LIST_LENGTH: usize = 120_000;

/// What is read of each description in the list, and of an issue named in
/// the question.
const DESCRIPTION_SHOWN: usize = 1_500;
const NAMED_DESCRIPTION_SHOWN: usize = 20_000;

/// The latest comments read of an issue named in the question, and what is
/// read of each.
const COMMENTS_SHOWN: usize = 40;
const COMMENT_SHOWN: usize = 2_000;

pub(super) struct Brief {
    pub text: String,
    /// The issues that did not fit.
    pub left_out: usize,
}

/// The first characters of a text, each line set in: what people wrote does
/// not look like the lines around it.
fn write_text(out: &mut String, text: &str, most: usize) {
    let shown = match text.char_indices().nth(most) {
        Some((end, _)) => &text[..end],
        None => text,
    };
    for line in shown.lines() {
        let _ = writeln!(out, "    {line}");
    }
    if shown.len() < text.len() {
        out.push_str("    [cut here: the text goes on]\n");
    }
}

fn line(key: &str, issue: &Issue) -> String {
    let mut line = format!(
        "- {key}-{} | {} | {} | status: {}",
        issue.number, issue.issue_type, issue.title, issue.status
    );
    if issue.done {
        line.push_str(" (done)");
    }
    let mut fact = |name: &str, value: Option<&str>| {
        if let Some(value) = value {
            let _ = write!(line, " | {name}: {value}");
        }
    };
    let parent = issue.parent.map(|parent| format!("{key}-{parent}"));
    let labels = (!issue.labels.is_empty()).then(|| issue.labels.join(", "));
    let blockers: Vec<_> = issue
        .blocked_by
        .iter()
        .map(|one| format!("{key}-{one}"))
        .collect();
    let blockers = (!blockers.is_empty()).then(|| blockers.join(", "));
    let points = issue.points.map(|points| points.to_string());
    fact("parent", parent.as_deref());
    fact("assignee", issue.assignee.as_deref());
    fact("priority", issue.priority.as_deref());
    fact("points", points.as_deref());
    fact("labels", labels.as_deref());
    fact("sprint", issue.sprint.as_deref());
    fact("start", issue.start_date.as_deref());
    fact("due", issue.due_date.as_deref());
    fact("blocked by", blockers.as_deref());
    fact("updated", issue.updated_at.get(..10));
    line.push('\n');
    line
}

/// The whole project, up to [`MAX_BRIEF_LENGTH`]: first the issues that are
/// not finished, and of both those that changed last; then, while there is
/// room, the descriptions of those not finished and of the finished ones.
pub(super) fn of(project: &Project) -> Brief {
    let mut text = format!("Project {}: {}\n", project.key, project.name);
    let _ = writeln!(text, "Statuses, in order: {}", project.statuses.join(", "));
    let _ = writeln!(text, "Members: {}", project.members.join(", "));
    text.push_str("Sprints, planned and active:\n");
    if project.sprints.is_empty() {
        text.push_str("- none\n");
    }
    for sprint in &project.sprints {
        let _ = write!(text, "- {} | {}", sprint.name, sprint.state);
        for (name, value) in [("from", &sprint.start_date), ("to", &sprint.end_date)] {
            if let Some(value) = value {
                let _ = write!(text, " | {name}: {value}");
            }
        }
        text.push('\n');
        if let Some(goal) = &sprint.goal {
            write_text(&mut text, goal, DESCRIPTION_SHOWN);
        }
    }

    let mut issues: Vec<&Issue> = project.issues.iter().collect();
    issues.sort_by_key(|issue| {
        (
            issue.done,
            Reverse(&issue.updated_at),
            Reverse(issue.number),
        )
    });
    let mut length = text.chars().count();
    let mut lines = Vec::with_capacity(issues.len());
    for issue in &issues {
        let line = line(&project.key, issue);
        length += line.chars().count();
        if length > MAX_LIST_LENGTH {
            break;
        }
        lines.push(line);
    }
    let left_out = issues.len() - lines.len();
    let _ = writeln!(text, "Issues ({}):", issues.len());
    text.extend(lines.iter().map(String::as_str));
    if left_out > 0 {
        let _ = writeln!(
            text,
            "[{left_out} more issues, those that changed longest ago, did not fit]"
        );
    }
    if issues.is_empty() {
        text.push_str("- none\n");
    }

    let mut length = text.chars().count();
    let mut descriptions = String::new();
    for issue in issues.iter().take(lines.len()) {
        let Some(description) = &issue.description else {
            continue;
        };
        let mut one = format!("{}-{}:\n", project.key, issue.number);
        write_text(&mut one, description, DESCRIPTION_SHOWN);
        length += one.chars().count();
        // With room for the titles and the warning.
        if length > MAX_BRIEF_LENGTH - 200 {
            descriptions.push_str("[the other descriptions did not fit]\n");
            break;
        }
        descriptions.push_str(&one);
    }
    if !descriptions.is_empty() {
        text.push_str("Descriptions:\n");
        text.push_str(&descriptions);
    }
    Brief { text, left_out }
}

/// Everything about an issue the question names.
pub(super) fn write_named(out: &mut String, key: &str, issue: &Issue, comments: &[Comment]) {
    let _ = writeln!(out, "The question names {key}-{}:", issue.number);
    out.push_str(&line(key, issue));
    if let Some(description) = &issue.description {
        out.push_str("Its description:\n");
        write_text(out, description, NAMED_DESCRIPTION_SHOWN);
    }
    let skipped = comments.len().saturating_sub(COMMENTS_SHOWN);
    if comments.is_empty() {
        out.push_str("It has no comments.\n");
    } else {
        let _ = writeln!(out, "Its comments, the oldest first ({}):", comments.len());
    }
    if skipped > 0 {
        let _ = writeln!(out, "[the first {skipped} are not here]");
    }
    for comment in &comments[skipped..] {
        let _ = writeln!(out, "- {} at {}:", comment.author, comment.written_at);
        write_text(out, &comment.text, COMMENT_SHOWN);
    }
}
