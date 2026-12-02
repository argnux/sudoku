//! UI state: the current game in Leptos signals plus everything the core does
//! not know about (selection, input mode, screen, visibility).

use leptos::prelude::*;
use std::time::Duration;

use sudoku_core::{CELLS, CellIdx, Difficulty, Digit, Game, Hint, House, Status, generate};

use crate::storage::{self, Settings, Theme};

/// How long completed houses stay highlighted (matches the CSS animation).
const FLASH_DURATION: Duration = Duration::from_millis(700);

/// Which top-level screen is shown over the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The board is interactive.
    Playing,
    /// The menu is open (the timer is paused).
    Menu,
}

/// Arrow-key direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Previous row.
    Up,
    /// Next row.
    Down,
    /// Previous column.
    Left,
    /// Next column.
    Right,
}

/// Shared app state, cheap to copy (every field is an arena-backed signal).
#[derive(Debug, Clone, Copy)]
pub struct GameStore {
    /// The game in progress, if any.
    pub game: RwSignal<Option<Game>>,
    /// Selected cell.
    pub selected: RwSignal<Option<CellIdx>>,
    /// Whether digit input writes pencil marks.
    pub notes_mode: RwSignal<bool>,
    /// Current screen.
    pub screen: RwSignal<Screen>,
    /// Whether the page is visible (false while the app is in the background).
    pub visible: RwSignal<bool>,
    /// Cells of rows/columns/boxes just completed, briefly highlighted.
    pub flash: RwSignal<Vec<CellIdx>>,
    /// Seconds played. Kept apart from `game` so the once-a-second tick does
    /// not notify everything that reads the board; folded into `game` on save.
    pub elapsed: RwSignal<u32>,
    /// Whether digits that differ from the solution are shown in red.
    pub check_errors: RwSignal<bool>,
    /// Colour theme.
    pub theme: RwSignal<Theme>,
    /// The hint on screen; pressing the hint button again carries it out.
    pub hint: RwSignal<Option<Hint>>,
}

impl GameStore {
    /// Creates the store, resuming `saved` if there is one.
    pub fn new(saved: Option<Game>, settings: Settings) -> Self {
        let screen = if saved.as_ref().is_some_and(|g| !g.is_won()) {
            Screen::Playing
        } else {
            Screen::Menu
        };
        let elapsed = saved.as_ref().map_or(0, Game::elapsed_secs);
        Self {
            elapsed: RwSignal::new(elapsed),
            game: RwSignal::new(saved),
            selected: RwSignal::new(None),
            notes_mode: RwSignal::new(false),
            screen: RwSignal::new(screen),
            visible: RwSignal::new(true),
            flash: RwSignal::new(Vec::new()),
            check_errors: RwSignal::new(settings.check_errors),
            theme: RwSignal::new(settings.theme),
            hint: RwSignal::new(None),
        }
    }

    /// Reads the current game, tracking it reactively.
    pub fn with_game<T>(&self, f: impl FnOnce(&Game) -> T) -> Option<T> {
        self.game.with(|g| g.as_ref().map(f))
    }

    /// Whether there is an unfinished game to continue.
    pub fn can_continue(&self) -> bool {
        self.with_game(|g| !g.is_won()).unwrap_or(false)
    }

    /// Whether the game is won.
    pub fn is_won(&self) -> bool {
        self.with_game(Game::is_won).unwrap_or(false)
    }

    /// Changes the game and persists it. Returns `None` without a game.
    fn modify<T>(&self, f: impl FnOnce(&mut Game) -> T) -> Option<T> {
        // Before the move: a winning move stops the game clock for good.
        self.sync_clock();
        let out = self.game.try_update(|g| g.as_mut().map(f)).flatten();
        // Any move makes the hint on screen stale.
        self.hint.set(None);
        self.persist();
        out
    }

    /// Copies the clock into the game. Untracked, so board subscribers do not re-run.
    fn sync_clock(&self) {
        let elapsed = self.elapsed.get_untracked();
        self.game.update_untracked(|g| {
            if let Some(g) = g {
                g.add_elapsed(elapsed.saturating_sub(g.elapsed_secs()));
            }
        });
    }

    /// Saves the current game, including the clock.
    pub fn persist(&self) {
        self.sync_clock();
        self.game.with_untracked(|g| storage::save(g.as_ref()));
    }

    /// Records page visibility; going to the background pauses the timer and saves.
    pub fn set_visible(&self, visible: bool) {
        self.visible.set(visible);
        if !visible {
            self.persist();
        }
    }

    /// Starts a new game at `level` with a fresh random seed.
    pub fn new_game(&self, level: Difficulty) {
        let game = Game::new(generate(level, random_seed()));
        self.game.set(Some(game));
        self.elapsed.set(0);
        self.selected.set(None);
        self.notes_mode.set(false);
        self.flash.set(Vec::new());
        self.hint.set(None);
        self.screen.set(Screen::Playing);
        self.persist();
    }

    /// Starts the current puzzle over from its givens.
    pub fn restart(&self) {
        self.modify(Game::restart);
        self.elapsed.set(0);
        self.selected.set(None);
        self.notes_mode.set(false);
        self.flash.set(Vec::new());
        self.screen.set(Screen::Playing);
    }

