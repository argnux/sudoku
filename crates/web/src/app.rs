//! Root component: wires the store, timer and keyboard, and picks the screen.

use std::time::Duration;

use leptos::ev::KeyboardEvent;
use leptos::prelude::*;
use sudoku_core::Digit;
use web_sys::VisibilityState;

use crate::components::board::Board;
use crate::components::header::Header;
use crate::components::hint_bar::HintBar;
use crate::components::menu::{Menu, Victory};
use crate::components::numpad::Numpad;
use crate::components::toolbar::Toolbar;
use crate::state::{Direction, GameStore, Screen};
use crate::storage;

/// The application.
#[component]
pub fn App() -> impl IntoView {
    let store = GameStore::new(storage::load(), storage::load_settings());
    provide_context(store);

    if let Ok(handle) = set_interval_with_handle(move || store.tick(), Duration::from_secs(1)) {
        on_cleanup(move || handle.clear());
    }

    let keys = window_event_listener(leptos::ev::keydown, move |ev| handle_key(store, &ev));
    on_cleanup(move || keys.remove());

    // `visibilitychange` fires on the document and bubbles up to the window.
    let visibility = window_event_listener_untyped("visibilitychange", move |_| {
        store.set_visible(document().visibility_state() == VisibilityState::Visible);
    });
    on_cleanup(move || visibility.remove());
    let pagehide = window_event_listener_untyped("pagehide", move |_| store.persist());
    on_cleanup(move || pagehide.remove());

    // On <html> so the page background and overlays pick it up too.
    Effect::new(move || {
        if let Some(root) = document().document_element() {
            let _ = root.set_attribute("data-theme", store.theme.get().id());
        }
    });

    view! {
        <main class="app" class:won=move || store.is_won()>
            <Show when=move || store.game.with(Option::is_some)>
                <Header />
                <Board />
                <div class="controls">
                    <HintBar />
                    <Toolbar />
                    <Numpad />
                </div>
            </Show>
            <Show when=move || store.is_won()>
                <Victory />
            </Show>
            <Show when=move || store.screen.get() == Screen::Menu && !store.is_won()>
                <Menu />
            </Show>
        </main>
    }
}

/// Keyboard controls for desktop debugging.
fn handle_key(store: GameStore, ev: &KeyboardEvent) {
    if ev.meta_key() && ev.key() != "z" {
        return;
    }
    if store.screen.get_untracked() != Screen::Playing {
        return;
    }
    match ev.key().as_str() {
        "ArrowUp" => store.move_selection(Direction::Up),
        "ArrowDown" => store.move_selection(Direction::Down),
        "ArrowLeft" => store.move_selection(Direction::Left),
        "ArrowRight" => store.move_selection(Direction::Right),
        "Backspace" | "Delete" | "0" => store.erase(),
        "n" | "N" => store.toggle_notes_mode(),
        "z" | "u" => store.undo(),
        "h" | "?" => store.hint(),
        key => {
            let Some(digit) = key.parse::<u8>().ok().and_then(Digit::new) else {
                return;
            };
            store.press_digit(digit);
        }
    }
    ev.prevent_default();
}
