//! The timeline of a project (E7-3, D77): its issues in time, the epics
//! first with their children below. It reads what the board reads and
//! saves dates as any edit of an issue; nothing of it is kept elsewhere.

use std::collections::HashMap;

use crate::app::Ticket;
use crate::gateway::{BoardIssue, Failure, IssueId, IssueType, Sprint, StatusGroup};
use crate::screens::board::Board;

/// How far from today the calendar goes, in each direction: a date typed
/// wrong must not stretch it over thousands of years.
const REACH_DAYS: i32 = 3 * 365;

/// A civil day, counted from 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Day(i32);

impl Day {
    /// A date as the API writes it, `2026-12-31`; anything else is none.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if parts.next().is_some()
            || year.len() != 4
            || month.len() != 2
            || day.len() != 2
            || !(digits(year) && digits(month) && digits(day))
        {
            return None;
        }
        let (year, month, day) = (
            year.parse().ok()?,
            month.parse().ok()?,
            day.parse::<u32>().ok()?,
        );
        let found = Self::of(year, month, day)?;
        // February 30 would land in March.
        (found.date() == (year, month, day)).then_some(found)
    }

    /// The day `day` of the month `month` (1 to 12) of `year`.
    pub fn of(year: i32, month: u32, day: u32) -> Option<Self> {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(0..=9999).contains(&year) {
            return None;
        }
        // The days before a date in the proleptic Gregorian calendar, with
        // the year starting in March so that the leap day comes last.
        let year = if month <= 2 { year - 1 } else { year };
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let month = i32::try_from((month + 9) % 12).ok()?;
        let day_of_year = (153 * month + 2) / 5 + i32::try_from(day).ok()? - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        Some(Self(era * 146_097 + day_of_era - 719_468))
    }

    /// Its year, month (1 to 12) and day of the month.
    pub fn date(self) -> (i32, u32, u32) {
        let days = self.0 + 719_468;
        let era = days.div_euclid(146_097);
        let day_of_era = days.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        let year = year_of_era + era * 400 + i32::from(month <= 2);
        (year, month.unsigned_abs(), day.unsigned_abs())
    }

    /// As the API writes it.
    pub fn iso(self) -> String {
        let (year, month, day) = self.date();
        format!("{year:04}-{month:02}-{day:02}")
    }

    /// The day `days` later, or earlier if it is negative.
    #[must_use]
    pub fn plus(self, days: i32) -> Self {
        Self(self.0.saturating_add(days))
    }

    /// How many days after `other` it is.
    pub fn since(self, other: Self) -> i32 {
        self.0.saturating_sub(other.0)
    }

    /// The Monday of its week.
    #[must_use]
    pub fn monday(self) -> Self {
        // 1970-01-01 was a Thursday.
        Self(self.0 - (self.0 + 3).rem_euclid(7))
    }

    /// The first day of its month.
    #[must_use]
    pub fn month_start(self) -> Self {
        let (_, _, day) = self.date();
        self.plus(1 - i32::try_from(day).unwrap_or(1))
    }

    /// The first day of the month after its own.
    #[must_use]
    pub fn next_month(self) -> Self {
        self.month_start().plus(31).month_start()
    }
}

/// How much detail the timeline shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Zoom {
    Weeks,
    #[default]
    Months,
    Quarters,
}

/// Where the dates of a bar come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarSource {
    /// The issue has its own.
    Own,
    /// Those of the sprint it is in.
    Sprint,
    /// From the first to the last day of its children.
    Children,
}

/// The days an issue takes, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub start: Day,
    pub end: Day,
    pub source: BarSource,
}

/// How many of the children of an issue are done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

/// A row of the timeline: an issue, where it is and how it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRow {
    pub issue: BoardIssue,
    /// 0 for an epic or an issue without one, 1 for its children, 2 for
    /// the subtasks of those.
    pub level: u8,
    /// None without dates of any source.
    pub bar: Option<Bar>,
    /// None without children.
    pub progress: Option<Progress>,
    /// Whether its children are shown below it.
    pub open: bool,
    /// None while its column is not read.
    pub group: Option<StatusGroup>,
    /// The keys of the issues it waits for that end after it starts (E4-9,
    /// D78): only by days somebody wrote on both.
    pub too_soon: Vec<String>,
}

