//! Shared drawing helpers. Everything is drawn on a virtual 800x600 canvas
//! that scales to fit the window. The top bar takes the first `TOP` units and
//! games use the rest.

use macroquad::prelude::*;

pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 600.0;
/// Y coordinate where the play area starts.
pub const TOP: f32 = 40.0;

pub const BACKGROUND: Color = Color::new(0.05, 0.06, 0.10, 1.0);
pub const PANEL: Color = Color::new(0.10, 0.12, 0.19, 1.0);
pub const LINE: Color = Color::new(0.20, 0.23, 0.34, 1.0);
pub const TEXT: Color = Color::new(0.92, 0.94, 0.98, 1.0);
pub const MUTED: Color = Color::new(0.58, 0.63, 0.74, 1.0);
pub const ACCENT: Color = Color::new(1.00, 0.78, 0.28, 1.0);

fn scale() -> f32 {
    (screen_width() / WIDTH)
        .min(screen_height() / HEIGHT)
        .max(0.01)
}

/// Clears the screen and maps the virtual canvas onto the window.
pub fn begin_frame() {
    clear_background(BACKGROUND);
    let s = scale();
    set_camera(&Camera2D {
        target: vec2(WIDTH / 2.0, HEIGHT / 2.0),
        zoom: vec2(2.0 * s / screen_width(), 2.0 * s / screen_height()),
        ..Default::default()
    });
}

/// Converts a window position to a position on the canvas.
pub fn to_canvas(point: Vec2) -> Vec2 {
    let window = vec2(screen_width(), screen_height());
    (point - window / 2.0) / scale() + vec2(WIDTH, HEIGHT) / 2.0
}

/// Covers anything drawn outside the canvas when the window has another shape.
pub fn end_frame() {
    const FAR: f32 = 10_000.0;
    let bar = Color::new(0.02, 0.02, 0.04, 1.0);
    draw_rectangle(-FAR, -FAR, FAR, 2.0 * FAR, bar);
    draw_rectangle(WIDTH, -FAR, FAR, 2.0 * FAR, bar);
    draw_rectangle(0.0, -FAR, WIDTH, FAR, bar);
    draw_rectangle(0.0, HEIGHT, WIDTH, FAR, bar);
}

/// Draws text with its baseline at `y`. Glyphs are rasterised at window
/// resolution so they stay sharp when the canvas is scaled.
pub fn text(s: &str, x: f32, y: f32, size: f32, color: Color) {
    let k = scale();
    let font_size = (size * k).round().max(1.0);
    draw_text_ex(
        s,
        x,
        y,
        TextParams {
            font_size: font_size as u16,
            font_scale: size / font_size,
            color,
            ..Default::default()
        },
    );
}

pub fn text_width(s: &str, size: f32) -> f32 {
    measure_text(s, None, size as u16, 1.0).width
}

pub fn text_centered(s: &str, cx: f32, y: f32, size: f32, color: Color) {
    text(s, cx - text_width(s, size) / 2.0, y, size, color);
}

/// A circle that looks round at any size, unlike macroquad's own.
pub fn big_circle(x: f32, y: f32, r: f32, color: Color) {
    draw_poly(x, y, 72, r, 0.0, color);
}

/// The bar above every game.
pub fn top_bar(name: &str, info: &str, score: u32, best: u32) {
    draw_rectangle(0.0, 0.0, WIDTH, TOP, PANEL);
    text(name, 16.0, 27.0, 26.0, ACCENT);
    text_centered(info, WIDTH / 2.0, 26.0, 22.0, TEXT);
    let right = format!("Score {score}   Best {best}");
    text(
        &right,
        WIDTH - 16.0 - text_width(&right, 22.0),
        26.0,
        22.0,
        TEXT,
    );
}

/// Dims the play area and shows a message on top of it.
pub fn overlay(title: &str, hint: &str) {
    draw_rectangle(
        0.0,
        TOP,
        WIDTH,
        HEIGHT - TOP,
        Color::new(0.02, 0.02, 0.05, 0.78),
    );
    text_centered(title, WIDTH / 2.0, 300.0, 60.0, TEXT);
    text_centered(hint, WIDTH / 2.0, 345.0, 24.0, MUTED);
}
