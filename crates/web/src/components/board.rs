//! The 9×9 board.

use leptos::prelude::*;
use sudoku_core::CELLS;

use super::cell::Cell;

/// The board; cells are laid out by CSS grid.
#[component]
pub fn Board() -> impl IntoView {
    view! {
        <div class="board" role="grid" aria-label="Поле судоку">
            {(0..CELLS).map(|idx| view! { <Cell idx /> }).collect_view()}
        </div>
    }
}