/// An issue that must be done before another (E4-9, D78), both with a bar
/// on a row that is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineLink {
    pub blocker: IssueId,
    pub blocked: IssueId,
    /// The blocked one starts before the blocker ends.
    pub clashes: bool,
}

/// New dates of an issue on their way to the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DateChange {
    pub(crate) ticket: Ticket,
    pub(crate) issue: IssueId,
    pub(crate) start: Day,
    pub(crate) due: Day,
}

impl DateChange {
    /// Whether the issue already has these dates.
    pub(crate) fn is_in(&self, issue: &BoardIssue) -> bool {
        issue.start_date.as_deref() == Some(self.start.iso().as_str())
            && issue.due_date.as_deref() == Some(self.due.iso().as_str())
    }
}

/// What the last bar moved answered, when it went back or may have moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineNotice {
    /// `changed_meanwhile`: the issue changed; the issues were read again.
    ChangedMeanwhile,
    /// No answer, or one that could not be read: it may have been saved.
    /// It goes once a read shows the dates.
    Unsure,
    /// `not_allowed`: the role changed; the project was asked for again.
    NotAllowed,
    /// `issue_not_found`: the issue was deleted meanwhile.
    IssueGone,
    /// Any other refusal, explained by its kind (E19-3).
    Failed(Failure),
}

/// How the person looks at the timeline, and the change on its way.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Timeline {
    pub(crate) zoom: Zoom,
    pub(crate) hides_done: bool,
    /// The rows opened or closed by hand: an epic starts open, any other
    /// issue closed.
    pub(crate) toggled: Vec<IssueId>,
    pub(crate) change: Option<DateChange>,
    /// The change that got no answer, until a read shows it.
    pub(crate) unsure: Option<DateChange>,
    pub(crate) notice: Option<TimelineNotice>,
}

impl Timeline {
    pub fn zoom(&self) -> Zoom {
        self.zoom
    }

    pub fn hides_done(&self) -> bool {
        self.hides_done
    }

    pub fn notice(&self) -> Option<&TimelineNotice> {
        self.notice.as_ref()
    }

    /// The issue whose dates are on their way, if any.
    pub fn saving(&self) -> Option<&IssueId> {
        self.change.as_ref().map(|change| &change.issue)
    }

    pub(crate) fn toggle(&mut self, issue: IssueId) {
        if let Some(at) = self.toggled.iter().position(|known| *known == issue) {
            self.toggled.remove(at);
        } else {
            self.toggled.push(issue);
        }
    }

    /// The issues were read: a change without an answer that they show was
    /// saved, and its notice goes.
    pub(crate) fn issues_read(&mut self, issues: &[BoardIssue]) {
        let saved = self.unsure.as_ref().is_some_and(|unsure| {
            issues
                .iter()
                .any(|i| i.id == unsure.issue && unsure.is_in(i))
        });
        if saved {
            self.unsure = None;
            if self.notice == Some(TimelineNotice::Unsure) {
                self.notice = None;
            }
        }
    }

    fn is_open(&self, issue: &BoardIssue) -> bool {
        (issue.issue_type == IssueType::Epic) != self.toggled.contains(&issue.id)
    }
}

/// The issues of a project as a tree in time.
pub(crate) struct Plan<'a> {
    board: &'a Board,
    sprints: Vec<&'a Sprint>,
    timeline: &'a Timeline,
    /// The children of each issue, in order.
    children: HashMap<&'a IssueId, Vec<&'a BoardIssue>>,
    roots: Vec<&'a BoardIssue>,
}

