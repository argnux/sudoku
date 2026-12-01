//! Human-style logical solver: finds steps by named techniques and grades difficulty.
//!
//! Techniques are tried from easiest to hardest, so the first step found is the
//! one a person would most likely spot next. A puzzle's difficulty is set by the
//! hardest technique a logical solve needs.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::digit::{Digit, DigitSet};
use crate::grid::{CELLS, CellIdx, Grid, House, PEERS, box_of, col_of, row_of};

/// Puzzle difficulty, from the hardest technique needed to solve it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Difficulty {
    /// Singles only.
    Easy,
    /// Locked candidates and pairs.
    Medium,
    /// Triples, X-Wing, Y-Wing and Swordfish.
    Hard,
    /// Needs more than the implemented techniques.
    Expert,
}

impl Difficulty {
    /// All levels, easiest first.
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Expert,
    ];
}

/// A solving technique, ordered from easiest to hardest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Technique {
    /// A cell with a single candidate.
    NakedSingle,
    /// A digit that fits only one cell of a house.
    HiddenSingle,
    /// A digit confined to one line inside a box is removed from the rest of that line.
    Pointing,
    /// A digit confined to one box inside a line is removed from the rest of that box.
    BoxLineReduction,
    /// Two cells of a house sharing the same two candidates.
    NakedPair,
    /// Two digits confined to the same two cells of a house.
    HiddenPair,
    /// Three cells of a house whose candidates span three digits.
    NakedTriple,
    /// Three digits confined to the same three cells of a house.
    HiddenTriple,
    /// A digit forming a rectangle over two rows and two columns.
    XWing,
    /// A bivalue pivot and two pincers that rule out a shared digit.
    YWing,
    /// X-Wing over three rows and three columns.
    Swordfish,
}

impl Technique {
    /// The difficulty a puzzle gets when it needs this technique.
    #[must_use]
    pub const fn difficulty(self) -> Difficulty {
        match self {
            Self::NakedSingle | Self::HiddenSingle => Difficulty::Easy,
            Self::Pointing | Self::BoxLineReduction | Self::NakedPair | Self::HiddenPair => {
                Difficulty::Medium
            }
            Self::NakedTriple
            | Self::HiddenTriple
            | Self::XWing
            | Self::YWing
            | Self::Swordfish => Difficulty::Hard,
        }
    }
}

impl fmt::Display for Technique {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NakedSingle => "Naked Single",
            Self::HiddenSingle => "Hidden Single",
            Self::Pointing => "Pointing",
            Self::BoxLineReduction => "Box/Line Reduction",
            Self::NakedPair => "Naked Pair",
            Self::HiddenPair => "Hidden Pair",
            Self::NakedTriple => "Naked Triple",
            Self::HiddenTriple => "Hidden Triple",
            Self::XWing => "X-Wing",
            Self::YWing => "Y-Wing",
            Self::Swordfish => "Swordfish",
        })
    }
}

/// What a step does to the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepKind {
    /// Put `digit` into `cell`.
    Place {
        /// Target cell.
        cell: CellIdx,
        /// Digit to place.
        digit: Digit,
    },
    /// Remove candidates: each pair is a cell and a digit it can no longer hold.
    Eliminate(Vec<(CellIdx, Digit)>),
}

/// One logical deduction, with the cells that justify it (for hints).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Technique used.
    pub technique: Technique,
    /// Effect on the board.
    pub kind: StepKind,
    /// Cells forming the pattern that justifies the step.
    pub pattern: Vec<CellIdx>,
}

/// Outcome of a full logical solve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicResult {
    /// Hardest technique used, `None` if the grid needed no steps.
    pub hardest: Option<Technique>,
    /// Whether logic alone filled the board.
    pub solved: bool,
}

/// A board plus pencil-mark candidates, advanced step by step.
#[derive(Clone, Debug)]
pub struct LogicSolver {
    grid: Grid,
    cands: [DigitSet; CELLS],
}

