//! Saving the game to `localStorage`.
//!
//! The key carries a schema version: if the saved format ever changes, bump it
//! and old saves are simply ignored instead of failing to parse.

use gloo_storage::{LocalStorage, Storage};
use leptos::logging::warn;
use serde::{Deserialize, Serialize};
use sudoku_core::Game;

const KEY: &str = "sudoku.game.v1";
const SETTINGS_KEY: &str = "sudoku.settings.v1";

/// Player preferences, stored apart from the game so a new game keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Show digits that differ from the solution in red.
    pub check_errors: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { check_errors: true }
    }
}

/// Loads preferences; missing or unreadable ones fall back to defaults.
pub fn load_settings() -> Settings {
    LocalStorage::get(SETTINGS_KEY).unwrap_or_default()
}

/// Saves preferences.
pub fn save_settings(settings: Settings) {
    if let Err(err) = LocalStorage::set(SETTINGS_KEY, settings) {
        warn!("could not save settings: {err}");
    }
}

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