impl<'a> Plan<'a> {
    pub(crate) fn new(board: &'a Board, sprints: Vec<&'a Sprint>, timeline: &'a Timeline) -> Self {
        let mut issues: Vec<&BoardIssue> = board.issues().iter().collect();
        issues.sort_by(|a, b| a.rank.cmp(&b.rank).then(a.number.cmp(&b.number)));
        let levels: HashMap<&IssueId, u8> = issues
            .iter()
            .map(|issue| (&issue.id, depth(issue.issue_type)))
            .collect();
        let mut children: HashMap<&IssueId, Vec<&BoardIssue>> = HashMap::new();
        let mut roots = Vec::new();
        for issue in issues {
            // A parent is always of a type above (docs/domain.md); one that
            // is not listed, or that is not above, leaves the issue on its
            // own rather than out, and the tree without cycles.
            match issue.parent.as_ref().filter(|parent| {
                levels
                    .get(parent)
                    .is_some_and(|level| *level < depth(issue.issue_type))
            }) {
                Some(parent) => children.entry(parent).or_default().push(issue),
                None => roots.push(issue),
            }
        }
        // The epics first; the sort keeps the order of the rest.
        roots.sort_by_key(|issue| issue.issue_type != IssueType::Epic);
        Self {
            board,
            sprints,
            timeline,
            children,
            roots,
        }
    }

    fn children_of(&self, issue: &BoardIssue) -> &[&'a BoardIssue] {
        self.children.get(&issue.id).map_or(&[], Vec::as_slice)
    }

    fn group(&self, issue: &BoardIssue) -> Option<StatusGroup> {
        self.board.status(&issue.status).map(|status| status.group)
    }

    /// Its own dates, or else those of its sprint, or else the days its
    /// children take.
    fn bar(&self, issue: &BoardIssue) -> Option<Bar> {
        if let Some(change) = &self.timeline.change
            && change.issue == issue.id
        {
            return Some(Bar {
                start: change.start,
                end: change.due,
                source: BarSource::Own,
            });
        }
        let start = issue.start_date.as_deref().and_then(Day::parse);
        let due = issue.due_date.as_deref().and_then(Day::parse);
        // With one of the two, it is known for that day.
        if let (Some(start), Some(end)) = (start.or(due), due.or(start)) {
            return Some(Bar {
                start,
                end: end.max(start),
                source: BarSource::Own,
            });
        }
        if let Some((start, end)) = issue
            .sprint
            .as_ref()
            .and_then(|id| self.sprints.iter().find(|sprint| sprint.id == *id))
            .and_then(|sprint| sprint_days(sprint))
        {
            return Some(Bar {
                start,
                end,
                source: BarSource::Sprint,
            });
        }
        self.children_of(issue)
            .iter()
            .filter_map(|child| self.bar(child))
            .reduce(|all, bar| Bar {
                start: all.start.min(bar.start),
                end: all.end.max(bar.end),
                source: BarSource::Children,
            })
            .map(|bar| Bar {
                source: BarSource::Children,
                ..bar
            })
    }

    fn progress(&self, issue: &BoardIssue) -> Option<Progress> {
        let children = self.children_of(issue);
        (!children.is_empty()).then(|| Progress {
            done: children
                .iter()
                .filter(|child| self.group(child) == Some(StatusGroup::Done))
                .count(),
            total: children.len(),
        })
    }

    /// Whether a done issue is left out: not while something below it is
    /// still to be done.
    fn hidden(&self, issue: &BoardIssue) -> bool {
        self.timeline.hides_done
            && self.group(issue) == Some(StatusGroup::Done)
            && self
                .children_of(issue)
                .iter()
                .all(|child| self.hidden(child))
    }

    /// Whether `issue` starts before `blocker`, still to be done, ends. The
    /// days of a sprint or of the children are of many issues, and say
    /// nothing of the order of two of them.
    fn clashes(&self, blocker: &BoardIssue, issue: &BoardIssue) -> bool {
        let own = |issue| self.bar(issue).filter(|bar| bar.source == BarSource::Own);
        match (own(blocker), own(issue)) {
            (Some(blocker), Some(blocked)) => blocked.start < blocker.end,
            _ => false,
        }
    }

    /// From the rows, from top to bottom.
    pub(crate) fn links(&self) -> Vec<TimelineLink> {
        let rows = self.rows();
        let barred: HashMap<&IssueId, &TimelineRow> = rows
            .iter()
            .filter(|row| row.bar.is_some())
            .map(|row| (&row.issue.id, row))
            .collect();
        let mut links = Vec::new();
        for row in rows.iter().filter(|row| row.bar.is_some()) {
            for blocker in &row.issue.blocked_by {
                if let Some(blocker) = barred.get(blocker) {
                    links.push(TimelineLink {
                        blocker: blocker.issue.id.clone(),
                        blocked: row.issue.id.clone(),
                        clashes: row.too_soon.contains(&blocker.issue.key),
                    });
                }
            }
        }
        links
    }

