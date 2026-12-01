//! Seeded puzzle generation with a guaranteed unique solution.
//!
//! 1. Fill an empty board with the solver, trying candidates in random order.
//! 2. Walk the cells in random order and clear them in symmetric pairs
//!    (point-reflected through the centre), keeping a removal only if the
//!    solution stays unique. Easy and Medium stop at a minimum clue count.
//! 3. While the puzzle grades harder than requested, put the most recently
//!    removed pair back.
//! 4. If it now grades easier than requested, start over with the same RNG.
//!
//! All randomness comes from one [`Pcg64Mcg`] seeded with the caller's `seed`,
//! so a seed always produces the same puzzle on every platform.

use rand::SeedableRng;
use rand::seq::SliceRandom;
use rand_pcg::Pcg64Mcg;
use serde::{Deserialize, Serialize};

use crate::grader::{Difficulty, grade};
use crate::grid::{CELLS, Grid};
use crate::solver::{has_unique_solution, solve_random};

/// Upper bound on attempts before returning the closest puzzle found.
const MAX_ATTEMPTS: u32 = 2_000;

/// A generated puzzle together with its solution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Puzzle {
    /// Digits shown at the start.
    pub givens: Grid,
    /// The unique solution.
    pub solution: Grid,
    /// Graded difficulty of `givens`.
    pub difficulty: Difficulty,
    /// Seed the puzzle was generated from.
    pub seed: u64,
}

/// Fewest givens a puzzle of this level may keep; more clues make a puzzle
/// friendlier even when the same techniques suffice.
const fn min_givens(difficulty: Difficulty) -> usize {
    match difficulty {
        Difficulty::Easy => 36,
        Difficulty::Medium => 30,
        Difficulty::Hard | Difficulty::Expert => 0,
    }
}

/// Generates a puzzle of the requested difficulty, deterministically from `seed`.
///
/// In the (practically unreachable) case that no exact match turns up within
/// the attempt budget, the hardest puzzle found below the target is returned
/// and its `difficulty` field says what it really is.
#[must_use]
pub fn generate(difficulty: Difficulty, seed: u64) -> Puzzle {
    let mut rng = Pcg64Mcg::seed_from_u64(seed);
    // An attempt never grades harder than the target, so "harder" means "closer".
    let mut best = attempt(difficulty, seed, &mut rng);
    for _ in 1..MAX_ATTEMPTS {
        if best.difficulty == difficulty {
            break;
        }
        let next = attempt(difficulty, seed, &mut rng);
        if next.difficulty > best.difficulty {
            best = next;
        }
    }
    best
}

fn attempt(target: Difficulty, seed: u64, rng: &mut Pcg64Mcg) -> Puzzle {
    let solution = solve_random(&Grid::empty(), rng).expect("an empty grid is solvable");
    let mut givens = solution;

    // One entry per symmetric pair; the centre cell (40) pairs with itself.
    let mut order: Vec<usize> = (0..=CELLS / 2).collect();
    order.shuffle(rng);
    let floor = min_givens(target);

    // Pass 1: strip clue pairs while the solution stays unique.
    let mut removed = Vec::new();
    for cell in order {
        let mirror = CELLS - 1 - cell;
        let count = if cell == mirror { 1 } else { 2 };
        if givens.filled_count() < floor + count {
            continue;
        }
        givens.set(cell, None);
        givens.set(mirror, None);
        if has_unique_solution(&givens) {
            removed.push(cell);
        } else {
            givens.set(cell, solution.get(cell));
            givens.set(mirror, solution.get(mirror));
        }
    }

    // Pass 2: too hard → put pairs back, most recently removed first, until it is not.
    while grade(&givens) > target {
        let cell = removed.pop().expect("the full solution grades Easy");
        givens.set(cell, solution.get(cell));
        givens.set(CELLS - 1 - cell, solution.get(CELLS - 1 - cell));
    }

    Puzzle {
        givens,
        solution,
        difficulty: grade(&givens),
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easy_puzzle_is_valid() {
        let p = generate(Difficulty::Easy, 1);
        assert_eq!(p.difficulty, Difficulty::Easy);
        assert!(p.solution.is_solved());
        assert!(p.givens.is_subset_of(&p.solution));
        assert!(has_unique_solution(&p.givens));
        assert!(p.givens.filled_count() >= 36);
    }

    #[test]
    fn givens_are_point_symmetric() {
        let p = generate(Difficulty::Medium, 5);
        for cell in 0..CELLS {
            assert_eq!(
                p.givens.get(cell).is_some(),
                p.givens.get(CELLS - 1 - cell).is_some()
            );
        }
    }

    #[test]
    fn same_seed_same_puzzle() {
        assert_eq!(
            generate(Difficulty::Medium, 42),
            generate(Difficulty::Medium, 42)
        );
        assert_ne!(
            generate(Difficulty::Medium, 42),
            generate(Difficulty::Medium, 43)
        );
    }
}
