//! Reads a query by recursive descent. Only parentheses recurse, and no
//! deeper than [`MAX_NESTING`], so no text overflows the stack.

use time::{Date, Month};

use super::field::Kind as FieldKind;
use super::fold::fold;
use super::lexer::{self, Kind, Token};
use super::tree::{Check, Condition, Offset, Operator, Sort, Test, Value};
use super::words::{self, GROUPS, PRIORITIES, TYPES};
use super::{
    Field, MAX_IN_VALUES, MAX_NESTING, MAX_QUERY_CHARS, MAX_SORTS, MAX_TESTS, QueryError,
    QueryProblem,
};

pub(super) fn parse(text: &str) -> Result<(Option<Condition>, Vec<Sort>), QueryError> {
    // Counted before anything else is done with it.
    if text.chars().nth(MAX_QUERY_CHARS).is_some() {
        return Err(QueryError::too_long());
    }
    let characters: Vec<char> = text.chars().collect();
    let mut parser = Parser {
        tokens: lexer::tokens(&characters)?,
        characters,
        next: 0,
        tests: 0,
        listed: 0,
    };
    let condition = if parser.tokens.is_empty() || parser.at_order() {
        None
    } else {
        Some(parser.any(0)?)
    };
    let sorts = if parser.at_order() {
        parser.order()?
    } else {
        Vec::new()
    };
    match parser.peek() {
        Some(_) => Err(parser.unexpected()),
        None => Ok((condition, sorts)),
    }
}

