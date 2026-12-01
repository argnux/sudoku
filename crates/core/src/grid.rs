//! The 9×9 board, its houses (rows, columns, boxes) and peers.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::digit::{Digit, DigitSet};

/// Number of cells on the board.
pub const CELLS: usize = 81;

/// Index of a cell, `0..81`, in row-major order (`row * 9 + col`).
pub type CellIdx = usize;

/// Row of a cell, `0..9`.
#[must_use]
pub const fn row_of(cell: CellIdx) -> usize {
    cell / 9
}

/// Column of a cell, `0..9`.
#[must_use]
pub const fn col_of(cell: CellIdx) -> usize {
    cell % 9
}

/// Box (3×3 block) of a cell, `0..9`, numbered row-major.
#[must_use]
pub const fn box_of(cell: CellIdx) -> usize {
    (cell / 27) * 3 + (cell % 9) / 3
}

/// Cell index from row and column.
#[must_use]
pub const fn cell_at(row: usize, col: usize) -> CellIdx {
    row * 9 + col
}

/// A house: a row, a column or a box — nine cells that must hold distinct digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum House {
    /// Row `0..9`.
    Row(usize),
    /// Column `0..9`.
    Col(usize),
    /// Box `0..9`.
    Box(usize),
}

impl House {
    /// All 27 houses: rows, then columns, then boxes.
    pub const ALL: [House; 27] = {
        let mut all = [House::Row(0); 27];
        let mut i = 0;
        while i < 9 {
            all[i] = House::Row(i);
            all[9 + i] = House::Col(i);
            all[18 + i] = House::Box(i);
            i += 1;
        }
        all
    };

    /// The nine cells of the house, in ascending order.
    #[must_use]
    pub const fn cells(self) -> &'static [CellIdx; 9] {
        match self {
            House::Row(r) => &HOUSE_CELLS[r],
            House::Col(c) => &HOUSE_CELLS[9 + c],
            House::Box(b) => &HOUSE_CELLS[18 + b],
        }
    }
}

impl fmt::Display for House {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            House::Row(i) => write!(f, "row {}", i + 1),
            House::Col(i) => write!(f, "column {}", i + 1),
            House::Box(i) => write!(f, "box {}", i + 1),
        }
    }
}

/// Cells of every house, indexed like [`House::ALL`].
const HOUSE_CELLS: [[CellIdx; 9]; 27] = {
    let mut t = [[0; 9]; 27];
    let mut i = 0;
    while i < 9 {
        let mut j = 0;
        while j < 9 {
            t[i][j] = cell_at(i, j);
            t[9 + i][j] = cell_at(j, i);
            t[18 + i][j] = cell_at((i / 3) * 3 + j / 3, (i % 3) * 3 + j % 3);
            j += 1;
        }
        i += 1;
    }
    t
};

/// For every cell, the 20 other cells sharing a row, column or box with it.
pub const PEERS: [[CellIdx; 20]; CELLS] = {
    let mut t = [[0; 20]; CELLS];
    let mut cell = 0;
    while cell < CELLS {
        let mut n = 0;
        let mut other = 0;
        while other < CELLS {
            if other != cell
                && (row_of(other) == row_of(cell)
                    || col_of(other) == col_of(cell)
                    || box_of(other) == box_of(cell))
            {
                t[cell][n] = other;
                n += 1;
            }
            other += 1;
        }
        assert!(n == 20);
        cell += 1;
    }
    t
};

/// A 9×9 sudoku board. Each cell is either empty or holds a [`Digit`].
///
/// Text form (see [`FromStr`] and [`Display`](fmt::Display)): 81 characters in
/// row-major order, `1`–`9` for digits and `.` or `0` for empty cells.
/// Whitespace is ignored when parsing, so puzzles may be written as a 9×9 block.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Grid([Option<Digit>; CELLS]);

impl Grid {
    /// A board with every cell empty.
    #[must_use]
    pub const fn empty() -> Self {
        Self([None; CELLS])
    }

    /// The digit in `cell`, if any.
    ///
    /// # Panics
    ///
    /// Panics if `cell >= 81`.
    #[must_use]
    pub const fn get(&self, cell: CellIdx) -> Option<Digit> {
        self.0[cell]
    }

