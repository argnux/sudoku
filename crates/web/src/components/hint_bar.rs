//! Explanation of the hint on screen.

use leptos::prelude::*;
use sudoku_core::grid::row_of;

use crate::format::hint_message;
use crate::state::GameStore;

/// A small card above the controls describing the current hint.
#[component]
pub fn HintBar() -> impl IntoView {
    let store = expect_context::<GameStore>();
    let message = Memo::new(move |_| store.hint.with(|h| h.as_ref().map(hint_message)));
    // In portrait the card floats over the board's lower rows; for a target
    // down there, show the card at the top instead so it never hides the cell.
    let low = Memo::new(move |_| {
        store
            .hint
            .with(|h| h.as_ref().is_some_and(|h| row_of(h.cell()) >= 5))
    });
    view! {
        <div class="hint-bar" role="status" aria-live="polite" class:hidden=move || message.with(Option::is_none)
            class:low=move || low.get()
        >
            <strong class="hint-title">{move || message.get().map(|m| m.0)}</strong>
            <span class="hint-text">{move || message.get().map(|m| m.1)}</span>
        </div>
    }
}
