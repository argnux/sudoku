//! Sudoku digits and compact sets of digits.

use std::fmt;
use std::num::NonZeroU8;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not, Sub, SubAssign};

use serde::{Deserialize, Serialize};

/// A digit from 1 to 9.
///
/// Stored as a [`NonZeroU8`], so `Option<Digit>` is a single byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Digit(NonZeroU8);

impl Digit {
    /// All nine digits in ascending order.
    pub const ALL: [Digit; 9] = {
        let mut all = [Digit(NonZeroU8::MIN); 9];
        let mut i = 0;
        while i < 9 {
            all[i] = match Digit::new(i as u8 + 1) {
                Some(d) => d,
                None => unreachable!(),
            };
            i += 1;
        }
        all
    };

    /// Returns the digit `n`, or `None` if `n` is not in `1..=9`.
    #[must_use]
    pub const fn new(n: u8) -> Option<Self> {
        if n > 9 {
            return None;
        }
        match NonZeroU8::new(n) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    /// The numeric value, `1..=9`.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0.get()
    }

    /// Zero-based index, `0..9`, handy for per-digit arrays.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0.get() as usize - 1
    }

    /// Returns the digit whose zero-based index is `i`.
    ///
    /// # Panics
    ///
    /// Panics if `i >= 9`.
    #[must_use]
    pub const fn from_index(i: usize) -> Self {
        Self::ALL[i]
    }

    const fn bit(self) -> u16 {
        1 << self.0.get()
    }
}

/// Error returned when converting a number outside `1..=9` into a [`Digit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDigit(pub u8);

impl fmt::Display for InvalidDigit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not a sudoku digit (expected 1..=9)", self.0)
    }
}

impl std::error::Error for InvalidDigit {}

impl TryFrom<u8> for Digit {
    type Error = InvalidDigit;

    fn try_from(n: u8) -> Result<Self, Self::Error> {
        Self::new(n).ok_or(InvalidDigit(n))
    }
}

impl From<Digit> for u8 {
    fn from(d: Digit) -> Self {
        d.get()
    }
}

impl fmt::Display for Digit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.get(), f)
    }
}

/// A set of digits stored as a bitmask: bit `n` is set when digit `n` is present.
///
/// Used for candidates, pencil marks and the solver's occupancy masks.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(from = "u16", into = "u16")]
pub struct DigitSet(u16);

impl DigitSet {
    /// The empty set.
    pub const EMPTY: Self = Self(0);
    /// The set of all nine digits.
    pub const ALL: Self = Self(0b11_1111_1110);

    /// Builds a set from raw bits; bits outside `1..=9` are dropped.
    #[must_use]
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// The raw bitmask (bit `n` = digit `n`).
    #[must_use]
    pub const fn bits(self) -> u16 {
        self.0
    }

    /// A set holding just `d`.
    #[must_use]
    pub const fn single(d: Digit) -> Self {
        Self(d.bit())
    }

    /// Whether `d` is in the set.
    #[must_use]
    pub const fn contains(self, d: Digit) -> bool {
        self.0 & d.bit() != 0
    }

    /// Adds `d`; returns whether it was newly inserted.
    pub fn insert(&mut self, d: Digit) -> bool {
        let added = !self.contains(d);
        self.0 |= d.bit();
        added
    }

    /// Removes `d`; returns whether it was present.
    pub fn remove(&mut self, d: Digit) -> bool {
        let present = self.contains(d);
        self.0 &= !d.bit();
        present
    }

    /// Adds `d` if absent, removes it otherwise.
    pub fn toggle(&mut self, d: Digit) {
        self.0 ^= d.bit();
    }

    /// Number of digits in the set.
    #[must_use]
    pub const fn len(self) -> u32 {
        self.0.count_ones()
    }

    /// Whether the set is empty.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The only digit in the set, if it has exactly one.
    #[must_use]
    pub fn single_digit(self) -> Option<Digit> {
        if self.len() == 1 {
            Digit::new(self.0.trailing_zeros() as u8)
        } else {
            None
        }
    }

