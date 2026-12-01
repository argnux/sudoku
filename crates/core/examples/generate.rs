//! Generates puzzles and reports timing and clue counts.
//!
//! ```sh
//! cargo run -p sudoku-core --release --example generate -- [easy|medium|hard|expert] [count] [first-seed]
//! ```

use std::time::{Duration, Instant};

use sudoku_core::{Difficulty, generate};

fn main() {
    let mut args = std::env::args().skip(1);
    let level = match args.next().as_deref() {
        None | Some("easy") => Difficulty::Easy,
        Some("medium") => Difficulty::Medium,
        Some("hard") => Difficulty::Hard,
        Some("expert") => Difficulty::Expert,
        Some(other) => {
            eprintln!("unknown difficulty {other:?}");
            std::process::exit(2);
        }
    };
    let count: u64 = args
        .next()
        .map_or(1, |s| s.parse().expect("count is a number"));
    let first: u64 = args
        .next()
        .map_or(0, |s| s.parse().expect("seed is a number"));

    let mut times = Vec::new();
    let mut clues = Vec::new();
    let mut misses = 0;
    for seed in first..first + count {
        let start = Instant::now();
        let puzzle = generate(level, seed);
        times.push(start.elapsed());
        clues.push(puzzle.givens.filled_count());
        if puzzle.difficulty != level {
            misses += 1;
        }
        if count == 1 {
            println!("{:#}\n\n{}", puzzle.givens, puzzle.givens);
        }
    }
    times.sort();
    let total: Duration = times.iter().sum();
    println!(
        "{level:?}: n={count} misses={misses} clues {}..={} | time avg {:?} p50 {:?} p99 {:?} max {:?}",
        clues.iter().min().unwrap(),
        clues.iter().max().unwrap(),
        total / u32::try_from(count).unwrap(),
        times[times.len() / 2],
        times[times.len() * 99 / 100],
        times[times.len() - 1],
    );
}
