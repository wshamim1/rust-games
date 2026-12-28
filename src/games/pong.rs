use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const PADDLE_W: f32 = 12.0;
const PADDLE_H: f32 = 90.0;
const MARGIN: f32 = 30.0;
const PLAYER_SPEED: f32 = 480.0;
const CPU_SPEED: f32 = 290.0;

const RADIUS: f32 = 7.0;
const START_SPEED: f32 = 380.0;
const SPEED_UP: f32 = 25.0;
const MAX_SPEED: f32 = 760.0;
const SERVE_DELAY: f32 = 0.9;
const GOAL: u32 = 7;

const CPU_COLOR: Color = Color::new(0.94, 0.38, 0.42, 1.0);
const PLAYER_COLOR: Color = Color::new(0.35, 0.85, 0.95, 1.0);

pub struct Pong {
    /// Vertical centers of the paddles.
    player: f32,
    cpu: f32,
    /// Where on its paddle the computer tries to hit the ball.
    cpu_aim: f32,
    ball: Vec2,
    vel: Vec2,
    /// Seconds until the ball starts moving.
    serve: f32,
    points: [u32; 2],
    score: u32,
}

impl Default for Pong {
    fn default() -> Self {
        Self::new()
    }
}

fn move_paddle(y: f32, delta: f32) -> f32 {
    let half = PADDLE_H / 2.0;
    (y + delta).clamp(ui::TOP + half, ui::HEIGHT - half)
}

fn middle() -> Vec2 {
    vec2(ui::WIDTH / 2.0, (ui::TOP + ui::HEIGHT) / 2.0)
}

impl Pong {
    pub fn new() -> Self {
        let mut game = Self {
            player: middle().y,
            cpu: middle().y,
            cpu_aim: 0.0,
            ball: Vec2::ZERO,
            vel: Vec2::ZERO,
            serve: 0.0,
            points: [0, 0],
            score: 0,
        };
        game.serve_towards(1.0);
        game
    }

    /// Resets the ball. `side` is -1 for the player and 1 for the computer.
    fn serve_towards(&mut self, side: f32) {
        let angle: f32 = gen_range(-0.5, 0.5);
        self.ball = middle();
        self.vel = vec2(angle.cos() * side, angle.sin()) * START_SPEED;
        self.serve = SERVE_DELAY;
    }

    /// Sends the ball back from a paddle. Hits near the ends leave steeper.
    fn bounce(&mut self, paddle: f32, side: f32) {
        let offset = ((self.ball.y - paddle) / (PADDLE_H / 2.0)).clamp(-1.0, 1.0);
        let angle = offset * 50f32.to_radians();
        let speed = (self.vel.length() + SPEED_UP).min(MAX_SPEED);
        self.vel = vec2(angle.cos() * side, angle.sin()) * speed;
    }

    fn move_ball(&mut self, dt: f32) {
        self.ball += self.vel * dt;
        if self.ball.y < ui::TOP + RADIUS {
            self.ball.y = ui::TOP + RADIUS;
            self.vel.y = self.vel.y.abs();
        } else if self.ball.y > ui::HEIGHT - RADIUS {
            self.ball.y = ui::HEIGHT - RADIUS;
            self.vel.y = -self.vel.y.abs();
        }

        let reach = PADDLE_H / 2.0 + RADIUS;
        let left = MARGIN + PADDLE_W;
        let right = ui::WIDTH - left;
        if self.vel.x < 0.0
            && (MARGIN..left + RADIUS).contains(&self.ball.x)
            && (self.ball.y - self.player).abs() < reach
        {
            self.ball.x = left + RADIUS;
            self.bounce(self.player, 1.0);
            self.score += 10;
            self.cpu_aim = gen_range(-0.45, 0.45) * PADDLE_H;
        } else if self.vel.x > 0.0
            && (right - RADIUS..ui::WIDTH - MARGIN).contains(&self.ball.x)
            && (self.ball.y - self.cpu).abs() < reach
        {
            self.ball.x = right - RADIUS;
            self.bounce(self.cpu, -1.0);
        }
    }
}

