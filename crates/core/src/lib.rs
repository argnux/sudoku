//! Pure-Rust sudoku logic: board, solver, difficulty grading, generation and game state.
//!
//! The crate has no browser or OS dependencies: randomness comes from a caller-supplied
//! seed, so the same seed always yields the same puzzle and tests are reproducible.
#![warn(missing_docs)]

pub mod digit;
pub mod game;
pub mod generator;
pub mod grader;
pub mod grid;
pub mod solver;

pub use digit::{Digit, DigitSet};
pub use game::{Game, Hint, MoveError, Status};
pub use generator::{Puzzle, generate};
pub use grader::{Difficulty, Technique, grade};
pub use grid::{CELLS, CellIdx, Grid, House, ParseGridError};
