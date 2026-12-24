//! The timeline of a project (E7-3, D77): how it is looked at, and the
//! dates a bar moved in it saves.

use super::{App, Command, Screen, Ticket};
use crate::gateway::{BoardIssue, GatewayError, IssueEdit, IssueId};
use crate::screens::account::Loadable;
use crate::screens::project::ProjectView;
use crate::screens::timeline::{DateChange, Day, Timeline, TimelineNotice};

impl App {
    /// Changes how the timeline is looked at; nothing is asked.
    pub(super) fn look_at_timeline(&mut self, look: impl FnOnce(&mut Timeline)) -> Vec<Command> {
        if let Some(page) = self.project_page_mut() {
            look(&mut page.timeline);
        }
        Vec::new()
    }

    /// The issues were read: they may show a change left without an answer.
    pub(super) fn timeline_read(&mut self) {
        if let Some(page) = self.project_page_mut()
            && let Loadable::Loaded(issues) = &page.board.issues
        {
            page.timeline.issues_read(issues);
        }
    }

    /// Saves the days a bar was left on: an edit of the issue as it is on
    /// the board with only its dates changed, so that whatever else changed
    /// meanwhile refuses it instead of being lost (E4-2). Sent once.
    pub(super) fn drop_bar(&mut self, issue: IssueId, start: Day, due: Day) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if start > due || !page.can_move_bars() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let Some(known) = page.board.issue(&issue) else {
            return Vec::new();
        };
        let change = DateChange {
            ticket,
            issue: issue.clone(),
            start,
            due,
        };
        if change.is_in(known) {
            return Vec::new();
        }
        let edit = IssueEdit {
            revision: known.revision,
            title: known.title.clone(),
            description: known.description.clone(),
            parent: known.parent.clone(),
            assignee: known.assignee.clone(),
            priority: known.priority,
            points: known.points,
            labels: known.labels.clone(),
            start_date: Some(start.iso()),
            due_date: Some(due.iso()),
            sprint: known.sprint.clone(),
            version: known.version.clone(),
            blocked_by: None,
        };
        page.timeline.notice = None;
        page.timeline.unsure = None;
        page.timeline.change = Some(change);
        self.sent_edits
            .retain(|(sent, _)| sent.0 > self.session_began);
        self.sent_edits.push((ticket, project.clone()));
        vec![Command::EditIssue(
            ticket,
            organization,
            project,
            issue,
            edit,
        )]
    }

    /// Whether `ticket` is the change of dates of the page on screen.
    pub(super) fn saves_dates(&mut self, ticket: Ticket) -> bool {
        self.project_page_mut().is_some_and(|page| {
            page.timeline
                .change
                .as_ref()
                .is_some_and(|change| change.ticket == ticket)
        })
    }

    /// The answer to a bar moved. Refused, the bar goes back, the timeline
    /// says why and the issues are read again; with no answer it may have
    /// been saved, so it is never sent again by itself.
    pub(super) fn dates_saved(&mut self, answer: Result<BoardIssue, GatewayError>) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let change = page.timeline.change.take();
        let error = match answer {
            Ok(issue) => return self.take_edited(issue),
            Err(error) => error,
        };
        if error.outcome_unknown() {
            page.timeline.unsure = change;
            page.timeline.notice = Some(TimelineNotice::Unsure);
            let mut commands = self.load_issues();
            commands.extend(self.reload_open_history());
            return commands;
        }
        match error.code() {
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            // The role changed: the project is asked for again, and the
            // panel goes with it, as in E4-2.
            Some("not_allowed") => {
                page.timeline.notice = Some(TimelineNotice::NotAllowed);
                page.board.panel = None;
                self.refresh_project()
            }
            Some("issue_not_found") => {
                page.timeline.notice = Some(TimelineNotice::IssueGone);
                let gone = change.is_some_and(|change| {
                    page.board
                        .panel
                        .as_ref()
                        .is_some_and(|panel| panel.issue == change.issue)
                });
                if gone {
                    page.board.panel = None;
                }
                self.load_issues()
            }
            code => {
                page.timeline.notice = Some(if code == Some("changed_meanwhile") {
                    TimelineNotice::ChangedMeanwhile
                } else {
                    TimelineNotice::Failed(error.failure())
                });
                self.load_issues()
            }
        }
    }
}
