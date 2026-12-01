//! A game in progress: moves, pencil marks, undo, timer and win detection.
//!
//! UI concerns (selected cell, input mode) deliberately live outside this type.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::digit::{Digit, DigitSet};
use crate::generator::Puzzle;
use crate::grader::{LogicSolver, StepKind, Technique};
use crate::grid::{CELLS, CellIdx, Grid, House, PEERS, box_of, col_of, row_of};

/// Pencil marks for every cell.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Notes([DigitSet; CELLS]);

impl Notes {
    /// No marks anywhere.
    #[must_use]
    pub const fn empty() -> Self {
        Self([DigitSet::EMPTY; CELLS])
    }

    /// Marks in `cell`.
    #[must_use]
    pub const fn get(&self, cell: CellIdx) -> DigitSet {
        self.0[cell]
    }

    fn get_mut(&mut self, cell: CellIdx) -> &mut DigitSet {
        &mut self.0[cell]
    }
}

impl Default for Notes {
    fn default() -> Self {
        Self::empty()
    }
}

impl fmt::Debug for Notes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.0.iter().enumerate().filter(|(_, s)| !s.is_empty()))
            .finish()
    }
}

/// Serialized as a sequence of 81 bitmasks (serde cannot derive arrays longer than 32).
impl Serialize for Notes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().map(|s| s.bits()))
    }
}

impl<'de> Deserialize<'de> for Notes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bits = Vec::<u16>::deserialize(deserializer)?;
        let len = bits.len();
        let mut notes = Self::empty();
        if len != CELLS {
            return Err(serde::de::Error::invalid_length(len, &"81 note masks"));
        }
        for (slot, b) in notes.0.iter_mut().zip(bits) {
            *slot = DigitSet::from_bits(b);
        }
        Ok(notes)
    }
}

/// Whether the game is still going.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Status {
    /// In progress.
    Playing,
    /// Every cell matches the solution.
    Won,
}

/// A reversible move, recorded for undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// A digit was placed or replaced (`new`), or removed by tapping it again (`None`).
    SetValue {
        /// Target cell.
        cell: CellIdx,
        /// Value before the move.
        old: Option<Digit>,
        /// Value after the move.
        new: Option<Digit>,
        /// Marks the cell itself had.
        old_notes: DigitSet,
        /// Peers whose mark for `new` was cleared automatically.
        cleared_peers: Vec<CellIdx>,
    },
    /// A pencil mark was toggled.
    ToggleNote {
        /// Target cell.
        cell: CellIdx,
        /// Toggled digit.
        digit: Digit,
    },
    /// A cell's value and marks were cleared.
    Erase {
        /// Target cell.
        cell: CellIdx,
        /// Value before erasing.
        old_value: Option<Digit>,
        /// Marks before erasing.
        old_notes: DigitSet,
    },
}

/// Why a move was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveError {
    /// The cell holds a given digit.
    Given,
    /// The puzzle is already solved.
    Finished,
    /// Pencil marks can only go into empty cells.
    CellFilled,
    /// The cell has neither a value nor marks.
    NothingToErase,
    /// The history is empty.
    NothingToUndo,
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Given => "the cell holds a given digit",
            Self::Finished => "the puzzle is already solved",
            Self::CellFilled => "the cell already holds a digit",
            Self::NothingToErase => "the cell is already empty",
            Self::NothingToUndo => "there is nothing to undo",
        })
    }
}

impl std::error::Error for MoveError {}

/// State of one game: the whole thing round-trips through serde for saving.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    puzzle: Puzzle,
    values: Grid,
    notes: Notes,
    history: Vec<Action>,
    elapsed_secs: u32,
    mistakes: u32,
    status: Status,
    /// Added after 1.0; `default` keeps older saves loadable.
    #[serde(default)]
    hints_used: u32,
}

/// What a hint points at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hint {
    /// A placed digit contradicts the solution; applying the hint erases it.
    Mistake {
        /// The wrong cell.
        cell: CellIdx,
    },
    /// The next digit logic can place.
    Place {
        /// Target cell.
        cell: CellIdx,
        /// Digit to place.
        digit: Digit,
        /// Hardest technique needed to reach this placement (any eliminations
        /// it took to get there included).
        technique: Technique,
        /// Cells that justify the placement (a house for a hidden single,
        /// the cell itself for a naked single).
        pattern: Vec<CellIdx>,
    },
    /// Logic is stuck (Expert puzzles): reveal a digit from the solution.
    Reveal {
        /// Target cell: the empty cell with the fewest candidates.
        cell: CellIdx,
        /// Its solution digit.
        digit: Digit,
    },
}