impl Game for Pong {
    fn update(&mut self, input: &Input, dt: f32) {
        let dir = input.down as i32 - input.up as i32;
        self.player = move_paddle(self.player, dir as f32 * PLAYER_SPEED * dt);

        // The computer chases the ball, and drifts back to the middle otherwise.
        let target = if self.vel.x > 0.0 {
            self.ball.y + self.cpu_aim
        } else {
            middle().y
        };
        let step = CPU_SPEED * dt;
        self.cpu = move_paddle(self.cpu, (target - self.cpu).clamp(-step, step));

        if self.serve > 0.0 {
            self.serve -= dt;
            return;
        }
        // Small steps stop a fast ball from passing through a paddle.
        let steps = (self.vel.length() * dt / RADIUS).ceil().max(1.0);
        for _ in 0..steps as u32 {
            self.move_ball(dt / steps);
        }
        if self.ball.x < -RADIUS {
            self.points[1] += 1;
            self.serve_towards(-1.0);
        } else if self.ball.x > ui::WIDTH + RADIUS {
            self.points[0] += 1;
            self.score += 100;
            self.serve_towards(1.0);
        }
    }

    fn draw(&self) {
        let mut y = ui::TOP + 10.0;
        while y < ui::HEIGHT {
            draw_rectangle(ui::WIDTH / 2.0 - 2.0, y, 4.0, 16.0, ui::LINE);
            y += 30.0;
        }
        for (points, x) in self.points.iter().zip([0.35, 0.65]) {
            let x = ui::WIDTH * x;
            ui::text_centered(&points.to_string(), x, 130.0, 80.0, ui::LINE);
        }
        let top = |center: f32| center - PADDLE_H / 2.0;
        let right = ui::WIDTH - MARGIN - PADDLE_W;
        draw_rectangle(MARGIN, top(self.player), PADDLE_W, PADDLE_H, PLAYER_COLOR);
        draw_rectangle(right, top(self.cpu), PADDLE_W, PADDLE_H, CPU_COLOR);
        draw_circle(self.ball.x, self.ball.y, RADIUS, ui::ACCENT);
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        if self.points[0] >= GOAL {
            Status::Won
        } else if self.points[1] >= GOAL {
            Status::Lost
        } else {
            Status::Playing
        }
    }

    fn info(&self) -> String {
        format!("You {} : {} CPU", self.points[0], self.points[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Plays a match with a player that follows the ball, aiming off-center.
    fn play(aim: f32) -> Pong {
        let mut g = Pong::new();
        for _ in 0..60 * 60 * 20 {
            if g.status() != Status::Playing {
                break;
            }
            let gap = g.ball.y + aim - g.player;
            let input = Input {
                up: gap < -5.0,
                down: gap > 5.0,
                ..Default::default()
            };
            g.update(&input, DT);
        }
        g
    }

    #[test]
    fn computer_can_be_beaten_with_angled_shots() {
        assert_eq!(play(40.0).status(), Status::Won);
    }

    #[test]
    fn doing_nothing_loses() {
        let mut g = Pong::new();
        g.player = move_paddle(0.0, 0.0);
        for _ in 0..60 * 60 * 5 {
            if g.status() == Status::Playing {
                g.update(&Input::default(), DT);
            }
        }
        assert_eq!(g.status(), Status::Lost);
    }

    #[test]
    fn paddle_returns_the_ball_faster() {
        let mut g = Pong::new();
        g.ball = vec2(MARGIN + PADDLE_W + RADIUS, g.player);
        g.vel = vec2(-START_SPEED, 0.0);
        g.move_ball(DT / 4.0);
        assert!(g.vel.x > START_SPEED);
        assert_eq!(g.score, 10);
    }
}
