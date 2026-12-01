//! Digit buttons 1–9 with the count still to place.

use leptos::ev::PointerEvent;
use leptos::prelude::*;
use sudoku_core::Digit;

use crate::state::GameStore;

/// One row of digit buttons; a digit placed nine times fades out.
#[component]
pub fn Numpad() -> impl IntoView {
    let store = expect_context::<GameStore>();
    view! {
        <div class="numpad" class:notes-mode=move || store.notes_mode.get()>
            {Digit::ALL
                .into_iter()
                .map(|d| {
                    let remaining = move || store.with_game(|g| g.remaining(d)).unwrap_or(9);
                    view! {
                        <button
                            class="digit"
                            class:done=move || remaining() == 0
                            aria-label=format!("Цифра {d}")
                            on:pointerdown=move |ev: PointerEvent| {
                                ev.prevent_default();
                                store.press_digit(d);
                            }
                        >
                            <span class="digit-value">{d.get()}</span>
                            <span class="digit-left">{remaining}</span>
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}