impl Hint {
    /// The cell the hint is about.
    #[must_use]
    pub fn cell(&self) -> CellIdx {
        match *self {
            Hint::Mistake { cell } | Hint::Place { cell, .. } | Hint::Reveal { cell, .. } => cell,
        }
    }
}

impl Game {
    /// Starts a fresh game on `puzzle`.
    #[must_use]
    pub fn new(puzzle: Puzzle) -> Self {
        Self {
            values: puzzle.givens,
            puzzle,
            notes: Notes::empty(),
            history: Vec::new(),
            elapsed_secs: 0,
            mistakes: 0,
            status: Status::Playing,
            hints_used: 0,
        }
    }

    /// Wipes every move and starts the same puzzle over: values back to the
    /// givens, no marks, no history, clock, mistakes and hints at zero.
    pub fn restart(&mut self) {
        *self = Self::new(self.puzzle.clone());
    }

    /// The puzzle being played.
    #[must_use]
    pub const fn puzzle(&self) -> &Puzzle {
        &self.puzzle
    }

    /// Current digits, givens included.
    #[must_use]
    pub const fn values(&self) -> &Grid {
        &self.values
    }

    /// Current pencil marks.
    #[must_use]
    pub const fn notes(&self) -> &Notes {
        &self.notes
    }

    /// Seconds played so far.
    #[must_use]
    pub const fn elapsed_secs(&self) -> u32 {
        self.elapsed_secs
    }

    /// Digits placed that differ from the solution (never decreases).
    #[must_use]
    pub const fn mistakes(&self) -> u32 {
        self.mistakes
    }