    /// The smallest digit in the set.
    #[must_use]
    pub fn first(self) -> Option<Digit> {
        if self.is_empty() {
            None
        } else {
            Digit::new(self.0.trailing_zeros() as u8)
        }
    }

    /// Iterates the digits in ascending order.
    #[must_use]
    pub fn iter(self) -> DigitSetIter {
        DigitSetIter(self.0)
    }
}

impl fmt::Debug for DigitSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter().map(Digit::get)).finish()
    }
}

impl From<u16> for DigitSet {
    fn from(bits: u16) -> Self {
        Self::from_bits(bits)
    }
}

impl From<DigitSet> for u16 {
    fn from(set: DigitSet) -> Self {
        set.0
    }
}

impl From<Digit> for DigitSet {
    fn from(d: Digit) -> Self {
        Self::single(d)
    }
}

impl FromIterator<Digit> for DigitSet {
    fn from_iter<I: IntoIterator<Item = Digit>>(iter: I) -> Self {
        let mut set = Self::EMPTY;
        for d in iter {
            set.insert(d);
        }
        set
    }
}

impl IntoIterator for DigitSet {
    type Item = Digit;
    type IntoIter = DigitSetIter;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Iterator over the digits of a [`DigitSet`], ascending.
#[derive(Debug, Clone)]
pub struct DigitSetIter(u16);

impl Iterator for DigitSetIter {
    type Item = Digit;

    fn next(&mut self) -> Option<Digit> {
        if self.0 == 0 {
            return None;
        }
        let n = self.0.trailing_zeros() as u8;
        self.0 &= self.0 - 1;
        Digit::new(n)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.0.count_ones() as usize;
        (n, Some(n))
    }
}

impl ExactSizeIterator for DigitSetIter {}

impl BitOr for DigitSet {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for DigitSet {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for DigitSet {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for DigitSet {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl Sub for DigitSet {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 & !rhs.0)
    }
}

impl SubAssign for DigitSet {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 &= !rhs.0;
    }
}

impl Not for DigitSet {
    type Output = Self;
    fn not(self) -> Self {
        Self(!self.0 & Self::ALL.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(n: u8) -> Digit {
        Digit::new(n).unwrap()
    }

    #[test]
    fn digit_range() {
        assert_eq!(Digit::new(0), None);
        assert_eq!(Digit::new(10), None);
        assert_eq!(Digit::new(5).map(Digit::get), Some(5));
        assert_eq!(Digit::try_from(0), Err(InvalidDigit(0)));
        assert_eq!(size_of::<Option<Digit>>(), 1);
    }

    #[test]
    fn digit_all_and_index() {
        for (i, digit) in Digit::ALL.into_iter().enumerate() {
            assert_eq!(digit.index(), i);
            assert_eq!(Digit::from_index(i), digit);
        }
    }

    #[test]
    fn set_operations() {
        let mut s = DigitSet::EMPTY;
        assert!(s.insert(d(3)));
        assert!(!s.insert(d(3)));
        s.insert(d(7));
        assert_eq!(s.len(), 2);
        assert_eq!(s.iter().map(Digit::get).collect::<Vec<_>>(), [3, 7]);
        assert_eq!(s.first(), Some(d(3)));
        assert_eq!(s.single_digit(), None);
        assert!(s.remove(d(3)));
        assert_eq!(s.single_digit(), Some(d(7)));
        s.toggle(d(7));
        assert!(s.is_empty());
        assert_eq!((!DigitSet::EMPTY), DigitSet::ALL);
        assert_eq!(DigitSet::ALL.len(), 9);
        assert_eq!(DigitSet::from_bits(0xFFFF), DigitSet::ALL);
    }

    #[test]
    fn serde_roundtrip() {
        let s: DigitSet = [d(1), d(9)].into_iter().collect();
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(json, "514");
        assert_eq!(serde_json::from_str::<DigitSet>(&json).unwrap(), s);
        assert!(serde_json::from_str::<Digit>("0").is_err());
        assert_eq!(serde_json::from_str::<Digit>("4").unwrap(), d(4));
    }
}
