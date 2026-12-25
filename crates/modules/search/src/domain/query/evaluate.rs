//! Runs a query over the issues of a project.

use std::cell::OnceCell;
use std::cmp::Ordering;

use ceiba_kernel::Timestamp;
use time::{Date, Duration};

use super::fold::fold;
use super::tree::{Check, Condition, Offset, Operator, Sort, Test, Value};
use super::{Field, UnknownValue};
use crate::domain::{AccountId, IssueId, Searchable, SearchedIssue, SearchedPerson, StatusGroup};

pub(super) fn run(
    condition: Option<&Condition>,
    sorts: &[Sort],
    searchable: &Searchable,
    today: Date,
    actor: AccountId,
) -> Result<Vec<IssueId>, UnknownValue> {
    let search = Search {
        searchable,
        today,
        actor,
    };
    if let Some(condition) = condition {
        search.check_names(condition)?;
    }
    let mut found: Vec<(Vec<Option<SortKey>>, &SearchedIssue)> = searchable
        .issues
        .iter()
        .filter(|issue| {
            condition.is_none_or(|condition| search.holds(condition, &Candidate::new(issue)))
        })
        .map(|issue| {
            let keys = sorts
                .iter()
                .map(|sort| search.sort_key(sort.field, issue))
                .collect();
            (keys, issue)
        })
        .collect();
    found.sort_by(|(left, first), (right, second)| {
        sorts
            .iter()
            .zip(left.iter().zip(right))
            .map(|(sort, (left, right))| compare(left, right, sort.descending))
            .find(|order| order.is_ne())
            .unwrap_or_else(|| first.number.cmp(&second.number))
    });
    Ok(found.into_iter().map(|(_, issue)| issue.id).collect())
}

/// What an issue is sorted by for one field. One field gives one variant.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum SortKey {
    Number(u64),
    Text(String),
    Day(Date),
    Instant(Timestamp),
}

/// The empty one goes last, whatever the direction.
fn compare(left: &Option<SortKey>, right: &Option<SortKey>, descending: bool) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) if descending => right.cmp(left),
        (Some(left), Some(right)) => left.cmp(right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// The number that ends a key such as `PC-12`.
fn key_number(key: &str) -> Option<u64> {
    key.rsplit('-').next()?.parse().ok()
}

fn same(left: &str, right: &str) -> bool {
    fold(left) == fold(right)
}

/// An issue being tested, with its texts folded once however many tests look
/// in them: a query may have a hundred, and a description be long.
struct Candidate<'a> {
    issue: &'a SearchedIssue,
    title: OnceCell<String>,
    description: OnceCell<String>,
}

impl<'a> Candidate<'a> {
    fn new(issue: &'a SearchedIssue) -> Self {
        Self {
            issue,
            title: OnceCell::new(),
            description: OnceCell::new(),
        }
    }

    /// `~`: whether the text of the field has those words.
    fn contains(&self, field: Field, value: &Value) -> bool {
        let Value::Text(wanted) = value else {
            return false;
        };
        let wanted = fold(wanted);
        let titled = || {
            self.title
                .get_or_init(|| fold(&self.issue.title))
                .contains(&wanted)
        };
        let described = || {
            self.issue.description.as_ref().is_some_and(|description| {
                self.description
                    .get_or_init(|| fold(description))
                    .contains(&wanted)
            })
        };
        match field {
            Field::Title => titled(),
            Field::Description => described(),
            Field::Text => titled() || described(),
            _ => false,
        }
    }
}

struct Search<'a> {
    searchable: &'a Searchable,
    today: Date,
    actor: AccountId,
}

