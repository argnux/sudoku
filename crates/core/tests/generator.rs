//! Property tests for the generator and the logical grader.

use std::time::{Duration, Instant};

use proptest::prelude::*;
use sudoku_core::grader::{LogicSolver, StepKind};
use sudoku_core::solver::{has_unique_solution, solve};
use sudoku_core::{Difficulty, generate, grade};

fn difficulty() -> impl Strategy<Value = Difficulty> {
    prop::sample::select(Difficulty::ALL.to_vec())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn generated_puzzles_are_sound(level in difficulty(), seed in any::<u64>()) {
        let p = generate(level, seed);
        prop_assert_eq!(p.difficulty, level);
        prop_assert_eq!(grade(&p.givens), level);
        prop_assert_eq!(p.seed, seed);
        prop_assert!(p.solution.is_solved());
        prop_assert!(p.givens.is_subset_of(&p.solution));
        prop_assert!(has_unique_solution(&p.givens));
        prop_assert_eq!(solve(&p.givens), Some(p.solution));
    }

    #[test]
    fn generation_is_deterministic(level in difficulty(), seed in any::<u64>()) {
        prop_assert_eq!(generate(level, seed), generate(level, seed));
    }

    /// Every logical step agrees with the true solution: placements match it and
    /// eliminations never remove the solution digit.
    #[test]
    fn logic_steps_never_contradict_the_solution(level in difficulty(), seed in any::<u64>()) {
        let p = generate(level, seed);
        let mut logic = LogicSolver::new(&p.givens);
        while let Some(step) = logic.next_step() {
            match &step.kind {
                StepKind::Place { cell, digit } => {
                    prop_assert_eq!(p.solution.get(*cell), Some(*digit), "{:?}", step);
                }
                StepKind::Eliminate(list) => {
                    prop_assert!(!list.is_empty());
                    for &(cell, digit) in list {
                        prop_assert_ne!(p.solution.get(cell), Some(digit), "{:?}", step);
                    }
                }
            }
            logic.apply(&step);
        }
        prop_assert_eq!(logic.grid().is_full(), level != Difficulty::Expert);
    }
}

/// Spec acceptance check: 1000 seeds per level, all unique and on target,
/// average generation time within ~100 ms.
/// Run with `cargo test -p sudoku-core --release -- --ignored`.
#[test]
#[ignore = "slow; run in release"]
fn thousand_seeds_per_difficulty() {
    for level in Difficulty::ALL {
        let mut total = Duration::ZERO;
        let mut worst = Duration::ZERO;
        for seed in 0..1000 {
            let start = Instant::now();
            let p = generate(level, seed);
            let elapsed = start.elapsed();
            total += elapsed;
            worst = worst.max(elapsed);
            assert_eq!(p.difficulty, level, "seed {seed}");
            assert!(has_unique_solution(&p.givens), "seed {seed}");
        }
        let avg = total / 1000;
        println!("{level:?}: avg {avg:?}, worst {worst:?}");
        assert!(
            avg < Duration::from_millis(100),
            "{level:?} average {avg:?}"
        );
    }
}