struct Parser {
    characters: Vec<char>,
    tokens: Vec<Token>,
    next: usize,
    tests: usize,
    listed: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.next)
    }

    fn take(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.next).cloned();
        self.next += usize::from(token.is_some());
        token
    }

    /// The next token if it is a word, folded.
    fn word(&self) -> Option<String> {
        match self.peek() {
            Some(Token {
                kind: Kind::Word(word),
                ..
            }) => Some(fold(word)),
            _ => None,
        }
    }

    fn skip_word(&mut self, accepted: &[&str]) -> bool {
        let found = self
            .word()
            .is_some_and(|word| accepted.contains(&word.as_str()));
        self.next += usize::from(found);
        found
    }

    fn skip(&mut self, kind: &Kind) -> bool {
        let found = self.peek().is_some_and(|token| token.kind == *kind);
        self.next += usize::from(found);
        found
    }

    fn at_order(&self) -> bool {
        matches!(self.word().as_deref(), Some("order" | "ordenar"))
    }

    fn typed(&self, token: &Token) -> String {
        self.characters[token.at..token.end].iter().collect()
    }

    /// A problem with a token, quoting it as it was typed.
    fn about(&self, problem: QueryProblem, token: &Token) -> QueryError {
        QueryError {
            problem,
            at: token.at,
            term: Some(self.typed(token)),
        }
    }

    /// The next token is not what comes here, or the text ended.
    fn unexpected(&self) -> QueryError {
        match self.peek() {
            Some(token) => self.about(QueryProblem::Unexpected, token),
            None => QueryError {
                problem: QueryProblem::Unexpected,
                at: self.characters.len(),
                term: None,
            },
        }
    }

    fn expect(&mut self, kind: &Kind) -> Result<(), QueryError> {
        if self.skip(kind) {
            Ok(())
        } else {
            Err(self.unexpected())
        }
    }

    fn any(&mut self, depth: usize) -> Result<Condition, QueryError> {
        let mut parts = Vec::new();
        loop {
            match self.all(depth)? {
                Condition::Any(inner) => parts.extend(inner),
                other => parts.push(other),
            }
            if !self.skip_word(&["or", "o"]) {
                return Ok(one_or(parts, Condition::Any));
            }
        }
    }

    fn all(&mut self, depth: usize) -> Result<Condition, QueryError> {
        let mut parts = Vec::new();
        loop {
            match self.negation(depth)? {
                Condition::All(inner) => parts.extend(inner),
                other => parts.push(other),
            }
            if !self.skip_word(&["and", "y"]) {
                return Ok(one_or(parts, Condition::All));
            }
        }
    }

    fn negation(&mut self, depth: usize) -> Result<Condition, QueryError> {
        let negated = self.skip_word(&["not", "no"]);
        let condition = match self.peek() {
            Some(token) if token.kind == Kind::Open => {
                if depth == MAX_NESTING {
                    return Err(self.about(QueryProblem::TooComplex, token));
                }
                self.next += 1;
                let inner = self.any(depth + 1)?;
                self.expect(&Kind::Close)?;
                inner
            }
            _ => Condition::Test(self.test()?),
        };
        Ok(if negated {
            Condition::Not(Box::new(condition))
        } else {
            condition
        })
    }

    /// A word that names a field, with its token.
    fn field(&mut self) -> Result<(Field, Token), QueryError> {
        let Some(token) = self.peek().cloned() else {
            return Err(self.unexpected());
        };
        let Kind::Word(word) = &token.kind else {
            return Err(self.unexpected());
        };
        if words::is_reserved(word) {
            return Err(self.unexpected());
        }
        let field = Field::named(&fold(word))
            .ok_or_else(|| self.about(QueryProblem::UnknownField, &token))?;
        self.next += 1;
        Ok((field, token))
    }

    fn test(&mut self) -> Result<Test, QueryError> {
        let (field, token) = self.field()?;
        if self.tests == MAX_TESTS {
            return Err(self.about(QueryProblem::TooComplex, &token));
        }
        self.tests += 1;
        let check = self.check(field)?;
        Ok(Test { field, check })
    }

    fn check(&mut self, field: Field) -> Result<Check, QueryError> {
        let Some(token) = self.peek().cloned() else {
            return Err(self.unexpected());
        };
        let admitted = |admits: bool, parser: &Self| {
            if admits {
                Ok(())
            } else {
                Err(parser.about(QueryProblem::OperatorNotAllowed, &token))
            }
        };
        let spec = field.spec();
        if let Kind::Operator(operator) = token.kind {
            let admits = match operator {
                Operator::Equal | Operator::NotEqual => spec.equals,
                Operator::Matches | Operator::NotMatches => spec.matches,
                Operator::Greater
                | Operator::GreaterOrEqual
                | Operator::Less
                | Operator::LessOrEqual => spec.orders,
            };
            admitted(admits, self)?;
            self.next += 1;
            let value = self.value(field)?;
            return Ok(Check::Compare { operator, value });
        }
        let negated = self.skip_word(&["not", "no"]);
        if self.skip_word(&["in", "en"]) {
            admitted(spec.equals, self)?;
            let values = self.list(field)?;
            return Ok(Check::In { negated, values });
        }
        if self.skip_word(&["is", "esta"]) {
            admitted(spec.empties, self)?;
            // "NO ESTÁ VACÍO" and "ESTÁ NO VACÍO" say the same.
            let negated = negated || self.skip_word(&["not", "no"]);
            if !self.skip_word(&["empty", "vacio"]) {
                return Err(self.unexpected());
            }
            return Ok(Check::Empty { negated });
        }
        Err(self.unexpected())
    }

    /// The values of an `IN`, between parentheses.
    fn list(&mut self, field: Field) -> Result<Vec<Value>, QueryError> {
        self.expect(&Kind::Open)?;
        let mut values = Vec::new();
        loop {
            if let Some(token) = self.peek()
                && self.listed == MAX_IN_VALUES
            {
                return Err(self.about(QueryProblem::TooComplex, token));
            }
            values.push(self.value(field)?);
            self.listed += 1;
            if !self.skip(&Kind::Comma) {
                self.expect(&Kind::Close)?;
                return Ok(values);
            }
        }
    }

    fn value(&mut self, field: Field) -> Result<Value, QueryError> {
        let Some(token) = self.peek().cloned() else {
            return Err(self.unexpected());
        };
        match &token.kind {
            Kind::Word(word) => {
                let is_call = self
                    .tokens
                    .get(self.next + 1)
                    .is_some_and(|next| next.kind == Kind::Open);
                if is_call {
                    return self.function(field, &token, word);
                }
                if words::is_reserved(word) {
                    return Err(self.unexpected());
                }
                self.next += 1;
                self.literal(field, &token, word)
            }
            Kind::Quoted(text) => {
                self.next += 1;
                self.literal(field, &token, text)
            }
            _ => Err(self.unexpected()),
        }
    }

    /// The value a word or a quoted text is for a field.
    fn literal(&self, field: Field, token: &Token, text: &str) -> Result<Value, QueryError> {
        let error = |problem| QueryError {
            problem,
            at: token.at,
            term: Some(text.to_owned()),
        };
        let unknown = || error(QueryProblem::UnknownWord);
        let invalid = || error(QueryProblem::InvalidValue);
        match field.spec().kind {
            FieldKind::Type => words::value_named(TYPES, text)
                .map(Value::Type)
                .ok_or_else(unknown),
            FieldKind::Group => words::value_named(GROUPS, text)
                .map(Value::Group)
                .ok_or_else(unknown),
            FieldKind::Priority => words::value_named(PRIORITIES, text)
                .map(Value::Priority)
                .ok_or_else(unknown),
            FieldKind::Points => number(text).map(Value::Points).ok_or_else(invalid),
            FieldKind::Date => date(text).map(Value::Day).ok_or_else(invalid),
            FieldKind::Text | FieldKind::Person | FieldKind::Sprint => {
                Ok(Value::Text(text.to_owned()))
            }
        }
    }

    fn function(&mut self, field: Field, token: &Token, name: &str) -> Result<Value, QueryError> {
        let (kind, value) = match fold(name).as_str() {
            "currentuser" | "yo" => (FieldKind::Person, Value::CurrentUser),
            "activesprint" | "sprintactivo" => (FieldKind::Sprint, Value::ActiveSprint),
            "today" | "hoy" => (FieldKind::Date, Value::Today(None)),
            _ => return Err(self.about(QueryProblem::UnknownFunction, token)),
        };
        if field.spec().kind != kind {
            return Err(self.about(QueryProblem::InvalidValue, token));
        }
        // Its name and the "(" that made it a call.
        self.next += 2;
        self.expect(&Kind::Close)?;
        match value {
            Value::Today(_) => Ok(Value::Today(self.offset()?)),
            other => Ok(other),
        }
    }

    /// What may follow `today()`: `+ 7d`, `-2w`... A minus is part of a
    /// word, so it may come stuck to the amount.
    fn offset(&mut self) -> Result<Option<Offset>, QueryError> {
        let Some(token) = self.peek().cloned() else {
            return Ok(None);
        };
        let (backwards, stuck) = match &token.kind {
            Kind::Plus => (false, ""),
            Kind::Word(word) => match word.strip_prefix('-') {
                Some(rest) => (true, rest),
                None => return Ok(None),
            },
            _ => return Ok(None),
        };
        self.next += 1;
        let (amount, at) = if stuck.is_empty() {
            match self.take() {
                Some(Token {
                    kind: Kind::Word(word),
                    at,
                    ..
                }) => (word, at),
                Some(_) => {
                    self.next -= 1;
                    return Err(self.unexpected());
                }
                None => return Err(self.unexpected()),
            }
        } else {
            (stuck.to_owned(), token.at + 1)
        };
        let invalid = || QueryError {
            problem: QueryProblem::InvalidValue,
            at,
            term: Some(amount.clone()),
        };
        let mut digits = amount.chars();
        let weeks = match digits.next_back().map(|unit| unit.to_ascii_lowercase()) {
            Some('d') => false,
            // "semanas" in Spanish.
            Some('w' | 's') => true,
            _ => return Err(invalid()),
        };
        Ok(Some(Offset {
            backwards,
            amount: number(digits.as_str()).ok_or_else(invalid)?,
            weeks,
        }))
    }

    /// `ORDER BY field [ASC|DESC], ...`.
    fn order(&mut self) -> Result<Vec<Sort>, QueryError> {
        self.next += 1;
        if !self.skip_word(&["by", "por"]) {
            return Err(self.unexpected());
        }
        let mut sorts: Vec<Sort> = Vec::new();
        loop {
            let (field, token) = self.field()?;
            if !field.spec().sorts {
                return Err(self.about(QueryProblem::OperatorNotAllowed, &token));
            }
            if sorts.len() == MAX_SORTS || sorts.iter().any(|sort| sort.field == field) {
                return Err(self.about(QueryProblem::TooComplex, &token));
            }
            let descending = self.skip_word(&["desc"]);
            if !descending {
                self.skip_word(&["asc"]);
            }
            sorts.push(Sort { field, descending });
            if !self.skip(&Kind::Comma) {
                return Ok(sorts);
            }
        }
    }
}

/// The only part, or all of them joined.
fn one_or(mut parts: Vec<Condition>, join: fn(Vec<Condition>) -> Condition) -> Condition {
    match parts.pop() {
        Some(only) if parts.is_empty() => only,
        Some(last) => {
            parts.push(last);
            join(parts)
        }
        None => join(parts),
    }
}

/// A whole number written only with digits.
fn number(text: &str) -> Option<u32> {
    if text.bytes().all(|byte| byte.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// A date written `YYYY-MM-DD`.
fn date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let month = Month::try_from(u8::try_from(number(month)?).ok()?).ok()?;
    let day = u8::try_from(number(day)?).ok()?;
    Date::from_calendar_date(i32::try_from(number(year)?).ok()?, month, day).ok()
}