    /// Turns red highlighting of wrong digits on or off and remembers the choice.
    pub fn toggle_check_errors(&self) {
        self.check_errors.update(|c| *c = !*c);
        self.persist_settings();
    }

    /// Switches the colour theme and remembers the choice.
    pub fn set_theme(&self, theme: Theme) {
        self.theme.set(theme);
        self.persist_settings();
    }

    fn persist_settings(&self) {
        storage::save_settings(Settings {
            check_errors: self.check_errors.get_untracked(),
            theme: self.theme.get_untracked(),
        });
    }

    /// Hint button: the first press shows a hint (selecting its cell and
    /// highlighting why), the second press carries it out.
    pub fn hint(&self) {
        if let Some(hint) = self.hint.get_untracked() {
            let cell = hint.cell();
            self.modify(|g| g.apply_hint(&hint));
            self.after_move(cell);
            return;
        }
        let Some(hint) = self
            .game
            .with_untracked(|g| g.as_ref().and_then(Game::hint))
        else {
            return;
        };
        self.selected.set(Some(hint.cell()));
        self.notes_mode.set(false);
        self.hint.set(Some(hint));
    }

    /// Selects `cell`; picking another cell dismisses the hint on screen.
    pub fn select(&self, cell: CellIdx) {
        self.selected.set(Some(cell));
        if self
            .hint
            .with_untracked(|h| h.as_ref().is_some_and(|h| h.cell() != cell))
        {
            self.hint.set(None);
        }
    }

    /// Moves the selection one cell, wrapping at the edges.
    pub fn move_selection(&self, dir: Direction) {
        let current = self.selected.get_untracked().unwrap_or(CELLS / 2);
        let (row, col) = (current / 9, current % 9);
        let (row, col) = match dir {
            Direction::Up => ((row + 8) % 9, col),
            Direction::Down => ((row + 1) % 9, col),
            Direction::Left => (row, (col + 8) % 9),
            Direction::Right => (row, (col + 1) % 9),
        };
        self.selected.set(Some(row * 9 + col));
    }

    /// Digit button or key: writes a value or a pencil mark into the selected cell.
    pub fn press_digit(&self, digit: Digit) {
        let Some(cell) = self.selected.get_untracked() else {
            return;
        };
        let notes = self.notes_mode.get_untracked();
        // Rejected moves (given cell, mark on a filled cell) are simply ignored.
        self.modify(|g| {
            let _ = if notes {
                g.toggle_note(cell, digit)
            } else {
                g.set_value(cell, digit)
            };
        });
        if !notes {
            self.after_move(cell);
        }
    }

    /// Celebrates houses a placement in `cell` completed; clears the selection on a win.
    fn after_move(&self, cell: CellIdx) {
        let (won, houses) = self
            .game
            .with_untracked(|g| g.as_ref().map(|g| (g.is_won(), g.solved_houses_at(cell))))
            .unwrap_or_default();
        if won {
            self.selected.set(None);
        } else if !houses.is_empty() {
            self.flash_houses(&houses);
        }
    }

    /// Highlights the cells of `houses` for a moment.
    fn flash_houses(&self, houses: &[House]) {
        let mut cells: Vec<CellIdx> = houses
            .iter()
            .flat_map(|h| h.cells().iter().copied())
            .collect();
        cells.sort_unstable();
        cells.dedup();
        self.flash.set(cells);
        let flash = self.flash;
        set_timeout(move || flash.set(Vec::new()), FLASH_DURATION);
    }

    /// Clears the selected cell.
    pub fn erase(&self) {
        if let Some(cell) = self.selected.get_untracked() {
            self.modify(|g| {
                let _ = g.erase(cell);
            });
        }
    }

    /// Reverts the last move and selects the cell it touched.
    pub fn undo(&self) {
        if let Some(Ok(cell)) = self.modify(Game::undo) {
            self.selected.set(Some(cell));
        }
    }

    /// Flips pencil-mark mode.
    pub fn toggle_notes_mode(&self) {
        self.notes_mode.update(|m| *m = !*m);
    }

    /// Opens the menu, pausing the timer.
    pub fn open_menu(&self) {
        self.screen.set(Screen::Menu);
    }

    /// Closes the menu and resumes play.
    pub fn resume(&self) {
        if self.can_continue() {
            self.screen.set(Screen::Playing);
        }
    }

    /// Called once a second: counts time only while actually playing.
    pub fn tick(&self) {
        let running = self.visible.get_untracked()
            && self.screen.get_untracked() == Screen::Playing
            && self
                .game
                .with_untracked(|g| g.as_ref().is_some_and(|g| g.status() == Status::Playing));
        if running {
            // Only the clock signal changes: the board does no work on a tick.
            self.elapsed.update(|e| *e += 1);
            // Moves are saved immediately; the clock only every few seconds.
            if self.elapsed.get_untracked() % 5 == 0 {
                self.persist();
            }
        }
    }
}

/// A 53-bit seed from `Math.random()`, mixed with the clock.
fn random_seed() -> u64 {
    let r = js_sys::Math::random();
    let now = js_sys::Date::now();
    // Both values are finite and non-negative; truncation to u64 is the intent.
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
    let (r, now) = ((r * 9_007_199_254_740_992.0) as u64, now as u64);
    r ^ now.rotate_left(32)
}