impl LogicSolver {
    /// Starts from `grid` with every candidate allowed by the placed digits.
    #[must_use]
    pub fn new(grid: &Grid) -> Self {
        let mut cands = [DigitSet::EMPTY; CELLS];
        for (cell, c) in cands.iter_mut().enumerate() {
            *c = grid.candidates(cell);
        }
        Self { grid: *grid, cands }
    }

    /// The current board.
    #[must_use]
    pub const fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Current candidates of `cell` (empty for filled cells).
    #[must_use]
    pub const fn candidates(&self, cell: CellIdx) -> DigitSet {
        self.cands[cell]
    }

    /// The easiest available step, or `None` if no technique applies.
    #[must_use]
    pub fn next_step(&self) -> Option<Step> {
        self.naked_single()
            .or_else(|| self.hidden_single())
            .or_else(|| self.pointing())
            .or_else(|| self.box_line_reduction())
            .or_else(|| self.naked_subset(2))
            .or_else(|| self.hidden_subset(2))
            .or_else(|| self.naked_subset(3))
            .or_else(|| self.hidden_subset(3))
            .or_else(|| self.fish(2))
            .or_else(|| self.y_wing())
            .or_else(|| self.fish(3))
    }

    /// Applies a step found by [`next_step`](Self::next_step).
    pub fn apply(&mut self, step: &Step) {
        match &step.kind {
            StepKind::Place { cell, digit } => self.place(*cell, *digit),
            StepKind::Eliminate(list) => {
                for &(cell, digit) in list {
                    self.cands[cell].remove(digit);
                }
            }
        }
    }

    /// Applies steps until the board is full or no technique applies.
    pub fn solve(&mut self) -> LogicResult {
        let mut hardest = None;
        while !self.grid.is_full() {
            let Some(step) = self.next_step() else {
                return LogicResult {
                    hardest,
                    solved: false,
                };
            };
            hardest = hardest.max(Some(step.technique));
            self.apply(&step);
        }
        LogicResult {
            hardest,
            solved: true,
        }
    }

    fn place(&mut self, cell: CellIdx, digit: Digit) {
        self.grid.set(cell, Some(digit));
        self.cands[cell] = DigitSet::EMPTY;
        for &peer in &PEERS[cell] {
            self.cands[peer].remove(digit);
        }
    }

