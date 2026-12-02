//! Menu (pause / new game) and victory overlays.

use std::time::Duration;

use leptos::prelude::*;
use sudoku_core::Difficulty;

use crate::format::{difficulty_label, format_time, theme_label};
use crate::state::GameStore;
use crate::storage::Theme;

/// How long the menu ignores taps after it opens.
const MENU_ARM_DELAY: Duration = Duration::from_millis(350);
/// How long "Start over" waits for the confirming second tap.
const RESTART_CONFIRM_WINDOW: Duration = Duration::from_secs(3);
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

/// Theme swatches; each wears its own `data-theme`, so it shows that theme.
#[component]
fn ThemePicker(armed: ReadSignal<bool>) -> impl IntoView {
    let store = expect_context::<GameStore>();
    view! {
        <div class="themes" role="radiogroup" aria-label="Тема">
            {Theme::ALL
                .into_iter()
                .map(|theme| {
                    let active = move || store.theme.get() == theme;
                    view! {
                        <button
                            class="theme"
                            class:active=active
                            role="radio"
                            aria-checked=move || active().to_string()
                            on:click=move |_| {
                                if armed.get_untracked() {
                                    store.set_theme(theme);
                                }
                            }
                        >
                            <span class="theme-swatch" data-theme=theme.id() aria-hidden="true"></span>
                            <span class="theme-name">{theme_label(theme)}</span>
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

/// "Start over" with an inline confirmation: the first tap asks, the second
/// (within a few seconds) wipes every move of the current puzzle.
#[component]
fn RestartButton(armed: ReadSignal<bool>) -> impl IntoView {
    let store = expect_context::<GameStore>();
    let confirming = RwSignal::new(false);
    let on_click = move |_| {
        if !armed.get_untracked() {
            return;
        }
        if confirming.get_untracked() {
            confirming.set(false);
            store.restart();
        } else {
            confirming.set(true);
            if let Ok(handle) =
                set_timeout_with_handle(move || confirming.set(false), RESTART_CONFIRM_WINDOW)
            {
                on_cleanup(move || handle.clear());
            }
        }
    };
    view! {
        <button class="secondary" class:confirm=move || confirming.get() on:click=on_click>
            {move || if confirming.get() { "Стереть все ходы?" } else { "Начать заново" }}
        </button>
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
                <div class="menu-row">
                    <Show when=move || store.can_continue()>
                        <RestartButton armed />
                    </Show>
                    <button
                        class="setting"
                        role="switch"
                        aria-checked=move || store.check_errors.get().to_string()
                        on:click=move |_| {
                            if armed.get_untracked() {
                                store.toggle_check_errors();
                            }
                        }
                    >
                        <span>"Проверка ошибок"</span>
                        <span class="switch" class:on=move || store.check_errors.get() aria-hidden="true"></span>
                    </button>
                </div>
                <h2>"Тема"</h2>
                <ThemePicker armed />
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
                    {move || {
                        store
                            .with_game(sudoku_core::Game::hints_used)
                            .filter(|&n| n > 0)
                            .map(|n| format!(" · подсказок: {n}"))
                    }}
                </p>
                <h2>"Новая игра"</h2>
                <NewGameButtons armed />
            </div>
        </div>
    }
}
