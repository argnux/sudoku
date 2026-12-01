//! Undo, eraser, notes toggle and hint.

use leptos::ev::PointerEvent;
use leptos::prelude::*;

use crate::state::GameStore;

/// Tool buttons above the numpad.
#[component]
pub fn Toolbar() -> impl IntoView {
    let store = expect_context::<GameStore>();
    let can_undo = move || {
        store
            .with_game(sudoku_core::Game::can_undo)
            .unwrap_or(false)
    };
    let tap = |f: fn(&GameStore)| {
        move |ev: PointerEvent| {
            ev.prevent_default();
            f(&store);
        }
    };
    view! {
        <div class="toolbar">
            <button class="tool" disabled=move || !can_undo() on:pointerdown=tap(GameStore::undo)>
                <span class="tool-icon" aria-hidden="true">"↶"</span>
                <span class="tool-label">"Отмена"</span>
            </button>
            <button class="tool" on:pointerdown=tap(GameStore::erase)>
                <span class="tool-icon" aria-hidden="true">"⌫"</span>
                <span class="tool-label">"Ластик"</span>
            </button>
            <button
                class="tool"
                class:active=move || store.notes_mode.get()
                aria-pressed=move || store.notes_mode.get().to_string()
                on:pointerdown=tap(GameStore::toggle_notes_mode)
            >
                <span class="tool-icon" aria-hidden="true">"✎"</span>
                <span class="tool-label">"Заметки"</span>
            </button>
            <button
                class="tool"
                class:active=move || store.hint.with(Option::is_some)
                on:pointerdown=tap(GameStore::hint)
            >
                <span class="tool-icon" aria-hidden="true">"?"</span>
                <span class="tool-label">"Подсказка"</span>
            </button>
        </div>
    }
}
