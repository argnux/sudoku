//! One board cell: a digit or a 3×3 block of pencil marks, plus highlight classes.

use leptos::ev::PointerEvent;
use leptos::prelude::*;
use sudoku_core::grid::{box_of, col_of, row_of};
use sudoku_core::{CellIdx, Digit};

use crate::state::GameStore;

/// Highlight relation of a cell to the selected cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Highlight {
    selected: bool,
    peer: bool,
    same_digit: bool,
}

/// A board cell.
#[component]
pub fn Cell(idx: CellIdx) -> impl IntoView {
    let store = expect_context::<GameStore>();
    let value = move || store.with_game(|g| g.values().get(idx)).flatten();
    let given = move || store.with_game(|g| g.is_given(idx)).unwrap_or(false);
    let conflict = move || {
        store
            .with_game(|g| {
                g.values().get(idx).is_some()
                    && sudoku_core::grid::PEERS[idx]
                        .iter()
                        .any(|&p| g.values().get(p) == g.values().get(idx))
            })
            .unwrap_or(false)
    };
    let highlight = Memo::new(move |_| {
        let sel = store.selected.get();
        let selected_value = sel.and_then(|s| store.with_game(|g| g.values().get(s)).flatten());
        Highlight {
            selected: sel == Some(idx),
            peer: sel.is_some_and(|s| {
                s != idx
                    && (row_of(s) == row_of(idx)
                        || col_of(s) == col_of(idx)
                        || box_of(s) == box_of(idx))
            }),
            same_digit: selected_value.is_some() && value() == selected_value,
        }
    });

    // Thick lines between boxes come from these static classes.
    let mut edges = String::from("cell");
    if matches!(col_of(idx), 2 | 5) {
        edges.push_str(" box-r");
    }
    if matches!(row_of(idx), 2 | 5) {
        edges.push_str(" box-b");
    }

    let on_press = move |ev: PointerEvent| {
        ev.prevent_default();
        store.select(idx);
    };

    // Victory wave: cells light up diagonally from the top-left corner.
    let wave_delay = format!("--d:{}", row_of(idx) + col_of(idx));

    view! {
        <div
            class=edges
            style=wave_delay
            class:flash=move || store.flash.with(|f| f.contains(&idx))
            class:given=given
            class:selected=move || highlight.get().selected
            class:peer=move || highlight.get().peer
            class:same=move || highlight.get().same_digit
            class:conflict=conflict
            role="gridcell"
            on:pointerdown=on_press
        >
            {move || match value() {
                Some(d) => view! { <span class="value">{d.get()}</span> }.into_any(),
                None => view! { <Notes idx /> }.into_any(),
            }}
        </div>
    }
}

/// Pencil marks of an empty cell, each digit in its own slot of a 3×3 grid.
#[component]
fn Notes(idx: CellIdx) -> impl IntoView {
    let store = expect_context::<GameStore>();
    let marks = move || store.with_game(|g| g.notes().get(idx)).unwrap_or_default();
    view! {
        <div class="notes">
            {Digit::ALL
                .into_iter()
                .map(|d| {
                    view! {
                        <span class="note">{move || if marks().contains(d) { d.get().to_string() } else { String::new() }}</span>
                    }
                })
                .collect_view()}
        </div>
    }
}
