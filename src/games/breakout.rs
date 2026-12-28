use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const COLS: usize = 10;
const ROWS: usize = 6;
const BRICK_W: f32 = 74.0;
const BRICK_H: f32 = 22.0;
const GAP: f32 = 4.0;
const BRICKS_TOP: f32 = ui::TOP + 50.0;

const PADDLE_W: f32 = 110.0;
const PADDLE_H: f32 = 14.0;
const PADDLE_Y: f32 = ui::HEIGHT - 40.0;
const PADDLE_SPEED: f32 = 620.0;

const RADIUS: f32 = 7.0;
const BASE_SPEED: f32 = 340.0;
const MAX_SPEED: f32 = 640.0;

const ROW_COLORS: [Color; ROWS] = [
    Color::new(0.94, 0.33, 0.37, 1.0),
    Color::new(0.97, 0.55, 0.27, 1.0),
    Color::new(0.98, 0.80, 0.32, 1.0),
    Color::new(0.38, 0.82, 0.47, 1.0),
    Color::new(0.30, 0.68, 0.95, 1.0),
    Color::new(0.62, 0.48, 0.95, 1.0),
];

pub struct Breakout {
    /// Center of the paddle.
    paddle: f32,
    ball: Vec2,
    vel: Vec2,
    /// The ball rests on the paddle until launched.
    held: bool,
    bricks: [[bool; COLS]; ROWS],
    lives: u32,
    level: u32,
    score: u32,
}

impl Default for Breakout {
    fn default() -> Self {
        Self::new()
    }
}

fn brick_rect(row: usize, col: usize) -> Rect {
    let total = COLS as f32 * (BRICK_W + GAP) - GAP;
    Rect::new(
        (ui::WIDTH - total) / 2.0 + col as f32 * (BRICK_W + GAP),
        BRICKS_TOP + row as f32 * (BRICK_H + GAP),
        BRICK_W,
        BRICK_H,
    )
}

/// If a circle overlaps `rect`, returns the direction and distance to push it out.
fn overlap(center: Vec2, radius: f32, rect: Rect) -> Option<(Vec2, f32)> {
    let nearest = vec2(
        center.x.clamp(rect.left(), rect.right()),
        center.y.clamp(rect.top(), rect.bottom()),
    );
    let delta = center - nearest;
    let dist = delta.length();
    if dist >= radius {
        return None;
    }
    if dist > 0.0 {
        return Some((delta / dist, radius - dist));
    }
    // The center is inside: leave through the closest side.
    [
        (vec2(-1.0, 0.0), center.x - rect.left()),
        (vec2(1.0, 0.0), rect.right() - center.x),
        (vec2(0.0, -1.0), center.y - rect.top()),
        (vec2(0.0, 1.0), rect.bottom() - center.y),
    ]
    .into_iter()
    .min_by(|a, b| a.1.total_cmp(&b.1))
    .map(|(normal, depth)| (normal, depth + radius))
}

impl Breakout {
    pub fn new() -> Self {
        let mut game = Self {
            paddle: ui::WIDTH / 2.0,
            ball: Vec2::ZERO,
            vel: Vec2::ZERO,
            held: true,
            bricks: [[true; COLS]; ROWS],
            lives: 3,
            level: 1,
            score: 0,
        };
        game.hold_ball();
        game
    }

    fn hold_ball(&mut self) {
        self.held = true;
        self.vel = Vec2::ZERO;
        self.ball = vec2(self.paddle, PADDLE_Y - RADIUS - 1.0);
    }

    fn launch_speed(&self) -> f32 {
        (BASE_SPEED + 40.0 * (self.level - 1) as f32).min(MAX_SPEED)
    }

    fn move_ball(&mut self, dt: f32) {
        self.ball += self.vel * dt;

        if self.ball.x < RADIUS {
            self.ball.x = RADIUS;
            self.vel.x = self.vel.x.abs();
        } else if self.ball.x > ui::WIDTH - RADIUS {
            self.ball.x = ui::WIDTH - RADIUS;
            self.vel.x = -self.vel.x.abs();
        }
        if self.ball.y < ui::TOP + RADIUS {
            self.ball.y = ui::TOP + RADIUS;
            self.vel.y = self.vel.y.abs();
        }

        let paddle = Rect::new(self.paddle - PADDLE_W / 2.0, PADDLE_Y, PADDLE_W, PADDLE_H);
        if self.vel.y > 0.0 && overlap(self.ball, RADIUS, paddle).is_some() {
            // Where the ball lands on the paddle sets its angle.
            let offset = ((self.ball.x - self.paddle) / (PADDLE_W / 2.0)).clamp(-1.0, 1.0);
            let angle = offset * 60f32.to_radians();
            self.vel = vec2(angle.sin(), -angle.cos()) * self.vel.length();
            self.ball.y = PADDLE_Y - RADIUS;
        }

        self.hit_brick();
    }

