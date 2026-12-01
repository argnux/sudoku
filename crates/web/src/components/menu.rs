//! Menu (pause / new game) and victory overlays.

use std::time::Duration;

use leptos::prelude::*;
use sudoku_core::Difficulty;

use crate::format::{difficulty_label, format_time};
use crate::state::GameStore;

/// How long the menu ignores taps after it opens.
const MENU_ARM_DELAY: Duration = Duration::from_millis(350);
/// The victory sheet slides in after the board's wave; keep it inert until then.
const VICTORY_ARM_DELAY: Duration = Duration::from_millis(800);

/// A flag that turns true `delay` after the overlay mounts.
///
/// Moves react on `pointerdown`, so the overlay is already on screen when iOS
/// delivers the `click` of the very tap that opened it — and that click lands
/// on whatever button now sits under the finger (the winning tap on digits
/// 6–9 used to start an Expert game). Overlay buttons ignore clicks until armed.
fn armed_after(delay: Duration) -> ReadSignal<bool> {
    let (armed, set_armed) = signal(false);
    if let Ok(handle) = set_timeout_with_handle(move || set_armed.set(true), delay) {
        on_cleanup(move || handle.clear());
    }
    armed
}

/// Difficulty buttons that start a new game.
#[component]
fn NewGameButtons(armed: ReadSignal<bool>) -> impl IntoView {
    let store = expect_context::<GameStore>();
    view! {
        <div class="levels">
            {Difficulty::ALL
                .into_iter()
                .map(|level| {
                    view! {
                        <button
                            class="level-button"
                            on:click=move |_| {
                                if armed.get_untracked() {
                                    store.new_game(level);
                                }
                            }
                        >
                            {difficulty_label(level)}
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

/// Pause / main menu.
#[component]
pub fn Menu() -> impl IntoView {
    let store = expect_context::<GameStore>();
    let armed = armed_after(MENU_ARM_DELAY);
    view! {
        <div class="overlay" role="dialog" aria-modal="true" aria-labelledby="menu-title">
            <div class="sheet" class:armed=move || armed.get()>
                <h1 id="menu-title">"Судоку"</h1>
                <Show when=move || store.can_continue()>
                    <button
                        class="primary"
                        on:click=move |_| {
                            if armed.get_untracked() {
                                store.resume();
                            }
                        }
                    >
                        "Продолжить"
                    </button>
                </Show>
                <h2>"Новая игра"</h2>
                <NewGameButtons armed />
            </div>
        </div>
    }
}

/// Shown once the board is solved.
#[component]
pub fn Victory() -> impl IntoView {
    let store = expect_context::<GameStore>();
    let armed = armed_after(VICTORY_ARM_DELAY);
    let summary = move || {
        store
            .with_game(|g| {
                (
                    format_time(store.elapsed.get()),
                    difficulty_label(g.puzzle().difficulty),
                )
            })
            .unwrap_or_default()
    };
    view! {
        <div class="overlay victory" role="dialog" aria-modal="true" aria-labelledby="win-title">
            <div class="sheet" class:armed=move || armed.get()>
                <h1 id="win-title">"Победа!"</h1>
                <p class="summary">
                    <span>{move || summary().1}</span>
                    " · "
                    <span>{move || summary().0}</span>
                </p>
                <h2>"Новая игра"</h2>
                <NewGameButtons armed />
            </div>
        </div>
    }
}
