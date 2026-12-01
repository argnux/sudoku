//! Menu (pause / new game) and victory overlays.

use leptos::prelude::*;
use sudoku_core::Difficulty;

use crate::format::{difficulty_label, format_time};
use crate::state::GameStore;

/// Difficulty buttons that start a new game.
#[component]
fn NewGameButtons() -> impl IntoView {
    let store = expect_context::<GameStore>();
    view! {
        <div class="levels">
            {Difficulty::ALL
                .into_iter()
                .map(|level| {
                    view! {
                        <button class="level-button" on:click=move |_| store.new_game(level)>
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
    view! {
        <div class="overlay" role="dialog" aria-modal="true" aria-labelledby="menu-title">
            <div class="sheet">
                <h1 id="menu-title">"Судоку"</h1>
                <Show when=move || store.can_continue()>
                    <button class="primary" on:click=move |_| store.resume()>
                        "Продолжить"
                    </button>
                </Show>
                <h2>"Новая игра"</h2>
                <NewGameButtons />
            </div>
        </div>
    }
}

/// Shown once the board is solved.
#[component]
pub fn Victory() -> impl IntoView {
    let store = expect_context::<GameStore>();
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
            <div class="sheet">
                <h1 id="win-title">"Победа!"</h1>
                <p class="summary">
                    <span>{move || summary().1}</span>
                    " · "
                    <span>{move || summary().0}</span>
                </p>
                <h2>"Новая игра"</h2>
                <NewGameButtons />
            </div>
        </div>
    }
}