    pub(crate) fn rows(&self) -> Vec<TimelineRow> {
        let mut rows = Vec::new();
        self.add_rows(&self.roots, 0, &mut rows);
        rows
    }

    fn add_rows(&self, issues: &[&BoardIssue], level: u8, rows: &mut Vec<TimelineRow>) {
        for issue in issues.iter().filter(|issue| !self.hidden(issue)) {
            let open = self.timeline.is_open(issue);
            rows.push(TimelineRow {
                issue: (*issue).clone(),
                level,
                bar: self.bar(issue),
                progress: self.progress(issue),
                open,
                group: self.group(issue),
                too_soon: self
                    .board
                    .waits_for(issue)
                    .into_iter()
                    .filter(|blocker| self.clashes(blocker, issue))
                    .map(|blocker| blocker.key.clone())
                    .collect(),
            });
            if open {
                self.add_rows(self.children_of(issue), level + 1, rows);
            }
        }
    }

    /// The first and last day of the calendar: today, every sprint and
    /// every bar, opened or not, within reach of today.
    pub(crate) fn days(&self, today: Day) -> (Day, Day) {
        let (first, last) = (today.plus(-REACH_DAYS), today.plus(REACH_DAYS));
        let bars = self
            .board
            .issues()
            .iter()
            .filter_map(|issue| self.bar(issue))
            .map(|bar| (bar.start, bar.end));
        self.sprints
            .iter()
            .filter_map(|sprint| sprint_days(sprint))
            .chain(bars)
            .fold((today, today), |(low, high), (start, end)| {
                (
                    low.min(start.clamp(first, last)),
                    high.max(end.clamp(first, last)),
                )
            })
    }
}

fn depth(issue_type: IssueType) -> u8 {
    match issue_type {
        IssueType::Epic => 0,
        IssueType::Story | IssueType::Task | IssueType::Bug => 1,
        IssueType::Subtask => 2,
    }
}

/// The days of a sprint, if it has both dates.
pub fn sprint_days(sprint: &Sprint) -> Option<(Day, Day)> {
    let start = Day::parse(sprint.start_date.as_deref()?)?;
    let end = Day::parse(sprint.end_date.as_deref()?)?;
    (start <= end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn days_are_read_and_written_as_the_api_does() {
        for text in [
            "1970-01-01",
            "2024-02-29",
            "2026-12-31",
            "2000-03-01",
            "0001-01-01",
            "9999-12-31",
        ] {
            assert_eq!(Day::parse(text).unwrap().iso(), text);
        }
        for text in [
            "2026-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-1-10",
            "hoy",
            "2026-01-01-01",
            "+026-01-01",
        ] {
            assert_eq!(Day::parse(text), None, "{text}");
        }
    }

    #[test]
    fn days_follow_each_other_across_months_and_leap_years() {
        let mut day = Day::parse("1999-12-31").unwrap();
        for _ in 0..1_500 {
            let next = day.plus(1);
            assert!(next.iso() > day.iso());
            assert_eq!(Day::parse(&next.iso()), Some(next));
            assert_eq!(next.since(day), 1);
            day = next;
        }
        assert_eq!(day.iso(), "2004-02-08");
    }

    #[test]
    fn weeks_start_on_monday_and_months_on_the_first() {
        let wednesday = Day::parse("2026-12-23").unwrap();
        assert_eq!(wednesday.monday().iso(), "2026-12-21");
        assert_eq!(wednesday.monday().monday(), wednesday.monday());
        assert_eq!(wednesday.month_start().iso(), "2026-12-01");
        assert_eq!(wednesday.next_month().iso(), "2027-01-01");
        assert_eq!(
            Day::parse("2027-01-31").unwrap().next_month().iso(),
            "2027-02-01"
        );
    }
}
