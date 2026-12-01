//! Property tests for game moves and undo.

use proptest::prelude::*;
use sudoku_core::{CELLS, Difficulty, Digit, Game, Hint, generate};

#[derive(Debug, Clone)]
enum Op {
    Set(usize, u8),
    Note(usize, u8),
    Erase(usize),
    Undo,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (0..CELLS, 1..=9u8).prop_map(|(c, d)| Op::Set(c, d)),
        3 => (0..CELLS, 1..=9u8).prop_map(|(c, d)| Op::Note(c, d)),
        1 => (0..CELLS).prop_map(Op::Erase),
        1 => Just(Op::Undo),
    ]
}

/// The part of the state that undo must restore exactly.
fn board(g: &Game) -> (sudoku_core::Grid, sudoku_core::game::Notes) {
    (*g.values(), *g.notes())
}

fn apply(g: &mut Game, op: &Op) -> bool {
    let digit = |n: u8| Digit::new(n).expect("strategy yields 1..=9");
    match *op {
        Op::Set(c, d) => g.set_value(c, digit(d)).is_ok(),
        Op::Note(c, d) => g.toggle_note(c, digit(d)).is_ok(),
        Op::Erase(c) => g.erase(c).is_ok(),
        Op::Undo => g.undo().is_ok(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// After any sequence of moves, undoing everything restores the start,
    /// and each single undo restores the state before the matching move.
    #[test]
    fn undo_restores_every_earlier_state(seed in 0u64..1000, ops in prop::collection::vec(op(), 0..120)) {
        let mut game = Game::new(generate(Difficulty::Easy, seed));
        let start = board(&game);
        let mut snapshots = vec![];
        for op in &ops {
            let before = board(&game);
            let is_undo = matches!(op, Op::Undo);
            if apply(&mut game, op) {
                if is_undo {
                    prop_assert_eq!(Some(board(&game)), snapshots.pop());
                } else {
                    snapshots.push(before);
                }
            } else {
                prop_assert_eq!(board(&game), before, "a rejected move must not change the board");
            }
            // Givens never change.
            prop_assert!(game.puzzle().givens.is_subset_of(game.values()));
        }
        while game.undo().is_ok() {}
        prop_assert_eq!(board(&game), start);
    }

    /// Placing a digit never leaves that digit in a peer's pencil marks.
    #[test]
    fn placing_clears_peer_marks(seed in 0u64..1000, ops in prop::collection::vec(op(), 0..80)) {
        let mut game = Game::new(generate(Difficulty::Easy, seed));
        for op in &ops {
            if let Op::Set(cell, d) = *op {
                if apply(&mut game, op) {
                    if let Some(digit) = game.values().get(cell) {
                        prop_assert_eq!(digit.get(), d);
                        for &peer in &sudoku_core::grid::PEERS[cell] {
                            prop_assert!(!game.notes().get(peer).contains(digit));
                        }
                    }
                }
            } else {
                apply(&mut game, op);
            }
        }
    }

    /// Saving and loading through JSON is lossless at any point.
    #[test]
    fn serde_roundtrip(seed in 0u64..1000, ops in prop::collection::vec(op(), 0..60)) {
        let mut game = Game::new(generate(Difficulty::Medium, seed));
        for op in &ops {
            apply(&mut game, op);
        }
        let json = serde_json::to_string(&game).expect("serializable");
        let back: Game = serde_json::from_str(&json).expect("deserializable");
        prop_assert_eq!(back, game);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// From any position (random moves, mistakes included), following hints
    /// alone always finishes the puzzle, and every placement hint is correct.
    #[test]
    fn hints_always_lead_to_the_solution(
        level in prop::sample::select(Difficulty::ALL.to_vec()),
        seed in 0u64..1000,
        ops in prop::collection::vec(op(), 0..60),
    ) {
        let mut game = Game::new(generate(level, seed));
        for op in &ops {
            apply(&mut game, op);
        }
        let mut steps = 0;
        while let Some(hint) = game.hint() {
            if let Hint::Place { cell, digit, .. } | Hint::Reveal { cell, digit } = hint {
                prop_assert_eq!(game.puzzle().solution.get(cell), Some(digit));
            }
            prop_assert!(game.apply_hint(&hint).is_ok());
            steps += 1;
            prop_assert!(steps <= 2 * CELLS, "hints must make progress");
        }
        prop_assert!(game.is_won());
    }
}
