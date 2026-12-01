//! One board cell: a digit or a 3×3 block of pencil marks, plus highlight classes.

use leptos::ev::PointerEvent;
use leptos::prelude::*;
use sudoku_core::grid::{PEERS, box_of, col_of, row_of};
use sudoku_core::{CellIdx, Digit, Hint};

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
    // Memos notify only when this cell's data actually changes, so unrelated
    // updates (a move elsewhere) do no DOM work here.
    let value = Memo::new(move |_| store.with_game(|g| g.values().get(idx)).flatten());
    let given = Memo::new(move |_| store.with_game(|g| g.is_given(idx)).unwrap_or(false));
    let conflict = Memo::new(move |_| {
        store
            .with_game(|g| {
                let v = g.values().get(idx);
                v.is_some() && PEERS[idx].iter().any(|&p| g.values().get(p) == v)
            })
            .unwrap_or(false)
    });
    // Red only when the player asked for error checking.
    let wrong = Memo::new(move |_| {
        store.check_errors.get() && store.with_game(|g| g.is_wrong(idx)).unwrap_or(false)
    });
    let hint_target = Memo::new(move |_| {
        store
            .hint
            .with(|h| h.as_ref().is_some_and(|h| h.cell() == idx))
    });
    let hint_pattern = Memo::new(move |_| {
        store
            .hint
            .with(|h| matches!(h, Some(Hint::Place { pattern, .. }) if pattern.contains(&idx)))
    });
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
            same_digit: selected_value.is_some() && value.get() == selected_value,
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
            class:given=move || given.get()
            class:selected=move || highlight.get().selected
            class:peer=move || highlight.get().peer
            class:same=move || highlight.get().same_digit
            class:conflict=move || conflict.get()
            class:wrong=move || wrong.get()
            class:hint-target=move || hint_target.get()
            class:hint-pattern=move || hint_pattern.get()
            role="gridcell"
            on:pointerdown=on_press
        >
            // Rebuilt only when the digit changes (a static span, so nothing
            // reactive is created per rebuild); this also replays the pop animation.
            {move || value.get().map(|d| view! { <span class="value">{d.get()}</span> })}
            <Notes idx hidden=Signal::derive(move || value.get().is_some()) />
        </div>
    }
}

/// Pencil marks of an empty cell, each digit in its own slot of a 3×3 grid.
/// Always mounted; hidden while the cell holds a digit.
#[component]
fn Notes(idx: CellIdx, hidden: Signal<bool>) -> impl IntoView {
    let store = expect_context::<GameStore>();
    let marks = Memo::new(move |_| store.with_game(|g| g.notes().get(idx)).unwrap_or_default());
    view! {
        <div class="notes" class:hidden=move || hidden.get()>
            {Digit::ALL
                .into_iter()
                .map(|d| {
                    view! {
                        <span class="note">
                            {move || if marks.get().contains(d) { d.get().to_string() } else { String::new() }}
                        </span>
                    }
                })
                .collect_view()}
        </div>
    }
}