    /// Puts `value` into `cell` (`None` clears it).
    ///
    /// # Panics
    ///
    /// Panics if `cell >= 81`.
    pub fn set(&mut self, cell: CellIdx, value: Option<Digit>) {
        self.0[cell] = value;
    }

    /// All cells in row-major order.
    #[must_use]
    pub const fn cells(&self) -> &[Option<Digit>; CELLS] {
        &self.0
    }

    /// Number of filled cells.
    #[must_use]
    pub fn filled_count(&self) -> usize {
        self.0.iter().flatten().count()
    }

    /// Whether every cell holds a digit.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.0.iter().all(Option::is_some)
    }

    /// Digits already placed among the peers of `cell`.
    #[must_use]
    pub fn peer_digits(&self, cell: CellIdx) -> DigitSet {
        PEERS[cell].iter().filter_map(|&p| self.0[p]).collect()
    }

    /// Digits that can go into `cell` without breaking a rule.
    /// Empty for filled cells.
    #[must_use]
    pub fn candidates(&self, cell: CellIdx) -> DigitSet {
        if self.0[cell].is_some() {
            DigitSet::EMPTY
        } else {
            !self.peer_digits(cell)
        }
    }

    /// Marks every cell whose digit repeats in one of its houses.
    #[must_use]
    pub fn conflicts(&self) -> [bool; CELLS] {
        let mut out = [false; CELLS];
        for (cell, flag) in out.iter_mut().enumerate() {
            if let Some(d) = self.0[cell] {
                *flag = PEERS[cell].iter().any(|&p| self.0[p] == Some(d));
            }
        }
        out
    }

    /// Whether no digit repeats in any house.
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        !self.conflicts().contains(&true)
    }

    /// Whether the board is full and consistent.
    #[must_use]
    pub fn is_solved(&self) -> bool {
        self.is_full() && self.is_consistent()
    }

    /// Whether every digit of `self` sits in the same cell of `other`.
    #[must_use]
    pub fn is_subset_of(&self, other: &Grid) -> bool {
        self.0
            .iter()
            .zip(&other.0)
            .all(|(a, b)| a.is_none() || a == b)
    }
}

impl Default for Grid {
    fn default() -> Self {
        Self::empty()
    }
}

/// Error returned when parsing a [`Grid`] from text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseGridError {
    /// The text did not contain exactly 81 cells.
    WrongLength(usize),
    /// A character other than `1`–`9`, `.`, `0` or whitespace.
    InvalidChar {
        /// The offending character.
        ch: char,
        /// Index of the cell it would have filled.
        cell: usize,
    },
}

impl fmt::Display for ParseGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLength(n) => write!(f, "expected 81 cells, found {n}"),
            Self::InvalidChar { ch, cell } => {
                write!(f, "invalid character {ch:?} at cell {cell}")
            }
        }
    }
}

impl std::error::Error for ParseGridError {}

impl FromStr for Grid {
    type Err = ParseGridError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut grid = Self::empty();
        let mut n = 0;
        for ch in s.chars().filter(|c| !c.is_whitespace()) {
            let value = match ch {
                '.' | '0' => None,
                '1'..='9' => Digit::new(ch as u8 - b'0'),
                _ => return Err(ParseGridError::InvalidChar { ch, cell: n }),
            };
            if n < CELLS {
                grid.0[n] = value;
            }
            n += 1;
        }
        if n == CELLS {
            Ok(grid)
        } else {
            Err(ParseGridError::WrongLength(n))
        }
    }
}

/// `{}` prints the compact 81-character form; `{:#}` prints a 9×9 block with box separators.
impl fmt::Display for Grid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use fmt::Write;
        let pretty = f.alternate();
        for (i, cell) in self.0.iter().enumerate() {
            if pretty && i > 0 {
                if i % 27 == 0 {
                    f.write_str("\n------+-------+------\n")?;
                } else if i % 9 == 0 {
                    f.write_char('\n')?;
                } else if i % 3 == 0 {
                    f.write_str(" | ")?;
                } else {
                    f.write_char(' ')?;
                }
            }
            match cell {
                Some(d) => f.write_char(char::from(b'0' + d.get()))?,
                None => f.write_char('.')?,
            }
        }
        Ok(())
    }
}

