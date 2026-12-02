//! Display strings for the UI (the core crate stays language-neutral).

use sudoku_core::grid::{col_of, row_of};
use sudoku_core::{Difficulty, Hint, Technique};

use crate::storage::Theme;

/// Russian label for a difficulty level.
pub fn difficulty_label(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Лёгкая",
        Difficulty::Medium => "Средняя",
        Difficulty::Hard => "Сложная",
        Difficulty::Expert => "Эксперт",
    }
}

/// Russian name of a colour theme.
pub fn theme_label(t: Theme) -> &'static str {
    match t {
        Theme::Light => "Светлая",
        Theme::Paper => "Бумага",
        Theme::Mint => "Мята",
        Theme::Lavender => "Лаванда",
        Theme::Dusk => "Сумерки",
        Theme::Cocoa => "Какао",
    }
}

/// Russian name of a solving technique.
pub fn technique_label(t: Technique) -> &'static str {
    match t {
        Technique::NakedSingle => "Единственный кандидат",
        Technique::HiddenSingle => "Скрытая одиночка",
        Technique::Pointing => "Указывающие кандидаты",
        Technique::BoxLineReduction => "Блок и линия",
        Technique::NakedPair => "Открытая пара",
        Technique::HiddenPair => "Скрытая пара",
        Technique::NakedTriple => "Открытая тройка",
        Technique::HiddenTriple => "Скрытая тройка",
        Technique::XWing => "X-Wing",
        Technique::YWing => "Y-Wing",
        Technique::Swordfish => "Swordfish",
    }
}

/// Explanation shown for a hint: a title and one sentence.
pub fn hint_message(hint: &Hint) -> (String, String) {
    match hint {
        Hint::Mistake { .. } => (
            "Здесь ошибка".to_owned(),
            "Эта цифра не совпадает с решением. Нажмите «Подсказка» ещё раз, чтобы стереть её."
                .to_owned(),
        ),
        Hint::Place {
            digit,
            technique,
            pattern,
            ..
        } => {
            let body = match technique {
                Technique::NakedSingle => {
                    format!("В эту клетку подходит только {digit}.")
                }
                Technique::HiddenSingle => {
                    let house = if pattern.iter().all(|&c| row_of(c) == row_of(pattern[0])) {
                        "строке"
                    } else if pattern.iter().all(|&c| col_of(c) == col_of(pattern[0])) {
                        "столбце"
                    } else {
                        "квадрате"
                    };
                    format!("В подсвеченном {house} цифра {digit} помещается только сюда.")
                }
                _ => format!(
                    "Этот приём убирает лишних кандидатов, и в клетке остаётся только {digit}."
                ),
            };
            (
                technique_label(*technique).to_owned(),
                format!("{body} Ещё раз «Подсказка» — поставить."),
            )
        }
        Hint::Reveal { digit, .. } => (
            "Открыть клетку".to_owned(),
            format!("Простыми приёмами дальше не пройти. Ещё раз «Подсказка» — поставить {digit}."),
        ),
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
    fn hidden_single_names_its_house() {
        let digit = sudoku_core::Digit::new(7).unwrap();
        let row: Vec<_> = (9..18).collect();
        let hint = Hint::Place {
            cell: 12,
            digit,
            technique: Technique::HiddenSingle,
            pattern: row,
        };
        let (title, body) = hint_message(&hint);
        assert_eq!(title, "Скрытая одиночка");
        assert!(body.contains("строке") && body.contains('7'));
        let column: Vec<_> = (0..9).map(|r| r * 9 + 4).collect();
        let hint = Hint::Place {
            cell: 4,
            digit,
            technique: Technique::HiddenSingle,
            pattern: column,
        };
        assert!(hint_message(&hint).1.contains("столбце"));
    }

    #[test]
    fn time_format() {
        assert_eq!(format_time(0), "0:00");
        assert_eq!(format_time(75), "1:15");
        assert_eq!(format_time(3600 + 62), "1:01:02");
    }
}