    /// Whether the game is in progress or won.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.status
    }

    /// Whether every cell matches the solution.
    #[must_use]
    pub fn is_won(&self) -> bool {
        self.status == Status::Won
    }

    /// Whether every cell of `house` holds its solution digit.
    #[must_use]
    pub fn is_house_solved(&self, house: House) -> bool {
        house.cells().iter().all(|&c| {
            self.values.get(c).is_some() && self.values.get(c) == self.puzzle.solution.get(c)
        })
    }

    /// Houses through `cell` that are fully and correctly filled.
    #[must_use]
    pub fn solved_houses_at(&self, cell: CellIdx) -> Vec<House> {
        [
            House::Row(row_of(cell)),
            House::Col(col_of(cell)),
            House::Box(box_of(cell)),
        ]
        .into_iter()
        .filter(|&h| self.is_house_solved(h))
        .collect()
    }

    /// Whether `cell` holds a digit that differs from the solution.
    #[must_use]
    pub fn is_wrong(&self, cell: CellIdx) -> bool {
        self.values.get(cell).is_some() && self.values.get(cell) != self.puzzle.solution.get(cell)
    }

    /// Hints applied so far.
    #[must_use]
    pub const fn hints_used(&self) -> u32 {
        self.hints_used
    }

    /// The most useful hint for the current board, `None` once the game is won.
    ///
    /// A wrong digit comes first (fixing it is the way out of a dead end).
    /// Otherwise the logical solver runs from the current digits, ignoring the
    /// player's own marks, until it can place a digit.
    #[must_use]
    pub fn hint(&self) -> Option<Hint> {
        if self.is_won() {
            return None;
        }
        if let Some(cell) = (0..CELLS).find(|&c| self.is_wrong(c)) {
            return Some(Hint::Mistake { cell });
        }
        let mut logic = LogicSolver::new(&self.values);
        let mut hardest: Option<Technique> = None;
        while let Some(step) = logic.next_step() {
            hardest = hardest.max(Some(step.technique));
            if let StepKind::Place { cell, digit } = step.kind {
                return Some(Hint::Place {
                    cell,
                    digit,
                    technique: hardest.unwrap_or(step.technique),
                    pattern: step.pattern,
                });
            }
            logic.apply(&step);
        }
        // Stuck: reveal the most constrained empty cell.
        let cell = (0..CELLS)
            .filter(|&c| self.values.get(c).is_none())
            .min_by_key(|&c| logic.candidates(c).len())?;
        let digit = self.puzzle.solution.get(cell)?;
        Some(Hint::Reveal { cell, digit })
    }

    /// Carries out `hint` as an ordinary, undoable move and counts it.
    ///
    /// # Errors
    ///
    /// Whatever the underlying move returns (e.g. [`MoveError::Finished`]).
    pub fn apply_hint(&mut self, hint: &Hint) -> Result<(), MoveError> {
        match *hint {
            Hint::Mistake { cell } => self.erase(cell)?,
            Hint::Place { cell, digit, .. } | Hint::Reveal { cell, digit } => {
                if self.values.get(cell) != Some(digit) {
                    self.set_value(cell, digit)?;
                }
            }
        }
        self.hints_used += 1;
        Ok(())
    }

    /// Whether `cell` holds a given digit.
    #[must_use]
    pub fn is_given(&self, cell: CellIdx) -> bool {
        self.puzzle.givens.get(cell).is_some()
    }

    /// How many more times `digit` has to be placed (0 once it appears nine times).
    #[must_use]
    pub fn remaining(&self, digit: Digit) -> u8 {
        let placed = self
            .values
            .cells()
            .iter()
            .filter(|&&v| v == Some(digit))
            .count();
        9u8.saturating_sub(placed as u8)
    }

    /// Whether there is a move to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// Adds play time; ignored once the game is won.
    pub fn add_elapsed(&mut self, secs: u32) {
        if self.status == Status::Playing {
            self.elapsed_secs = self.elapsed_secs.saturating_add(secs);
        }
    }

    /// Places `digit` into `cell`, or clears the cell if it already holds `digit`.
    ///
    /// Placing a digit clears the cell's own marks and removes `digit` from the
    /// marks of every peer. A digit that differs from the solution counts as a mistake.
    ///
    /// # Errors
    ///
    /// [`MoveError::Given`] for a given cell, [`MoveError::Finished`] after the win.
    pub fn set_value(&mut self, cell: CellIdx, digit: Digit) -> Result<(), MoveError> {
        self.check_editable(cell)?;
        let old = self.values.get(cell);
        let new = if old == Some(digit) {
            None
        } else {
            Some(digit)
        };
        let old_notes = self.notes.get(cell);

        let mut cleared_peers = Vec::new();
        if let Some(d) = new {
            for &peer in &PEERS[cell] {
                if self.notes.get_mut(peer).remove(d) {
                    cleared_peers.push(peer);
                }
            }
            if self.puzzle.solution.get(cell) != new {
                self.mistakes += 1;
            }
        }
        self.values.set(cell, new);
        *self.notes.get_mut(cell) = DigitSet::EMPTY;
        self.history.push(Action::SetValue {
            cell,
            old,
            new,
            old_notes,
            cleared_peers,
        });
        self.update_status();
        Ok(())
    }

    /// Toggles the pencil mark `digit` in an empty `cell`.
    ///
    /// # Errors
    ///
    /// [`MoveError::Given`], [`MoveError::Finished`], or [`MoveError::CellFilled`]
    /// when the cell holds a digit.
    pub fn toggle_note(&mut self, cell: CellIdx, digit: Digit) -> Result<(), MoveError> {
        self.check_editable(cell)?;
        if self.values.get(cell).is_some() {
            return Err(MoveError::CellFilled);
        }
        self.notes.get_mut(cell).toggle(digit);
        self.history.push(Action::ToggleNote { cell, digit });
        Ok(())
    }

    /// Clears the value and marks of `cell`.
    ///
    /// # Errors
    ///
    /// [`MoveError::Given`], [`MoveError::Finished`], or
    /// [`MoveError::NothingToErase`] when the cell is already blank.
    pub fn erase(&mut self, cell: CellIdx) -> Result<(), MoveError> {
        self.check_editable(cell)?;
        let old_value = self.values.get(cell);
        let old_notes = self.notes.get(cell);
        if old_value.is_none() && old_notes.is_empty() {
            return Err(MoveError::NothingToErase);
        }
        self.values.set(cell, None);
        *self.notes.get_mut(cell) = DigitSet::EMPTY;
        self.history.push(Action::Erase {
            cell,
            old_value,
            old_notes,
        });
        Ok(())
    }

    /// Reverts the last move and returns the cell it touched.
    ///
    /// Undoing the winning move resumes play. The mistake counter is not rolled back.
    ///
    /// # Errors
    ///
    /// [`MoveError::NothingToUndo`] when no moves were made.
    pub fn undo(&mut self) -> Result<CellIdx, MoveError> {
        let action = self.history.pop().ok_or(MoveError::NothingToUndo)?;
        let cell = match action {
            Action::SetValue {
                cell,
                old,
                new,
                old_notes,
                cleared_peers,
            } => {
                self.values.set(cell, old);
                *self.notes.get_mut(cell) = old_notes;
                if let Some(d) = new {
                    for peer in cleared_peers {
                        self.notes.get_mut(peer).insert(d);
                    }
                }
                cell
            }
            Action::ToggleNote { cell, digit } => {
                self.notes.get_mut(cell).toggle(digit);
                cell
            }
            Action::Erase {
                cell,
                old_value,
                old_notes,
            } => {
                self.values.set(cell, old_value);
                *self.notes.get_mut(cell) = old_notes;
                cell
            }
        };
        self.update_status();
        Ok(cell)
    }

    fn check_editable(&self, cell: CellIdx) -> Result<(), MoveError> {
        if self.is_given(cell) {
            Err(MoveError::Given)
        } else if self.status == Status::Won {
            Err(MoveError::Finished)
        } else {
            Ok(())
        }
    }

    fn update_status(&mut self) {
        self.status = if self.values == self.puzzle.solution {
            Status::Won
        } else {
            Status::Playing
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grader::Difficulty;

    const GIVENS: &str =
        "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    const SOLUTION: &str =
        "534678912672195348198342567859761423426853791713924856961537284287419635345286179";

    fn game() -> Game {
        Game::new(Puzzle {
            givens: GIVENS.parse().unwrap(),
            solution: SOLUTION.parse().unwrap(),
            difficulty: Difficulty::Easy,
            seed: 0,
        })
    }

    fn d(n: u8) -> Digit {
        Digit::new(n).unwrap()
    }

    #[test]
    fn givens_are_locked() {
        let mut g = game();
        assert!(g.is_given(0));
        assert_eq!(g.set_value(0, d(1)), Err(MoveError::Given));
        assert_eq!(g.erase(0), Err(MoveError::Given));
        assert_eq!(g.toggle_note(0, d(1)), Err(MoveError::Given));
        assert!(!g.can_undo());
    }

    #[test]
    fn same_digit_twice_clears_the_cell() {
        let mut g = game();
        g.set_value(2, d(4)).unwrap();
        assert_eq!(g.values().get(2), Some(d(4)));
        g.set_value(2, d(4)).unwrap();
        assert_eq!(g.values().get(2), None);
    }

    #[test]
    fn placing_clears_marks_in_cell_and_peers() {
        let mut g = game();
        g.toggle_note(2, d(4)).unwrap();
        g.toggle_note(2, d(1)).unwrap();
        g.toggle_note(3, d(4)).unwrap(); // same row
        g.toggle_note(70, d(4)).unwrap(); // r8c8, not a peer
        g.set_value(2, d(4)).unwrap();
        assert!(g.notes().get(2).is_empty());
        assert!(!g.notes().get(3).contains(d(4)));
        assert!(g.notes().get(70).contains(d(4)));

        g.undo().unwrap();
        assert_eq!(g.notes().get(2).len(), 2);
        assert!(g.notes().get(3).contains(d(4)));
    }

    #[test]
    fn notes_need_an_empty_cell() {
        let mut g = game();
        g.set_value(2, d(4)).unwrap();
        assert_eq!(g.toggle_note(2, d(1)), Err(MoveError::CellFilled));
    }

    #[test]
    fn erase_and_undo() {
        let mut g = game();
        assert_eq!(g.erase(2), Err(MoveError::NothingToErase));
        g.set_value(2, d(9)).unwrap();
        g.erase(2).unwrap();
        assert_eq!(g.values().get(2), None);
        assert_eq!(g.undo(), Ok(2));
        assert_eq!(g.values().get(2), Some(d(9)));
        g.undo().unwrap();
        assert_eq!(g.undo(), Err(MoveError::NothingToUndo));
    }

    #[test]
    fn mistakes_and_remaining() {
        let mut g = game();
        let before = g.remaining(d(5));
        g.set_value(2, d(5)).unwrap(); // solution is 4
        assert_eq!(g.mistakes(), 1);
        assert_eq!(g.remaining(d(5)), before - 1);
        g.set_value(2, d(4)).unwrap();
        assert_eq!(g.mistakes(), 1);
    }

    #[test]
    fn solved_houses() {
        let mut g = game();
        // Row 1 (r1) needs 4, 6, 8, 9, 1, 2 at cells 2, 3, 5, 6, 7, 8.
        for (cell, n) in [(2, 4), (3, 6), (5, 8), (6, 9), (7, 1)] {
            g.set_value(cell, d(n)).unwrap();
            assert!(!g.is_house_solved(House::Row(0)));
        }
        g.set_value(8, d(2)).unwrap();
        assert_eq!(g.solved_houses_at(8), vec![House::Row(0)]);
        // A wrong digit never completes a house.
        g.set_value(8, d(3)).unwrap();
        assert_eq!(g.solved_houses_at(8), Vec::new());
    }

    #[test]
    fn play_to_the_end_and_back() {
        let mut g = game();
        let start = g.clone();
        let empty: Vec<_> = (0..CELLS).filter(|&c| !g.is_given(c)).collect();
        for &cell in &empty {
            assert!(!g.is_won());
            g.set_value(cell, g.puzzle().solution.get(cell).unwrap())
                .unwrap();
        }
        assert!(g.is_won());
        assert!(Digit::ALL.iter().all(|&digit| g.remaining(digit) == 0));
        assert_eq!(g.set_value(empty[0], d(1)), Err(MoveError::Finished));

        g.add_elapsed(5);
        assert_eq!(g.elapsed_secs(), 0, "timer stops after the win");

        for _ in &empty {
            g.undo().unwrap();
        }
        assert_eq!(g, start);
    }

    #[test]
    fn wrong_digits_are_flagged() {
        let mut g = game();
        g.set_value(2, d(5)).unwrap(); // solution is 4
        assert!(g.is_wrong(2));
        g.set_value(3, d(6)).unwrap(); // correct
        assert!(!g.is_wrong(3));
        assert!(!g.is_wrong(0), "givens are never wrong");
        assert!(!g.is_wrong(5), "empty cells are not wrong");
    }

    #[test]
    fn hint_points_at_a_mistake_first() {
        let mut g = game();
        g.set_value(2, d(5)).unwrap();
        let hint = g.hint().unwrap();
        assert_eq!(hint, Hint::Mistake { cell: 2 });
        g.apply_hint(&hint).unwrap();
        assert_eq!(g.values().get(2), None);
        assert_eq!(g.hints_used(), 1);
    }

    #[test]
    fn hint_places_a_correct_digit() {
        let mut g = game();
        let Some(hint @ Hint::Place { cell, digit, .. }) = g.hint() else {
            panic!("an easy puzzle always has a logical placement");
        };
        assert_eq!(g.puzzle().solution.get(cell), Some(digit));
        g.apply_hint(&hint).unwrap();
        assert_eq!(g.values().get(cell), Some(digit));
        assert!(g.can_undo(), "a hint is an ordinary undoable move");
    }

    #[test]
    fn hints_reveal_when_logic_is_stuck() {
        // Arto Inkala's puzzle needs more than the implemented techniques.
        let givens: Grid =
            "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4.."
                .parse()
                .unwrap();
        let mut g = Game::new(Puzzle {
            givens,
            solution: crate::solver::solve(&givens).unwrap(),
            difficulty: Difficulty::Expert,
            seed: 0,
        });
        let mut revealed = false;
        while let Some(hint) = g.hint() {
            revealed |= matches!(hint, Hint::Reveal { .. });
            assert!(!matches!(hint, Hint::Mistake { .. }));
            g.apply_hint(&hint).unwrap();
        }
        assert!(g.is_won());
        assert!(revealed);
    }

    #[test]
    fn restart_wipes_progress_but_keeps_the_puzzle() {
        let mut g = game();
        g.set_value(2, d(5)).unwrap();
        g.toggle_note(3, d(1)).unwrap();
        g.add_elapsed(30);
        g.apply_hint(&g.hint().unwrap()).unwrap();
        g.restart();
        assert_eq!(g, game());
    }

    #[test]
    fn saves_without_hint_counter_still_load() {
        let mut json: serde_json::Value = serde_json::to_value(game()).unwrap();
        json.as_object_mut().unwrap().remove("hints_used");
        let back: Game = serde_json::from_value(json).unwrap();
        assert_eq!(back.hints_used(), 0);
    }

    #[test]
    fn serde_roundtrip() {
        let mut g = game();
        g.toggle_note(2, d(1)).unwrap();
        g.set_value(3, d(6)).unwrap();
        g.add_elapsed(42);
        let json = serde_json::to_string(&g).unwrap();
        let back: Game = serde_json::from_str(&json).unwrap();
        assert_eq!(back, g);
    }

    #[test]
    fn notes_reject_wrong_length() {
        assert!(serde_json::from_str::<Notes>("[1,2,3]").is_err());
    }
}
