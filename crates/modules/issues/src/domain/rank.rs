//! The rank of an issue in an ordered list (E5-4, D54): a fractional index,
//! so inserting an issue never renumbers the others.

/// The digits of the alphabet, in ascending order: base 36, zero first.
const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
/// One past the last digit, which stands for "no upper bound".
const DIGITS: usize = 36;

/// Why a text is not a valid rank, or why two ranks cannot be split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankViolation {
    /// Empty, outside `0-9a-z`, ending in `0`, or longer than
    /// [`Rank::MAX_LEN`].
    Malformed,
    /// [`Rank::between`] was given a lower bound that is not below its upper
    /// bound.
    NotOrdered,
    /// There is no rank in the gap: the result would be longer than
    /// [`Rank::MAX_LEN`].
    Exhausted,
}

/// The position of an issue in an ordered list, as a fractional index (D54).
///
/// A rank is 1 to [`Rank::MAX_LEN`] digits of `0-9a-z` that never ends in
/// `0`. Not ending in `0` is what leaves room below every rank; the digits
/// that follow only ever grow, so between any two ranks another one fits
/// until the length runs out.
///
/// The order is the byte order of the text, the same order as the digits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rank(String);

impl Rank {
    pub const MAX_LEN: usize = 64;

    /// Reads a rank from its text.
    pub fn parse(text: &str) -> Result<Self, RankViolation> {
        if text.is_empty() || text.len() > Self::MAX_LEN {
            return Err(RankViolation::Malformed);
        }
        if !text.bytes().all(is_digit) {
            return Err(RankViolation::Malformed);
        }
        if text.ends_with('0') {
            return Err(RankViolation::Malformed);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A rank strictly between `lower` and `upper` (None = no bound).
    pub fn between(lower: Option<&Rank>, upper: Option<&Rank>) -> Result<Self, RankViolation> {
        let from = lower.map_or("", Self::as_str);
        if upper.is_some_and(|to| from >= to.as_str()) {
            return Err(RankViolation::NotOrdered);
        }
        // With one end open, step to the next rank of a fixed width instead
        // of halving the room left: halving towards the open end adds a
        // digit every few calls, and appending is what creating does.
        let stepped = match (lower, upper) {
            (Some(lower), None) => stepped(lower.as_str(), Step::Up),
            (None, Some(upper)) => stepped(upper.as_str(), Step::Down),
            _ => None,
        };
        let text = stepped.unwrap_or_else(|| midpoint(from, upper.map(Self::as_str)));
        if text.len() > Self::MAX_LEN {
            return Err(RankViolation::Exhausted);
        }
        Self::parse(&text)
    }
}

/// The width a rank is stepped at when one end is open: room for
/// 36^[`STEP_WIDTH`] ranks before the text has to grow.
const STEP_WIDTH: usize = 6;

/// Which way [`step`] goes.
#[derive(Clone, Copy)]
enum Step {
    Up,
    Down,
}

/// The rank next to `rank` in the direction `towards`: first at
/// `max(len, STEP_WIDTH)` digits, and when that width has no room left
/// (`zz…z` going up, `00…01` going down), at `STEP_WIDTH` digits more, which
/// always has room. The result may be longer than [`Rank::MAX_LEN`]; the
/// caller checks that.
fn stepped(rank: &str, towards: Step) -> Option<String> {
    step(rank, towards, rank.len().max(STEP_WIDTH))
        .or_else(|| step(rank, towards, rank.len() + STEP_WIDTH))
}

/// The rank next to `rank` in the direction `towards`, as a number of
/// `width` digits (`rank` padded with zeros): the next number of that width
/// that does not end in `0`. A rank reads as the same fraction as its padded
/// text, so the order of the numbers is the order of the ranks, and keeping
/// the width keeps every later step as fine as this one. `None` when that
/// width has no such number.
fn step(rank: &str, towards: Step, width: usize) -> Option<String> {
    let mut digits: Vec<usize> = rank.bytes().map(digit).collect();
    digits.resize(width, 0);
    loop {
        count_once(&mut digits, towards)?;
        if digits.last() != Some(&0) {
            break;
        }
    }
    digits
        .iter()
        .map(|index| ALPHABET.get(*index).map(|byte| char::from(*byte)))
        .collect()
}

/// Adds or takes one from `digits`, a base-36 number. `None` when it would
/// overflow (all `z` going up) or go below zero (all `0` going down).
fn count_once(digits: &mut [usize], towards: Step) -> Option<()> {
    for current in digits.iter_mut().rev() {
        match towards {
            Step::Up if *current + 1 < DIGITS => {
                *current += 1;
                return Some(());
            }
            Step::Up => *current = 0,
            Step::Down if *current > 0 => {
                *current -= 1;
                return Some(());
            }
            Step::Down => *current = DIGITS - 1,
        }
    }
    None
}

/// Position of `byte` in the alphabet. Only parsed ranks and the empty
/// string reach [`midpoint`], so a byte outside the alphabet cannot appear;
/// it reads as the lowest digit instead of panicking.
fn digit(byte: u8) -> usize {
    match byte {
        b'0'..=b'9' => usize::from(byte - b'0'),
        b'a'..=b'z' => usize::from(byte - b'a') + 10,
        _ => 0,
    }
}

fn is_digit(byte: u8) -> bool {
    byte.is_ascii_digit() || byte.is_ascii_lowercase()
}

/// A rank strictly between `lower` and `upper`. `lower` is empty when there
/// is no lower bound and `upper` is absent when there is no upper bound; both
/// are valid ranks otherwise.
///
/// The result is never empty and never ends in `0`, but it may be longer
/// than [`Rank::MAX_LEN`]: the caller checks that, so a gap that has run out
/// is reported once, without walking the recursion again.
fn midpoint(lower: &str, upper: Option<&str>) -> String {
    if let Some(upper) = upper {
        // Everything the two bounds have in common is also common to the
        // result, so keep it and split the rest. `lower` is padded with
        // zeros: it is a floor, so it reads as the same prefix followed by
        // the lowest digits.
        let shared = shared_prefix(lower, upper);
        if shared > 0 {
            let mut text = String::with_capacity(upper.len() + 1);
            text.push_str(&upper[..shared]);
            let rest = lower.get(shared..).unwrap_or("");
            text.push_str(&midpoint(rest, Some(&upper[shared..])));
            return text;
        }
    }
    let low = lower.as_bytes().first().map_or(0, |byte| digit(*byte));
    let high = upper
        .and_then(|text| text.as_bytes().first())
        .map_or(DIGITS, |byte| digit(*byte));
    // A whole digit lies between the two first digits: use it and stop.
    if high.saturating_sub(low) > 1 {
        return char::from(ALPHABET[(low + high) / 2]).to_string();
    }
    // The digits are neighbours, so the upper bound's own first digit works
    // when something follows it.
    if let Some(upper) = upper
        && upper.len() > 1
    {
        return upper[..1].to_owned();
    }
    // Otherwise keep the lower bound's digit and go deeper to get above it.
    let mut text = char::from(ALPHABET[low]).to_string();
    let rest = lower.get(1..).unwrap_or("");
    text.push_str(&midpoint(rest, None));
    text
}

/// Length of the common prefix of `upper` and `lower`, reading `lower` as if
/// it were padded with zeros on the right.
fn shared_prefix(lower: &str, upper: &str) -> usize {
    let lower = lower.as_bytes();
    let upper = upper.as_bytes();
    let mut shared = 0;
    while shared < upper.len() {
        let floor = lower.get(shared).copied().unwrap_or(b'0');
        if floor != upper[shared] {
            break;
        }
        shared += 1;
    }
    shared
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// A linear congruential generator: the property tests are repeatable and
    /// need no dependency.
    struct Lcg(u64);

    impl Lcg {
        fn new(seed: u64) -> Self {
            Self(seed)
        }

        /// The next value. The high bits are the least correlated ones, so
        /// they are the ones callers use.
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.0 >> 33
        }
    }

    /// A valid rank of 1 to `max_len` digits, the last one never `0`.
    fn generated_rank(lcg: &mut Lcg, max_len: usize) -> Rank {
        let len = usize::try_from(lcg.next() % u64::try_from(max_len).unwrap()).unwrap() + 1;
        let mut text = String::with_capacity(len);
        for _ in 0..len {
            let index = usize::try_from(lcg.next() % u64::try_from(DIGITS).unwrap()).unwrap();
            text.push(char::from(ALPHABET[index]));
        }
        if text.ends_with('0') {
            text.pop();
            text.push('1');
        }
        Rank::parse(&text).unwrap()
    }

    #[test]
    fn the_first_rank_is_the_middle_digit() {
        let first = Rank::between(None, None).unwrap();
        assert_eq!(first.as_str(), "i");
    }

    #[test]
    fn a_rank_is_one_to_64_digits_that_never_ends_in_zero() {
        assert_eq!(Rank::parse(""), Err(RankViolation::Malformed));
        assert_eq!(Rank::parse("a0"), Err(RankViolation::Malformed));
        assert_eq!(Rank::parse("A"), Err(RankViolation::Malformed));
        assert_eq!(Rank::parse("-"), Err(RankViolation::Malformed));
        assert_eq!(Rank::parse("0"), Err(RankViolation::Malformed));
        assert_eq!(
            Rank::parse(&"a".repeat(Rank::MAX_LEN + 1)),
            Err(RankViolation::Malformed)
        );
        assert!(Rank::parse(&"a".repeat(Rank::MAX_LEN)).is_ok());
    }

    #[test]
    fn ranks_are_ordered_byte_by_byte() {
        let eleven = Rank::parse("11").unwrap();
        let two = Rank::parse("2").unwrap();
        assert!(eleven < two);
    }

    #[test]
    fn a_rank_cannot_be_split_against_itself_or_upside_down() {
        let rank = Rank::parse("m").unwrap();
        assert_eq!(
            Rank::between(Some(&rank), Some(&rank)),
            Err(RankViolation::NotOrdered)
        );
        let above = Rank::parse("n").unwrap();
        assert_eq!(
            Rank::between(Some(&above), Some(&rank)),
            Err(RankViolation::NotOrdered)
        );
    }

    #[test]
    fn a_rank_always_fits_strictly_between_two_others() {
        let mut lcg = Lcg::new(0xE5_04);
        let mut checked = 0;
        while checked < 10_000 {
            let low = generated_rank(&mut lcg, 8);
            let high = generated_rank(&mut lcg, 8);
            if low >= high {
                continue;
            }
            let found = Rank::between(Some(&low), Some(&high)).unwrap();
            assert!(
                low < found && found < high,
                "{low:?} < {found:?} < {high:?}"
            );
            assert!(Rank::parse(found.as_str()).is_ok());
            assert!(!found.as_str().ends_with('0'), "{found:?}");

            // The same promises hold with one end open.
            let above = Rank::between(Some(&low), None).unwrap();
            assert!(low < above, "{low:?} < {above:?}");
            assert!(Rank::parse(above.as_str()).is_ok());
            assert!(!above.as_str().ends_with('0'), "{above:?}");

            let below = Rank::between(None, Some(&high)).unwrap();
            assert!(below < high, "{below:?} < {high:?}");
            assert!(Rank::parse(below.as_str()).is_ok());
            assert!(!below.as_str().ends_with('0'), "{below:?}");

            checked += 1;
        }
    }

    #[test]
    fn thirty_insertions_in_the_same_gap_stay_ordered_and_valid() {
        let low = Rank::parse("1").unwrap();
        let mut high = Rank::parse("2").unwrap();
        for step in 0..30 {
            let found = Rank::between(Some(&low), Some(&high)).unwrap();
            assert!(low < found && found < high, "step {step}: {found:?}");
            assert!(found.as_str().len() <= Rank::MAX_LEN);
            assert!(Rank::parse(found.as_str()).is_ok());
            assert!(!found.as_str().ends_with('0'), "step {step}: {found:?}");
            high = found;
        }
    }

    #[test]
    fn every_gap_between_the_shortest_ranks_can_be_split() {
        // Every valid rank of one or two digits, in order: 35 + 36 * 35.
        let mut all = Vec::new();
        for first in ALPHABET.iter().skip(1) {
            all.push(Rank::parse(&char::from(*first).to_string()).unwrap());
        }
        for first in ALPHABET {
            for last in ALPHABET.iter().skip(1) {
                let text = format!("{}{}", char::from(*first), char::from(*last));
                all.push(Rank::parse(&text).unwrap());
            }
        }
        all.sort();
        assert_eq!(all.len(), 35 + 36 * 35);
        for (index, low) in all.iter().enumerate() {
            for high in &all[index + 1..] {
                let found = Rank::between(Some(low), Some(high)).unwrap();
                assert!(
                    low.as_str() < found.as_str() && found.as_str() < high.as_str(),
                    "{low:?} < {found:?} < {high:?}"
                );
                assert!(Rank::parse(found.as_str()).is_ok());
                assert!(!found.as_str().ends_with('0'));
            }
        }
    }

    #[test]
    fn appending_and_prepending_many_times_keeps_the_ranks_short() {
        // What creating does (always after the highest rank) and what
        // dragging to the very top or bottom does: the text must not grow
        // with every few calls.
        for start in ["i", "0000000001i", "z", "1"] {
            let mut last = Rank::parse(start).unwrap();
            for step in 0..10_000 {
                let next = Rank::between(Some(&last), None).unwrap();
                assert!(last < next, "{start} step {step}: {last:?} < {next:?}");
                assert!(next.as_str().len() <= start.len().max(STEP_WIDTH));
                last = next;
            }
            let mut first = Rank::parse(start).unwrap();
            for step in 0..10_000 {
                let next = Rank::between(None, Some(&first)).unwrap();
                assert!(next < first, "{start} step {step}: {next:?} < {first:?}");
                assert!(
                    next.as_str().len() <= start.len() + 2 * STEP_WIDTH,
                    "{start} step {step}: {first:?} -> {next:?}"
                );
                first = next;
            }
        }
    }

    #[test]
    fn the_open_ends_step_by_one_at_a_fixed_width() {
        let rank = |text: &str| Rank::parse(text).unwrap();
        let after = |text: &str| Rank::between(Some(&rank(text)), None).unwrap();
        let before = |text: &str| Rank::between(None, Some(&rank(text))).unwrap();
        assert_eq!(after("i").as_str(), "i00001");
        assert_eq!(after("0000000001i").as_str(), "0000000001j");
        assert_eq!(after("a0000z").as_str(), "a00011");
        assert_eq!(before("i").as_str(), "hzzzzz");
        assert_eq!(before("a00001").as_str(), "9zzzzz");
        // No number of that width is below `000001`: one more step of width.
        assert_eq!(before("000001").as_str(), "000000zzzzzz");
        assert_eq!(after("zzzzzz").as_str(), "zzzzzz000001");
        // Nor above `zz…z` of the longest length: the gap has run out.
        let last = rank(&"z".repeat(Rank::MAX_LEN));
        assert_eq!(
            Rank::between(Some(&last), None),
            Err(RankViolation::Exhausted)
        );
    }

    #[test]
    fn filling_a_gap_until_the_space_runs_out_is_reported_not_a_panic() {
        // Every step takes the place just above the same lower bound, so the
        // text grows by one digit each time the last digit runs out.
        let low = Rank::parse("1").unwrap();
        let mut high = Rank::parse("2").unwrap();
        let mut steps = 0;
        let violation = loop {
            steps += 1;
            assert!(steps <= 2_000, "no exhaustion after 2 000 steps");
            match Rank::between(Some(&low), Some(&high)) {
                Ok(found) => {
                    assert!(
                        low < found && found < high,
                        "{low:?} < {found:?} < {high:?}"
                    );
                    assert!(found.as_str().len() <= Rank::MAX_LEN);
                    assert!(Rank::parse(found.as_str()).is_ok());
                    high = found;
                }
                Err(violation) => break violation,
            }
        };
        assert_eq!(violation, RankViolation::Exhausted);
        assert_eq!(high.as_str().len(), Rank::MAX_LEN);
    }
}