    /// Empty cells of `house` that still have `digit` as a candidate.
    fn cells_with(&self, house: House, digit: Digit) -> impl Iterator<Item = CellIdx> + '_ {
        house
            .cells()
            .iter()
            .copied()
            .filter(move |&c| self.cands[c].contains(digit))
    }

    /// Candidates of `digit` to remove from `targets`, skipping `keep`.
    fn eliminations(
        &self,
        targets: &[CellIdx],
        keep: &[CellIdx],
        digits: DigitSet,
    ) -> Vec<(CellIdx, Digit)> {
        targets
            .iter()
            .filter(|c| !keep.contains(c))
            .flat_map(|&c| (self.cands[c] & digits).iter().map(move |d| (c, d)))
            .collect()
    }

    fn naked_single(&self) -> Option<Step> {
        (0..CELLS).find_map(|cell| {
            let digit = self.cands[cell].single_digit()?;
            Some(Step {
                technique: Technique::NakedSingle,
                kind: StepKind::Place { cell, digit },
                pattern: vec![cell],
            })
        })
    }

    fn hidden_single(&self) -> Option<Step> {
        // Boxes first: that is where people look for hidden singles.
        let houses = House::ALL[18..].iter().chain(&House::ALL[..18]);
        for &house in houses {
            for digit in Digit::ALL {
                let mut cells = self.cells_with(house, digit);
                if let (Some(cell), None) = (cells.next(), cells.next()) {
                    return Some(Step {
                        technique: Technique::HiddenSingle,
                        kind: StepKind::Place { cell, digit },
                        pattern: house.cells().to_vec(),
                    });
                }
            }
        }
        None
    }

    /// Box → line: a digit's candidates in a box all lie on one row or column.
    fn pointing(&self) -> Option<Step> {
        for b in 0..9 {
            for digit in Digit::ALL {
                let cells: Vec<_> = self.cells_with(House::Box(b), digit).collect();
                let Some(&first) = cells.first() else {
                    continue;
                };
                let line = if cells.iter().all(|&c| row_of(c) == row_of(first)) {
                    House::Row(row_of(first))
                } else if cells.iter().all(|&c| col_of(c) == col_of(first)) {
                    House::Col(col_of(first))
                } else {
                    continue;
                };
                let elim = self.eliminations(line.cells(), &cells, DigitSet::single(digit));
                if !elim.is_empty() {
                    return Some(Step {
                        technique: Technique::Pointing,
                        kind: StepKind::Eliminate(elim),
                        pattern: cells,
                    });
                }
            }
        }
        None
    }

    /// Line → box: a digit's candidates in a row or column all lie in one box.
    fn box_line_reduction(&self) -> Option<Step> {
        for &line in &House::ALL[..18] {
            for digit in Digit::ALL {
                let cells: Vec<_> = self.cells_with(line, digit).collect();
                let Some(&first) = cells.first() else {
                    continue;
                };
                if !cells.iter().all(|&c| box_of(c) == box_of(first)) {
                    continue;
                }
                let boxed = House::Box(box_of(first));
                let elim = self.eliminations(boxed.cells(), &cells, DigitSet::single(digit));
                if !elim.is_empty() {
                    return Some(Step {
                        technique: Technique::BoxLineReduction,
                        kind: StepKind::Eliminate(elim),
                        pattern: cells,
                    });
                }
            }
        }
        None
    }

    /// `size` cells of a house whose candidates together are exactly `size` digits.
    fn naked_subset(&self, size: usize) -> Option<Step> {
        let technique = if size == 2 {
            Technique::NakedPair
        } else {
            Technique::NakedTriple
        };
        for house in House::ALL {
            let open: Vec<CellIdx> = house
                .cells()
                .iter()
                .copied()
                .filter(|&c| (2..=size as u32).contains(&self.cands[c].len()))
                .collect();
            for combo in combinations(open.len(), size) {
                let cells: Vec<CellIdx> = combo.iter().map(|&i| open[i]).collect();
                let union = cells
                    .iter()
                    .fold(DigitSet::EMPTY, |acc, &c| acc | self.cands[c]);
                if union.len() as usize != size {
                    continue;
                }
                let elim = self.eliminations(house.cells(), &cells, union);
                if !elim.is_empty() {
                    return Some(Step {
                        technique,
                        kind: StepKind::Eliminate(elim),
                        pattern: cells,
                    });
                }
            }
        }
        None
    }

    /// `size` digits of a house confined to exactly `size` cells.
    fn hidden_subset(&self, size: usize) -> Option<Step> {
        let technique = if size == 2 {
            Technique::HiddenPair
        } else {
            Technique::HiddenTriple
        };
        for house in House::ALL {
            // Digits still open in this house, with the cells that can take them.
            let open: Vec<(Digit, Vec<CellIdx>)> = Digit::ALL
                .into_iter()
                .map(|d| (d, self.cells_with(house, d).collect::<Vec<_>>()))
                .filter(|(_, cells)| (2..=size).contains(&cells.len()))
                .collect();
            for combo in combinations(open.len(), size) {
                let mut cells: Vec<CellIdx> = combo
                    .iter()
                    .flat_map(|&i| open[i].1.iter().copied())
                    .collect();
                cells.sort_unstable();
                cells.dedup();
                if cells.len() != size {
                    continue;
                }
                let digits: DigitSet = combo.iter().map(|&i| open[i].0).collect();
                let elim: Vec<_> = cells
                    .iter()
                    .flat_map(|&c| (self.cands[c] - digits).iter().map(move |d| (c, d)))
                    .collect();
                if !elim.is_empty() {
                    return Some(Step {
                        technique,
                        kind: StepKind::Eliminate(elim),
                        pattern: cells,
                    });
                }
            }
        }
        None
    }

    /// Basic fish: `size` rows (columns) in which a digit fits only within the
    /// same `size` columns (rows). Size 2 is X-Wing, size 3 is Swordfish.
    fn fish(&self, size: usize) -> Option<Step> {
        let technique = if size == 2 {
            Technique::XWing
        } else {
            Technique::Swordfish
        };
        for digit in Digit::ALL {
            for (base, cover) in [(0, 9), (9, 0)] {
                // Base lines whose candidate cells span 2..=size cover lines.
                let mut lines: Vec<(Vec<CellIdx>, u16)> = Vec::new();
                for i in 0..9 {
                    let cells: Vec<_> = self.cells_with(House::ALL[base + i], digit).collect();
                    if (2..=size).contains(&cells.len()) {
                        let covers = cells.iter().fold(0u16, |m, &c| {
                            m | 1 << if base == 0 { col_of(c) } else { row_of(c) }
                        });
                        lines.push((cells, covers));
                    }
                }
                for combo in combinations(lines.len(), size) {
                    let covers = combo.iter().fold(0u16, |m, &i| m | lines[i].1);
                    if covers.count_ones() as usize != size {
                        continue;
                    }
                    let pattern: Vec<CellIdx> = combo
                        .iter()
                        .flat_map(|&i| lines[i].0.iter().copied())
                        .collect();
                    let elim: Vec<_> = (0..9)
                        .filter(|j| covers & 1 << j != 0)
                        .flat_map(|j| {
                            self.eliminations(
                                House::ALL[cover + j].cells(),
                                &pattern,
                                DigitSet::single(digit),
                            )
                        })
                        .collect();
                    if !elim.is_empty() {
                        return Some(Step {
                            technique,
                            kind: StepKind::Eliminate(elim),
                            pattern,
                        });
                    }
                }
            }
        }
        None
    }

    /// Y-Wing: a pivot `{a, b}` sees pincers `{a, c}` and `{b, c}`; whichever
    /// value the pivot takes, one pincer is `c`, so cells seeing both pincers
    /// cannot be `c`.
    fn y_wing(&self) -> Option<Step> {
        let bivalue = |c: CellIdx| self.cands[c].len() == 2;
        for pivot in (0..CELLS).filter(|&c| bivalue(c)) {
            let pv = self.cands[pivot];
            let wings: Vec<CellIdx> = PEERS[pivot]
                .iter()
                .copied()
                .filter(|&p| bivalue(p) && (self.cands[p] & pv).len() == 1)
                .collect();
            for (i, &x) in wings.iter().enumerate() {
                for &y in &wings[i + 1..] {
                    let (cx, cy) = (self.cands[x], self.cands[y]);
                    let shared = cx & cy;
                    // Pincers must share only `c`, and each must take a different pivot digit.
                    if shared.len() != 1 || !(shared & pv).is_empty() || cx | cy | pv != pv | shared
                    {
                        continue;
                    }
                    let Some(c) = shared.first() else { continue };
                    let elim: Vec<_> = PEERS[x]
                        .iter()
                        .copied()
                        .filter(|&t| t != y && PEERS[y].contains(&t) && self.cands[t].contains(c))
                        .map(|t| (t, c))
                        .collect();
                    if !elim.is_empty() {
                        return Some(Step {
                            technique: Technique::YWing,
                            kind: StepKind::Eliminate(elim),
                            pattern: vec![pivot, x, y],
                        });
                    }
                }
            }
        }
        None
    }
}

