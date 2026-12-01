//! Display strings for the UI (the core crate stays language-neutral).

use sudoku_core::Difficulty;

/// Russian label for a difficulty level.
pub fn difficulty_label(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Лёгкая",
        Difficulty::Medium => "Средняя",
        Difficulty::Hard => "Сложная",
        Difficulty::Expert => "Эксперт",
    }
}

/// `m:ss`, or `h:mm:ss` from one hour on.
pub fn format_time(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_format() {
        assert_eq!(format_time(0), "0:00");
        assert_eq!(format_time(75), "1:15");
        assert_eq!(format_time(3600 + 62), "1:01:02");
    }
}
