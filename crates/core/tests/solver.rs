//! Solver checks against well-known puzzles.

use std::time::Instant;

use sudoku_core::Grid;
use sudoku_core::solver::{count_solutions, has_unique_solution, solve};

/// (puzzle, solution) pairs.
const KNOWN: &[(&str, &str)] = &[
    (
        "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79",
        "534678912672195348198342567859761423426853791713924856961537284287419635345286179",
    ),
    // Arto Inkala, "the world's hardest sudoku" (2012).
    (
        "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4..",
        "812753649943682175675491283154237896369845721287169534521974368438526917796318452",
    ),
];

/// Hard puzzles checked only for a unique, consistent solution.
const HARD: &[&str] = &[
    // AI Escargot.
    "1....7.9..3..2...8..96..5....53..9...1..8...26....4...3......1..4......7..7...3..",
];

fn grid(s: &str) -> Grid {
    s.parse().expect("valid puzzle text")
}

#[test]
fn solves_known_puzzles() {
    for &(puzzle, solution) in KNOWN {
        let puzzle = grid(puzzle);
        let solved = solve(&puzzle).expect("solvable");
        assert_eq!(solved, grid(solution));
        assert!(has_unique_solution(&puzzle));
    }
}

#[test]
fn hard_puzzles_have_unique_solutions() {
    for &puzzle in HARD {
        let puzzle = grid(puzzle);
        let solved = solve(&puzzle).expect("solvable");
        assert!(solved.is_solved());
        assert!(puzzle.is_subset_of(&solved));
        assert!(has_unique_solution(&puzzle));
    }
}

#[test]
fn puzzle_with_two_solutions() {
    // Clear a "deadly rectangle" (r1c1=r2c2, r1c2=r2c1, spanning two boxes):
    // its two digits can be swapped, so the puzzle gets exactly two solutions.
    let full = grid(KNOWN[0].1);
    let mut puzzle = full;
    let mut found = false;
    'outer: for r1 in 0..9 {
        for r2 in r1 + 1..9 {
            for c1 in 0..9 {
                for c2 in c1 + 1..9 {
                    let cells = [r1 * 9 + c1, r1 * 9 + c2, r2 * 9 + c1, r2 * 9 + c2];
                    let [top_left, top_right, bottom_left, bottom_right] =
                        cells.map(|i| full.get(i));
                    let boxes = [
                        r1 / 3 * 3 + c1 / 3,
                        r1 / 3 * 3 + c2 / 3,
                        r2 / 3 * 3 + c1 / 3,
                    ];
                    let two_boxes = (boxes[0] == boxes[1]) ^ (boxes[0] == boxes[2]);
                    if top_left == bottom_right && top_right == bottom_left && two_boxes {
                        for i in cells {
                            puzzle.set(i, None);
                        }
                        found = true;
                        break 'outer;
                    }
                }
            }
        }
    }
    assert!(
        found,
        "a full board always contains a deadly rectangle candidate"
    );
    assert_eq!(count_solutions(&puzzle, 10), 2);
    assert!(!has_unique_solution(&puzzle));
}

#[test]
fn unsolvable_without_direct_conflicts() {
    // r1c9 has no candidate: the row holds 1–8 and the column holds 9.
    let mut text = String::from("12345678.");
    text.push_str("........9");
    text.push_str(&".".repeat(63));
    let g = grid(&text);
    assert!(g.is_consistent());
    assert_eq!(solve(&g), None);
    assert_eq!(count_solutions(&g, 2), 0);
}

/// Speed budget from the spec: every reference puzzle in under 10 ms.
/// Run with `cargo test -p sudoku-core --release -- --ignored`.
#[test]
#[ignore = "timing check, meaningful only in release builds"]
fn solves_each_reference_puzzle_under_10ms() {
    for puzzle in KNOWN.iter().map(|&(p, _)| p).chain(HARD.iter().copied()) {
        let g = grid(puzzle);
        let start = Instant::now();
        assert!(has_unique_solution(&g));
        let elapsed = start.elapsed();
        assert!(elapsed.as_millis() < 10, "{puzzle}: {elapsed:?}");
    }
}
