//! Saving the game to `localStorage`.
//!
//! The key carries a schema version: if the saved format ever changes, bump it
//! and old saves are simply ignored instead of failing to parse.

use gloo_storage::{LocalStorage, Storage};
use leptos::logging::warn;
use sudoku_core::Game;

const KEY: &str = "sudoku.game.v1";

/// Loads the saved game. Unreadable or inconsistent data is discarded.
pub fn load() -> Option<Game> {
    match LocalStorage::get::<Game>(KEY) {
        Ok(game) if game.puzzle().givens.is_subset_of(game.values()) => Some(game),
        Ok(_) => {
            warn!("discarding saved game: values contradict the givens");
            LocalStorage::delete(KEY);
            None
        }
        Err(gloo_storage::errors::StorageError::KeyNotFound(_)) => None,
        Err(err) => {
            warn!("discarding unreadable saved game: {err}");
            LocalStorage::delete(KEY);
            None
        }
    }
}

/// Saves `game`, or removes the save when there is none.
pub fn save(game: Option<&Game>) {
    match game {
        Some(game) => {
            if let Err(err) = LocalStorage::set(KEY, game) {
                warn!("could not save the game: {err}");
            }
        }
        None => LocalStorage::delete(KEY),
    }
}