impl Search<'_> {
    /// Every name the condition compares with has to be one of the project,
    /// whether or not any issue gets to be compared with it.
    fn check_names(&self, condition: &Condition) -> Result<(), UnknownValue> {
        match condition {
            Condition::All(parts) | Condition::Any(parts) => {
                parts.iter().try_for_each(|part| self.check_names(part))
            }
            Condition::Not(inner) => self.check_names(inner),
            Condition::Test(test) => {
                let values = match &test.check {
                    Check::Compare { value, .. } => std::slice::from_ref(value),
                    Check::In { values, .. } => values,
                    Check::Empty { .. } => &[],
                };
                values.iter().try_for_each(|value| match value {
                    Value::Text(name) if !self.knows(test.field, name) => Err(UnknownValue {
                        field: test.field,
                        term: name.clone(),
                    }),
                    _ => Ok(()),
                })
            }
        }
    }

    /// Whether the project has that name, for the fields that compare with
    /// names; any text goes for the others.
    fn knows(&self, field: Field, name: &str) -> bool {
        let searchable = self.searchable;
        match field {
            Field::Status => searchable
                .statuses
                .iter()
                .any(|status| same(&status.name, name)),
            Field::Sprint => searchable
                .sprints
                .iter()
                .any(|sprint| same(&sprint.name, name)),
            Field::Version => searchable
                .versions
                .iter()
                .any(|version| same(version, name)),
            Field::Assignee | Field::Reporter => {
                let in_issues = searchable
                    .issues
                    .iter()
                    .flat_map(|issue| issue.assignee.iter().chain([&issue.reporter]))
                    .filter_map(|person| person.name.as_ref());
                searchable
                    .people
                    .iter()
                    .chain(in_issues)
                    .any(|person| same(person, name))
            }
            _ => true,
        }
    }

    fn holds(&self, condition: &Condition, issue: &Candidate) -> bool {
        match condition {
            Condition::All(parts) => parts.iter().all(|part| self.holds(part, issue)),
            Condition::Any(parts) => parts.iter().any(|part| self.holds(part, issue)),
            Condition::Not(inner) => !self.holds(inner, issue),
            Condition::Test(test) => self.passes(test, issue),
        }
    }

    /// A negated test is the exact negation of its positive one, so it holds
    /// for an empty field.
    fn passes(&self, test: &Test, candidate: &Candidate) -> bool {
        let (field, issue) = (test.field, candidate.issue);
        match &test.check {
            Check::Compare { operator, value } => match operator {
                Operator::Equal => self.is(field, value, issue),
                Operator::NotEqual => !self.is(field, value, issue),
                Operator::Matches => candidate.contains(field, value),
                Operator::NotMatches => !candidate.contains(field, value),
                Operator::Greater => self.order(field, value, issue) == Some(Ordering::Greater),
                Operator::Less => self.order(field, value, issue) == Some(Ordering::Less),
                Operator::GreaterOrEqual => {
                    self.order(field, value, issue).is_some_and(Ordering::is_ge)
                }
                Operator::LessOrEqual => {
                    self.order(field, value, issue).is_some_and(Ordering::is_le)
                }
            },
            Check::In { negated, values } => {
                values.iter().any(|value| self.is(field, value, issue)) != *negated
            }
            Check::Empty { negated } => is_empty(field, issue) != *negated,
        }
    }

    fn group(&self, issue: &SearchedIssue) -> Option<StatusGroup> {
        self.searchable
            .statuses
            .iter()
            .find(|status| status.name == issue.status)
            .map(|status| status.group)
    }

    /// The day a date or `today()` means. Beyond what a date can hold, the
    /// first or the last one.
    fn day(&self, value: &Value) -> Option<Date> {
        match value {
            Value::Day(day) => Some(*day),
            Value::Today(None) => Some(self.today),
            Value::Today(Some(offset)) => Some(moved(self.today, *offset)),
            _ => None,
        }
    }

    fn is_person(&self, value: &Value, person: &SearchedPerson) -> bool {
        match value {
            Value::CurrentUser => person.account == self.actor,
            Value::Text(name) => person.name.as_ref().is_some_and(|own| same(own, name)),
            _ => false,
        }
    }

    /// `=`: whether the field of the issue is that value.
    fn is(&self, field: Field, value: &Value, issue: &SearchedIssue) -> bool {
        let named = |own: Option<&str>| match value {
            Value::Text(name) => own.is_some_and(|own| same(own, name)),
            _ => false,
        };
        match field {
            Field::Key => named(Some(&issue.key)),
            Field::Type => *value == Value::Type(issue.issue_type),
            Field::Status => named(Some(&issue.status)),
            Field::Group => self
                .group(issue)
                .is_some_and(|group| *value == Value::Group(group)),
            Field::Assignee => issue
                .assignee
                .as_ref()
                .is_some_and(|person| self.is_person(value, person)),
            Field::Reporter => self.is_person(value, &issue.reporter),
            Field::Priority => issue
                .priority
                .is_some_and(|priority| *value == Value::Priority(priority)),
            Field::Points => issue
                .points
                .is_some_and(|points| *value == Value::Points(points)),
            Field::Label => issue.labels.iter().any(|label| named(Some(label))),
            Field::Sprint => match value {
                Value::ActiveSprint => issue.sprint.as_ref().is_some_and(|sprint| sprint.active),
                _ => named(issue.sprint.as_ref().map(|sprint| sprint.name.as_str())),
            },
            Field::Version => named(issue.version.as_deref()),
            Field::Parent => named(issue.parent.as_deref()),
            Field::Title => named(Some(&issue.title)),
            Field::Start | Field::Due | Field::Created | Field::Updated => {
                self.order(field, value, issue) == Some(Ordering::Equal)
            }
            Field::Description | Field::Text | Field::Rank => false,
        }
    }

    /// How the field of the issue compares with the value; `None` when the
    /// field is empty.
    fn order(&self, field: Field, value: &Value, issue: &SearchedIssue) -> Option<Ordering> {
        let day = |own: Option<Date>| Some(own?.cmp(&self.day(value)?));
        match (field, value) {
            (Field::Priority, Value::Priority(priority)) => Some(issue.priority?.cmp(priority)),
            (Field::Points, Value::Points(points)) => Some(issue.points?.cmp(points)),
            (Field::Start, _) => day(issue.start),
            (Field::Due, _) => day(issue.due),
            (Field::Created, _) => day(Some(utc_day(issue.created))),
            (Field::Updated, _) => day(Some(utc_day(issue.updated))),
            _ => None,
        }
    }

    fn sort_key(&self, field: Field, issue: &SearchedIssue) -> Option<SortKey> {
        let text = |own: &str| SortKey::Text(fold(own));
        let person = |person: &SearchedPerson| person.name.as_deref().map(text);
        match field {
            Field::Key => Some(SortKey::Number(issue.number.into())),
            Field::Type => Some(SortKey::Number(issue.issue_type as u64)),
            Field::Status => {
                let position = self
                    .searchable
                    .statuses
                    .iter()
                    .position(|status| status.name == issue.status)?;
                Some(SortKey::Number(position as u64))
            }
            Field::Group => Some(SortKey::Number(self.group(issue)? as u64)),
            Field::Assignee => person(issue.assignee.as_ref()?),
            Field::Reporter => person(&issue.reporter),
            Field::Priority => Some(SortKey::Number(issue.priority? as u64)),
            Field::Points => Some(SortKey::Number(issue.points?.into())),
            Field::Sprint => Some(text(&issue.sprint.as_ref()?.name)),
            Field::Version => issue.version.as_deref().map(text),
            Field::Parent => key_number(issue.parent.as_deref()?).map(SortKey::Number),
            Field::Start => issue.start.map(SortKey::Day),
            Field::Due => issue.due.map(SortKey::Day),
            Field::Created => Some(SortKey::Instant(issue.created)),
            Field::Updated => Some(SortKey::Instant(issue.updated)),
            Field::Title => Some(text(&issue.title)),
            Field::Description => issue
                .description
                .as_deref()
                .filter(|own| !own.is_empty())
                .map(text),
            // As plain bytes (D54).
            Field::Rank => Some(SortKey::Text(issue.rank.clone())),
            Field::Label | Field::Text => None,
        }
    }
}

fn utc_day(instant: Timestamp) -> Date {
    instant.as_utc_date_time().date()
}

fn moved(today: Date, offset: Offset) -> Date {
    let days = i64::from(offset.amount) * if offset.weeks { 7 } else { 1 };
    let (days, limit) = if offset.backwards {
        (-days, Date::MIN)
    } else {
        (days, Date::MAX)
    };
    today.checked_add(Duration::days(days)).unwrap_or(limit)
}

/// `IS EMPTY`, for the fields that admit it.
fn is_empty(field: Field, issue: &SearchedIssue) -> bool {
    match field {
        Field::Assignee => issue.assignee.is_none(),
        Field::Priority => issue.priority.is_none(),
        Field::Points => issue.points.is_none(),
        Field::Label => issue.labels.is_empty(),
        Field::Sprint => issue.sprint.is_none(),
        Field::Version => issue.version.is_none(),
        Field::Parent => issue.parent.is_none(),
        Field::Start => issue.start.is_none(),
        Field::Due => issue.due.is_none(),
        Field::Description => issue.description.as_deref().is_none_or(str::is_empty),
        _ => false,
    }
}