impl fmt::Debug for Grid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Grid(\"{self}\")")
    }
}

impl Serialize for Grid {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Grid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUZZLE: &str =
        "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";

    #[test]
    fn empty_grid() {
        let grid = Grid::empty();
        assert_eq!(grid.filled_count(), 0);
        assert!(!grid.is_full());
        assert_eq!(grid, Grid::default());
    }

    #[test]
    fn coordinates() {
        assert_eq!(cell_at(4, 7), 43);
        assert_eq!((row_of(43), col_of(43), box_of(43)), (4, 7, 5));
        assert_eq!(box_of(0), 0);
        assert_eq!(box_of(80), 8);
        assert_eq!(box_of(cell_at(3, 2)), 3);
    }

    #[test]
    fn houses_partition_the_board() {
        for kind in 0..3 {
            let mut seen = [0u8; CELLS];
            for house in &House::ALL[kind * 9..kind * 9 + 9] {
                for &cell in house.cells() {
                    seen[cell] += 1;
                }
            }
            assert!(seen.iter().all(|&n| n == 1));
        }
        assert_eq!(House::Box(4).cells(), &[30, 31, 32, 39, 40, 41, 48, 49, 50]);
    }

    #[test]
    fn every_cell_has_twenty_distinct_peers() {
        for (cell, peers) in PEERS.iter().enumerate() {
            let mut sorted = peers.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), 20);
            assert!(!sorted.contains(&cell));
        }
    }

    #[test]
    fn parse_and_print_roundtrip() {
        let grid: Grid = PUZZLE.parse().unwrap();
        assert_eq!(grid.filled_count(), 30);
        assert_eq!(grid.get(0).map(Digit::get), Some(5));
        assert_eq!(grid.get(2), None);
        assert_eq!(grid.to_string(), PUZZLE);

        let pretty = format!("{grid:#}");
        assert_eq!(pretty.lines().count(), 11);
        assert_eq!(pretty.lines().next(), Some("5 3 . | . 7 . | . . ."));
        let reparsed: Grid = pretty.replace(['|', '-', '+'], "").parse().unwrap();
        assert_eq!(reparsed, grid);
    }

    #[test]
    fn parse_errors() {
        assert_eq!("123".parse::<Grid>(), Err(ParseGridError::WrongLength(3)));
        let bad = format!("x{}", &PUZZLE[1..]);
        assert_eq!(
            bad.parse::<Grid>(),
            Err(ParseGridError::InvalidChar { ch: 'x', cell: 0 })
        );
        assert_eq!(
            format!("{PUZZLE}1").parse::<Grid>(),
            Err(ParseGridError::WrongLength(82))
        );
    }

    #[test]
    fn conflicts_flag_both_cells() {
        let mut grid = Grid::empty();
        let five = Digit::new(5);
        grid.set(cell_at(0, 0), five);
        grid.set(cell_at(0, 8), five);
        grid.set(cell_at(4, 4), five);
        let conflicts = grid.conflicts();
        assert!(conflicts[cell_at(0, 0)]);
        assert!(conflicts[cell_at(0, 8)]);
        assert!(!conflicts[cell_at(4, 4)]);
        assert_eq!(conflicts.iter().filter(|&&c| c).count(), 2);
        assert!(!grid.is_consistent());
    }

    #[test]
    fn candidates_exclude_peer_digits() {
        let grid: Grid = PUZZLE.parse().unwrap();
        // r1c3: row has 5,3,7; column has 8; box has 5,3,6,9,8.
        let cands: Vec<u8> = grid.candidates(2).iter().map(Digit::get).collect();
        assert_eq!(cands, [1, 2, 4]);
        assert!(grid.candidates(0).is_empty());
    }

    #[test]
    fn serde_uses_compact_string() {
        let grid: Grid = PUZZLE.parse().unwrap();
        let json = serde_json::to_string(&grid).unwrap();
        assert_eq!(json, format!("\"{PUZZLE}\""));
        assert_eq!(serde_json::from_str::<Grid>(&json).unwrap(), grid);
        assert!(serde_json::from_str::<Grid>("\"12\"").is_err());
    }
}
