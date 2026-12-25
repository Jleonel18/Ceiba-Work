//! What a query means, without the words it was written with.

use time::Date;

use super::Field;
use crate::domain::{IssueType, Priority, StatusGroup};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Condition {
    /// Every one holds. None of them is another `All`.
    All(Vec<Condition>),
    /// Some holds. None of them is another `Any`.
    Any(Vec<Condition>),
    Not(Box<Condition>),
    Test(Test),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Test {
    pub(super) field: Field,
    pub(super) check: Check,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Check {
    Compare { operator: Operator, value: Value },
    In { negated: bool, values: Vec<Value> },
    Empty { negated: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Operator {
    Equal,
    NotEqual,
    Greater,
    GreaterOrEqual,
    Less,
    LessOrEqual,
    Matches,
    NotMatches,
}

impl Operator {
    pub(super) fn sign(self) -> &'static str {
        match self {
            Self::Equal => "=",
            Self::NotEqual => "!=",
            Self::Greater => ">",
            Self::GreaterOrEqual => ">=",
            Self::Less => "<",
            Self::LessOrEqual => "<=",
            Self::Matches => "~",
            Self::NotMatches => "!~",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
    /// As it was typed; it is compared folded.
    Text(String),
    Type(IssueType),
    Group(StatusGroup),
    Priority(Priority),
    Points(u32),
    Day(Date),
    /// `today()`, moved by some days or weeks.
    Today(Option<Offset>),
    CurrentUser,
    ActiveSprint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Offset {
    pub(super) backwards: bool,
    pub(super) amount: u32,
    pub(super) weeks: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sort {
    pub(super) field: Field,
    pub(super) descending: bool,
}