    /// Breaks at most one brick: the one the ball overlaps the most.
    fn hit_brick(&mut self) {
        let mut best: Option<(usize, usize, Vec2, f32)> = None;
        for row in 0..ROWS {
            for col in 0..COLS {
                if !self.bricks[row][col] {
                    continue;
                }
                if let Some((normal, depth)) = overlap(self.ball, RADIUS, brick_rect(row, col))
                    && best.is_none_or(|b| depth > b.3)
                {
                    best = Some((row, col, normal, depth));
                }
            }
        }
        let Some((row, col, normal, depth)) = best else {
            return;
        };
        self.bricks[row][col] = false;
        self.score += (ROWS - row) as u32 * 10;
        self.ball += normal * depth;
        // Reflect off the dominant axis so corner hits stay predictable.
        if normal.x.abs() > normal.y.abs() {
            self.vel.x = self.vel.x.abs() * normal.x.signum();
        } else {
            self.vel.y = self.vel.y.abs() * normal.y.signum();
        }
        let speed = (self.vel.length() + 3.0).min(MAX_SPEED);
        self.vel = self.vel.normalize() * speed;

        if self.bricks.iter().flatten().all(|&b| !b) {
            self.level += 1;
            self.bricks = [[true; COLS]; ROWS];
            self.hold_ball();
        }
    }
}

impl Game for Breakout {
    fn update(&mut self, input: &Input, dt: f32) {
        let dir = input.right as i32 - input.left as i32;
        let half = PADDLE_W / 2.0;
        self.paddle =
            (self.paddle + dir as f32 * PADDLE_SPEED * dt).clamp(half, ui::WIDTH - half);

        if self.held {
            self.hold_ball();
            if !input.fire_pressed {
                return;
            }
            self.held = false;
            let angle: f32 = gen_range(-0.5, 0.5);
            self.vel = vec2(angle.sin(), -angle.cos()) * self.launch_speed();
        }

        // Small steps stop a fast ball from passing through bricks.
        let steps = (self.vel.length() * dt / (RADIUS / 2.0)).ceil().max(1.0);
        for _ in 0..steps as u32 {
            self.move_ball(dt / steps);
            if self.held {
                return;
            }
        }

        if self.ball.y > ui::HEIGHT + RADIUS {
            self.lives -= 1;
            self.hold_ball();
        }
    }

    fn draw(&self) {
        for (row, bricks) in self.bricks.iter().enumerate() {
            for (col, _) in bricks.iter().enumerate().filter(|(_, alive)| **alive) {
                let r = brick_rect(row, col);
                draw_rectangle(r.x, r.y, r.w, r.h, ROW_COLORS[row]);
                draw_rectangle(r.x, r.y, r.w, 4.0, Color::new(1.0, 1.0, 1.0, 0.25));
            }
        }
        let left = self.paddle - PADDLE_W / 2.0;
        let r = PADDLE_H / 2.0;
        draw_rectangle(left + r, PADDLE_Y, PADDLE_W - PADDLE_H, PADDLE_H, ui::TEXT);
        draw_circle(left + r, PADDLE_Y + r, r, ui::TEXT);
        draw_circle(left + PADDLE_W - r, PADDLE_Y + r, r, ui::TEXT);
        draw_circle(self.ball.x, self.ball.y, RADIUS, ui::ACCENT);

        if self.held && self.lives > 0 {
            ui::text_centered("Press Space to launch", ui::WIDTH / 2.0, 400.0, 26.0, ui::MUTED);
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        if self.lives == 0 {
            Status::Lost
        } else {
            Status::Playing
        }
    }

    fn info(&self) -> String {
        format!("Level {}   Lives {}", self.level, self.lives)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn ball_waits_for_launch() {
        let mut g = Breakout::new();
        g.update(&Input::default(), DT);
        assert!(g.held);
        g.update(&Input { fire_pressed: true, ..Default::default() }, DT);
        assert!(!g.held && g.vel.y < 0.0);
    }

    #[test]
    fn brick_breaks_and_ball_bounces_down() {
        let mut g = Breakout::new();
        let r = brick_rect(ROWS - 1, 4);
        g.held = false;
        g.ball = vec2(r.x + r.w / 2.0, r.bottom() + RADIUS - 1.0);
        g.vel = vec2(0.0, -300.0);
        g.hit_brick();
        assert!(!g.bricks[ROWS - 1][4]);
        assert!(g.vel.y > 0.0);
        assert_eq!(g.score, 10);
    }

    #[test]
    fn three_misses_end_the_game() {
        let mut g = Breakout::new();
        for _ in 0..3 {
            assert_eq!(g.status(), Status::Playing);
            g.held = false;
            g.ball = vec2(20.0, ui::HEIGHT + RADIUS);
            g.vel = vec2(0.0, 300.0);
            g.update(&Input::default(), DT);
        }
        assert_eq!(g.status(), Status::Lost);
    }

    #[test]
    fn clearing_the_last_brick_starts_the_next_level() {
        let mut g = Breakout::new();
        g.bricks = [[false; COLS]; ROWS];
        g.bricks[0][0] = true;
        let r = brick_rect(0, 0);
        g.held = false;
        g.vel = vec2(0.0, -300.0);
        g.ball = vec2(r.x + 10.0, r.bottom() + 1.0);
        g.hit_brick();
        assert_eq!(g.level, 2);
        assert!(g.held && g.bricks.iter().flatten().all(|&b| b));
    }
}
