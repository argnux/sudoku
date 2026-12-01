//! Fast backtracking solver used by the machine (generation, uniqueness checks).
//!
//! Keeps per-house occupancy bitmasks and always branches on the empty cell
//! with the fewest candidates (MRV heuristic).

use std::ops::ControlFlow;

use rand::Rng;
use rand::seq::SliceRandom;

use crate::digit::{Digit, DigitSet};
use crate::grid::{CELLS, CellIdx, Grid, box_of, col_of, row_of};

/// Solves `grid`, returning the first solution found.
///
/// Returns `None` if the givens already conflict or the puzzle has no solution.
#[must_use]
pub fn solve(grid: &Grid) -> Option<Grid> {
    let mut search = Search::new(grid)?;
    let mut found = None;
    let _ = search.run(&mut |s: &Search| {
        found = Some(s.grid);
        ControlFlow::Break(())
    });
    found
}

/// Counts solutions of `grid`, stopping as soon as `limit` is reached.
///
/// `count_solutions(g, 2) == 1` is the standard uniqueness check.
#[must_use]
pub fn count_solutions(grid: &Grid, limit: usize) -> usize {
    if limit == 0 {
        return 0;
    }
    let Some(mut search) = Search::new(grid) else {
        return 0;
    };
    let mut count = 0;
    let _ = search.run(&mut |_: &Search| {
        count += 1;
        if count >= limit {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    count
}

/// Whether `grid` has exactly one solution.
#[must_use]
pub fn has_unique_solution(grid: &Grid) -> bool {
    count_solutions(grid, 2) == 1
}

/// Solves `grid` trying candidates in random order, so that an empty grid
/// yields a uniformly shuffled complete board.
#[must_use]
pub fn solve_random<R: Rng + ?Sized>(grid: &Grid, rng: &mut R) -> Option<Grid> {
    let mut search = Search::new(grid)?;
    search.run_random(rng).then_some(search.grid)
}

#[derive(Clone)]
struct Search {
    grid: Grid,
    rows: [DigitSet; 9],
    cols: [DigitSet; 9],
    boxes: [DigitSet; 9],
}

impl Search {
    /// Builds the masks; `None` if a digit repeats in a house.
    fn new(grid: &Grid) -> Option<Self> {
        let mut s = Self {
            grid: Grid::empty(),
            rows: [DigitSet::EMPTY; 9],
            cols: [DigitSet::EMPTY; 9],
            boxes: [DigitSet::EMPTY; 9],
        };
        for (cell, value) in grid.cells().iter().enumerate() {
            if let Some(d) = *value {
                if !s.candidates(cell).contains(d) {
                    return None;
                }
                s.place(cell, d);
            }
        }
        Some(s)
    }

    fn candidates(&self, cell: CellIdx) -> DigitSet {
        !(self.rows[row_of(cell)] | self.cols[col_of(cell)] | self.boxes[box_of(cell)])
    }

    fn place(&mut self, cell: CellIdx, d: Digit) {
        self.grid.set(cell, Some(d));
        self.rows[row_of(cell)].insert(d);
        self.cols[col_of(cell)].insert(d);
        self.boxes[box_of(cell)].insert(d);
    }

    fn unplace(&mut self, cell: CellIdx, d: Digit) {
        self.grid.set(cell, None);
        self.rows[row_of(cell)].remove(d);
        self.cols[col_of(cell)].remove(d);
        self.boxes[box_of(cell)].remove(d);
    }

    /// The empty cell with the fewest candidates, or `None` when the board is full.
    fn most_constrained(&self) -> Option<(CellIdx, DigitSet)> {
        let mut best: Option<(CellIdx, DigitSet)> = None;
        for cell in 0..CELLS {
            if self.grid.get(cell).is_some() {
                continue;
            }
            let cands = self.candidates(cell);
            if best.is_none_or(|(_, b)| cands.len() < b.len()) {
                best = Some((cell, cands));
                if cands.len() <= 1 {
                    break;
                }
            }
        }
        best
    }

    fn run(&mut self, on_solution: &mut impl FnMut(&Search) -> ControlFlow<()>) -> ControlFlow<()> {
        let Some((cell, cands)) = self.most_constrained() else {
            return on_solution(self);
        };
        for d in cands {
            self.place(cell, d);
            let flow = self.run(on_solution);
            self.unplace(cell, d);
            flow?;
        }
        ControlFlow::Continue(())
    }

    /// Depth-first search with shuffled candidate order; stops at the first
    /// solution and leaves it in `self.grid`.
    fn run_random<R: Rng + ?Sized>(&mut self, rng: &mut R) -> bool {
        let Some((cell, cands)) = self.most_constrained() else {
            return true;
        };
        let mut order: Vec<Digit> = cands.iter().collect();
        order.shuffle(rng);
        for d in order {
            self.place(cell, d);
            if self.run_random(rng) {
                return true;
            }
            self.unplace(cell, d);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_pcg::Pcg64Mcg;

    #[test]
    fn empty_grid_has_many_solutions() {
        assert_eq!(count_solutions(&Grid::empty(), 2), 2);
        assert_eq!(count_solutions(&Grid::empty(), 0), 0);
        assert!(solve(&Grid::empty()).is_some_and(|g| g.is_solved()));
    }

    #[test]
    fn conflicting_givens_are_rejected() {
        let mut grid = Grid::empty();
        grid.set(0, Digit::new(1));
        grid.set(1, Digit::new(1));
        assert_eq!(solve(&grid), None);
        assert_eq!(count_solutions(&grid, 2), 0);
    }

    #[test]
    fn random_fill_is_deterministic_per_seed() {
        let a = solve_random(&Grid::empty(), &mut Pcg64Mcg::seed_from_u64(7)).unwrap();
        let b = solve_random(&Grid::empty(), &mut Pcg64Mcg::seed_from_u64(7)).unwrap();
        let c = solve_random(&Grid::empty(), &mut Pcg64Mcg::seed_from_u64(8)).unwrap();
        assert!(a.is_solved());
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