/// All `k`-element index combinations of `0..n`, in lexicographic order (`k` is 2 or 3).
fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    match k {
        2 => {
            for a in 0..n {
                for b in a + 1..n {
                    out.push(vec![a, b]);
                }
            }
        }
        3 => {
            for a in 0..n {
                for b in a + 1..n {
                    for c in b + 1..n {
                        out.push(vec![a, b, c]);
                    }
                }
            }
        }
        _ => unreachable!("only pairs and triples are used"),
    }
    out
}

/// The easiest next step for `grid`, from candidates computed from the placed digits.
#[must_use]
pub fn next_step(grid: &Grid) -> Option<Step> {
    LogicSolver::new(grid).next_step()
}

/// Grades a puzzle by the hardest technique a logical solve needs;
/// [`Difficulty::Expert`] when logic alone gets stuck.
#[must_use]
pub fn grade(grid: &Grid) -> Difficulty {
    let result = LogicSolver::new(grid).solve();
    if result.solved {
        result
            .hardest
            .map_or(Difficulty::Easy, Technique::difficulty)
    } else {
        Difficulty::Expert
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(n: u8) -> Digit {
        Digit::new(n).unwrap()
    }

    /// A solver with no placed digits and hand-set candidates in a few cells;
    /// every other empty cell keeps all nine candidates.
    fn with_cands(cells: &[(CellIdx, &[u8])]) -> LogicSolver {
        let mut s = LogicSolver::new(&Grid::empty());
        for &(cell, digits) in cells {
            s.cands[cell] = digits.iter().map(|&n| d(n)).collect();
        }
        s
    }

    #[test]
    fn naked_single() {
        let s = with_cands(&[(40, &[7])]);
        let step = s.next_step().unwrap();
        assert_eq!(step.technique, Technique::NakedSingle);
        assert_eq!(
            step.kind,
            StepKind::Place {
                cell: 40,
                digit: d(7)
            }
        );
    }

    #[test]
    fn hidden_single_in_box() {
        // Remove 4 from every cell of box 0 except r1c1.
        let mut s = LogicSolver::new(&Grid::empty());
        for &c in House::Box(0).cells().iter().skip(1) {
            s.cands[c].remove(d(4));
        }
        let step = s.hidden_single().unwrap();
        assert_eq!(
            step.kind,
            StepKind::Place {
                cell: 0,
                digit: d(4)
            }
        );
    }

    #[test]
    fn pointing_removes_from_line() {
        // In box 0, digit 5 only fits row 0.
        let mut s = LogicSolver::new(&Grid::empty());
        for &c in House::Box(0).cells() {
            if row_of(c) != 0 {
                s.cands[c].remove(d(5));
            }
        }
        let step = s.pointing().unwrap();
        assert_eq!(step.technique, Technique::Pointing);
        let StepKind::Eliminate(elim) = step.kind else {
            panic!("expected eliminations");
        };
        assert_eq!(elim.len(), 6);
        assert!(
            elim.iter()
                .all(|&(c, digit)| row_of(c) == 0 && c >= 3 && digit == d(5))
        );
    }

    #[test]
    fn box_line_reduction_removes_from_box() {
        // In row 0, digit 2 only fits box 0; nowhere else is 2 restricted.
        let mut s = LogicSolver::new(&Grid::empty());
        for cands in &mut s.cands[3..9] {
            cands.remove(d(2));
        }
        assert!(s.pointing().is_none());
        let step = s.box_line_reduction().unwrap();
        let StepKind::Eliminate(elim) = step.kind else {
            panic!("expected eliminations");
        };
        assert_eq!(elim.len(), 6);
        assert!(elim.iter().all(|&(c, _)| box_of(c) == 0 && row_of(c) != 0));
    }

    #[test]
    fn naked_pair() {
        let s = with_cands(&[(0, &[1, 2]), (1, &[1, 2])]);
        let step = s.naked_subset(2).unwrap();
        assert_eq!(step.technique, Technique::NakedPair);
        assert_eq!(step.pattern, vec![0, 1]);
        let StepKind::Eliminate(elim) = step.kind else {
            panic!("expected eliminations");
        };
        // 1 and 2 leave the other 7 cells of row 0 (the box is handled the same way).
        assert!(elim.contains(&(8, d(1))) && elim.contains(&(8, d(2))));
        assert!(!elim.iter().any(|&(c, _)| c == 0 || c == 1));
    }

    #[test]
    fn hidden_pair() {
        // In row 0, digits 8 and 9 fit only r1c4 and r1c6.
        let mut s = LogicSolver::new(&Grid::empty());
        for (c, cands) in s.cands[..9].iter_mut().enumerate() {
            if c != 3 && c != 5 {
                cands.remove(d(8));
                cands.remove(d(9));
            }
        }
        let step = s.hidden_subset(2).unwrap();
        assert_eq!(step.technique, Technique::HiddenPair);
        assert_eq!(step.pattern, vec![3, 5]);
        let StepKind::Eliminate(elim) = step.kind else {
            panic!("expected eliminations");
        };
        assert_eq!(elim.len(), 14);
    }

    #[test]
    fn naked_triple() {
        let s = with_cands(&[(0, &[1, 2]), (1, &[2, 3]), (2, &[1, 3])]);
        let step = s.naked_subset(3).unwrap();
        assert_eq!(step.technique, Technique::NakedTriple);
        assert_eq!(step.pattern, vec![0, 1, 2]);
    }

    #[test]
    fn x_wing_on_rows() {
        // Digit 6 fits only columns 1 and 7 in rows 0 and 4.
        let mut s = LogicSolver::new(&Grid::empty());
        for row in [0, 4] {
            for col in 0..9 {
                if col != 1 && col != 7 {
                    s.cands[row * 9 + col].remove(d(6));
                }
            }
        }
        let step = s.fish(2).unwrap();
        assert_eq!(step.technique, Technique::XWing);
        assert_eq!(step.pattern, vec![1, 7, 37, 43]);
        let StepKind::Eliminate(elim) = step.kind else {
            panic!("expected eliminations");
        };
        assert_eq!(elim.len(), 14);
        assert!(elim.iter().all(|&(c, _)| col_of(c) == 1 || col_of(c) == 7));
    }

    #[test]
    fn swordfish_on_rows() {
        // Digit 3 fits rows 0, 3 and 6 only within columns 0, 4 and 8.
        let mut s = LogicSolver::new(&Grid::empty());
        let keep = [(0, 0), (0, 4), (3, 4), (3, 8), (6, 0), (6, 8)];
        for row in [0, 3, 6] {
            for col in 0..9 {
                if !keep.contains(&(row, col)) {
                    s.cands[row * 9 + col].remove(d(3));
                }
            }
        }
        assert!(s.fish(2).is_none());
        let step = s.fish(3).unwrap();
        assert_eq!(step.technique, Technique::Swordfish);
        let StepKind::Eliminate(elim) = step.kind else {
            panic!("expected eliminations");
        };
        // 6 other rows × 3 columns.
        assert_eq!(elim.len(), 18);
        assert!(
            elim.iter()
                .all(|&(c, digit)| digit == d(3) && [0, 4, 8].contains(&col_of(c)))
        );
    }

    #[test]
    fn y_wing() {
        // Pivot r1c1 {1,2}; pincers r1c5 {1,3} (row) and r5c1 {2,3} (column).
        // r5c5 sees both pincers, so it cannot be 3.
        let s = with_cands(&[(0, &[1, 2]), (4, &[1, 3]), (36, &[2, 3])]);
        let step = s.y_wing().unwrap();
        assert_eq!(step.technique, Technique::YWing);
        assert_eq!(step.pattern, vec![0, 4, 36]);
        let StepKind::Eliminate(elim) = step.kind else {
            panic!("expected eliminations");
        };
        assert!(elim.contains(&(40, d(3))));
        assert!(elim.iter().all(|&(c, digit)| digit == d(3) && c != 0));
    }

    #[test]
    fn grades_reference_puzzles() {
        let easy: Grid =
            "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79"
                .parse()
                .unwrap();
        assert_eq!(grade(&easy), Difficulty::Easy);
        let inkala: Grid =
            "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4.."
                .parse()
                .unwrap();
        assert_eq!(grade(&inkala), Difficulty::Expert);
    }

    #[test]
    fn logical_solve_matches_backtracking() {
        let easy: Grid =
            "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79"
                .parse()
                .unwrap();
        let mut s = LogicSolver::new(&easy);
        let result = s.solve();
        assert!(result.solved);
        assert_eq!(Some(*s.grid()), crate::solver::solve(&easy));
    }

    #[test]
    fn combinations_count() {
        assert_eq!(combinations(5, 2).len(), 10);
        assert_eq!(combinations(5, 3).len(), 10);
        assert_eq!(combinations(1, 2), Vec::<Vec<usize>>::new());
    }
}
