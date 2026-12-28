use macroquad::prelude::*;

use crate::{games, scores::HighScores, ui};

pub const COLUMNS: usize = 3;

fn card(i: usize) -> Rect {
    let (col, row) = (i % COLUMNS, i / COLUMNS);
    Rect::new(
        20.0 + col as f32 * 260.0,
        128.0 + row as f32 * 98.0,
        240.0,
        86.0,
    )
}

/// The game whose card is at `point`, if any.
pub fn card_at(point: Vec2) -> Option<usize> {
    (0..games::ALL.len()).find(|&i| card(i).contains(point))
}

/// Draws the title screen with `selected` highlighted.
pub fn draw(selected: usize, scores: &HighScores) {
    let cx = ui::WIDTH / 2.0;
    ui::text_centered("RUST ARCADE", cx, 88.0, 64.0, ui::ACCENT);
    for (i, entry) in games::ALL.iter().enumerate() {
        let r = card(i);
        let active = i == selected;
        draw_rectangle(r.x, r.y, r.w, r.h, ui::PANEL);
        if active {
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 4.0, ui::ACCENT);
        }
        let color = if active { ui::ACCENT } else { ui::TEXT };
        let x = r.x + 16.0;
        ui::text(entry.name, x, r.y + 30.0, 28.0, color);
        // Only the first nine games have a number key.
        if i < 9 {
            let key = (i + 1).to_string();
            let kx = r.right() - 16.0 - ui::text_width(&key, 20.0);
            ui::text(&key, kx, r.y + 28.0, 20.0, ui::MUTED);
        }
        ui::text(entry.tagline, x, r.y + 52.0, 16.0, ui::MUTED);
        let best = format!("Best {}", scores.get(entry.name));
        ui::text(&best, x, r.y + 73.0, 16.0, ui::TEXT);
    }
    ui::text_centered(games::ALL[selected].controls, cx, 546.0, 22.0, ui::TEXT);
    let hint = "Arrows and Enter, 1-9 or click to play   P pause   Esc quit";
    ui::text_centered(hint, cx, 576.0, 18.0, ui::MUTED);
}
