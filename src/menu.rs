use macroquad::prelude::*;

use crate::{Hand, Input, games, scores::HighScores, ui};

const COLUMNS: usize = 4;
/// Games on each page.
const PAGE: usize = 20;
const PAGE_BUTTON: Rect = Rect::new(20.0, 34.0, 161.0, 36.0);
const HAND_BUTTON: Rect = Rect::new(619.0, 34.0, 161.0, 36.0);

/// Whether `point` is on the button that turns hand control on.
pub fn on_hand_button(point: Vec2) -> bool {
    HAND_BUTTON.contains(point)
}

fn card(i: usize) -> Rect {
    let i = i % PAGE;
    let (col, row) = (i % COLUMNS, i / COLUMNS);
    Rect::new(
        20.0 + col as f32 * 193.0,
        98.0 + row as f32 * 86.0,
        181.0,
        76.0,
    )
}

/// Games on the page that shows `selected`.
fn page_of(selected: usize) -> std::ops::Range<usize> {
    let start = selected / PAGE * PAGE;
    start..(start + PAGE).min(games::ALL.len())
}

/// The game whose card is at `point` on the page that shows `selected`.
pub fn card_at(point: Vec2, selected: usize) -> Option<usize> {
    page_of(selected).find(|&i| card(i).contains(point))
}

pub fn on_page_button(point: Vec2) -> bool {
    PAGE_BUTTON.contains(point)
}

/// The first game of the next page, or of the first page after the last.
pub fn next_page(selected: usize) -> usize {
    page_of(selected).end % games::ALL.len()
}

/// The card selected after this frame's arrow keys. Moving past an edge
/// continues on the other side.
pub fn step(selected: usize, input: &Input) -> usize {
    let count = games::ALL.len();
    let (col, row) = (selected % COLUMNS, selected / COLUMNS);
    // The last row may be shorter than the others.
    let rows = (count - col).div_ceil(COLUMNS);
    if input.left_pressed {
        (selected + count - 1) % count
    } else if input.right_pressed {
        (selected + 1) % count
    } else if input.up_pressed {
        (row + rows - 1) % rows * COLUMNS + col
    } else if input.down_pressed {
        (row + 1) % rows * COLUMNS + col
    } else {
        selected
    }
}

/// Draws the title screen with `selected` highlighted. `camera` is the number
/// of the camera in use, if hand control is on.
pub fn draw(selected: usize, scores: &HighScores, camera: Option<usize>, hand: Hand) {
    let cx = ui::WIDTH / 2.0;
    ui::text_centered("RUST ARCADE", cx, 70.0, 60.0, ui::ACCENT);
    let r = PAGE_BUTTON;
    let (page, pages) = (selected / PAGE + 1, games::ALL.len().div_ceil(PAGE));
    draw_rectangle(r.x, r.y, r.w, r.h, ui::PANEL);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, ui::MUTED);
    let label = format!("Page {page}/{pages}");
    ui::text(&label, r.x + 12.0, r.y + 24.0, 20.0, ui::TEXT);
    ui::text("Tab", r.right() - 42.0, r.y + 24.0, 20.0, ui::MUTED);

    let r = HAND_BUTTON;
    let (label, color) = match camera {
        None => ("Hand: off".to_string(), ui::MUTED),
        Some(i) => (format!("Hand: cam {}", i + 1), ui::ACCENT),
    };
    draw_rectangle(r.x, r.y, r.w, r.h, ui::PANEL);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, color);
    ui::text(&label, r.x + 12.0, r.y + 24.0, 20.0, color);
    ui::text("C", r.right() - 22.0, r.y + 24.0, 20.0, ui::MUTED);

    for i in page_of(selected) {
        let entry = &games::ALL[i];
        let r = card(i);
        let active = i == selected;
        draw_rectangle(r.x, r.y, r.w, r.h, ui::PANEL);
        if active {
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 4.0, ui::ACCENT);
        }
        let color = if active { ui::ACCENT } else { ui::TEXT };
        let x = r.x + 12.0;
        ui::text(entry.name, x, r.y + 27.0, 28.0, color);
        // Only the first nine games have a number key.
        if i < 9 {
            let key = (i + 1).to_string();
            let kx = r.right() - 12.0 - ui::text_width(&key, 20.0);
            ui::text(&key, kx, r.y + 25.0, 20.0, ui::MUTED);
        }
        ui::text(entry.tagline, x, r.y + 46.0, 14.0, ui::MUTED);
        let best = format!("Best {}", scores.get(entry.name));
        ui::text(&best, x, r.y + 66.0, 16.0, ui::TEXT);
    }
    ui::text_centered(games::ALL[selected].controls, cx, 546.0, 22.0, ui::TEXT);
    let hint = match hand {
        Hand::Off => "Arrows and Enter, 1-9 or click to play   C hand control   Esc quit",
        Hand::Seen { .. } => "Point with your hand, pinch thumb and finger to play",
        // The camera's own message goes here.
        _ => return,
    };
    ui::text_centered(hint, cx, 576.0, 18.0, ui::MUTED);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_and_down_stay_in_their_column_and_undo_each_other() {
        let up = Input {
            up_pressed: true,
            ..Default::default()
        };
        let down = Input {
            down_pressed: true,
            ..Default::default()
        };
        for i in 0..games::ALL.len() {
            let next = step(i, &down);
            assert!(next < games::ALL.len());
            assert_eq!(next % COLUMNS, i % COLUMNS);
            assert_eq!(step(next, &up), i);
        }
    }

    #[test]
    fn cards_fit_above_the_hints() {
        for i in 0..games::ALL.len() {
            assert!(card(i).bottom() < 526.0);
        }
    }

    #[test]
    fn pages_show_every_game_once_and_wrap_around() {
        let mut seen = Vec::new();
        let mut selected = 0;
        loop {
            let page = page_of(selected);
            for i in page.clone() {
                assert_eq!(card_at(card(i).center(), selected), Some(i));
            }
            seen.extend(page);
            selected = next_page(selected);
            if selected == 0 {
                break;
            }
        }
        assert!(seen.into_iter().eq(0..games::ALL.len()));
    }
}
