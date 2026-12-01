//! Sudoku PWA: Leptos UI over `sudoku-core`, compiled to WebAssembly.

mod app;
mod components;
mod format;
mod state;
mod storage;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
