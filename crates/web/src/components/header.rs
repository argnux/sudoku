//! Difficulty, timer and menu button.

use leptos::ev::PointerEvent;
use leptos::prelude::*;

use crate::format::{difficulty_label, format_time};
use crate::state::GameStore;

/// Top bar of the game screen.
#[component]
pub fn Header() -> impl IntoView {
    let store = expect_context::<GameStore>();
    let level = move || {
        store
            .with_game(|g| difficulty_label(g.puzzle().difficulty))
            .unwrap_or_default()
    };
    let time = move || {
        format_time(
            store
                .with_game(sudoku_core::Game::elapsed_secs)
                .unwrap_or(0),
        )
    };
    view! {
        <header class="header">
            <span class="level">{level}</span>
            <span class="timer" aria-label="Время">{time}</span>
            <button
                class="menu-button"
                aria-label="Меню"
                on:pointerdown=move |ev: PointerEvent| {
                    ev.prevent_default();
                    store.open_menu();
                }
            >
                "☰"
            </button>
        </header>
    }
}
