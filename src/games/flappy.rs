use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const BIRD_X: f32 = 220.0;
const RADIUS: f32 = 14.0;
const GRAVITY: f32 = 1250.0;
const FLAP: f32 = -390.0;

const PIPE_W: f32 = 70.0;
const PIPE_SPACING: f32 = 270.0;
const GROUND: f32 = ui::HEIGHT - 30.0;

struct Pipe {
    x: f32,
    /// Center and height of the opening.
    gap: f32,
    size: f32,
    passed: bool,
}

impl Pipe {
    fn rects(&self) -> [Rect; 2] {
        let top = self.gap - self.size / 2.0;
        let bottom = self.gap + self.size / 2.0;
        [
            Rect::new(self.x, ui::TOP, PIPE_W, top - ui::TOP),
            Rect::new(self.x, bottom, PIPE_W, GROUND - bottom),
        ]
    }
}

pub struct Flappy {
    y: f32,
    vel: f32,
    /// The bird hovers until the first flap.
    started: bool,
    pipes: Vec<Pipe>,
    travelled: f32,
    score: u32,
    status: Status,
}

impl Default for Flappy {
    fn default() -> Self {
        Self::new()
    }
}

fn touches(center: Vec2, rect: &Rect) -> bool {
    let nearest = vec2(
        center.x.clamp(rect.left(), rect.right()),
        center.y.clamp(rect.top(), rect.bottom()),
    );
    // Slightly forgiving, so near misses count as misses.
    center.distance(nearest) < RADIUS - 2.0
}

impl Flappy {
    pub fn new() -> Self {
        let mut game = Self {
            y: 280.0,
            vel: 0.0,
            started: false,
            pipes: Vec::new(),
            travelled: 0.0,
            score: 0,
            status: Status::Playing,
        };
        for i in 0..4 {
            game.add_pipe(620.0 + i as f32 * PIPE_SPACING);
        }
        game
    }

    fn add_pipe(&mut self, x: f32) {
        // Openings shrink as the score rises.
        let size = (175.0 - self.score as f32 * 1.5).max(125.0);
        let margin = size / 2.0 + 50.0;
        self.pipes.push(Pipe {
            x,
            gap: gen_range(ui::TOP + margin, GROUND - margin),
            size,
            passed: false,
        });
    }

    fn speed(&self) -> f32 {
        (180.0 + self.score as f32 * 2.0).min(260.0)
    }
}

impl Game for Flappy {
    fn update(&mut self, input: &Input, dt: f32) {
        if input.fire_pressed || input.up_pressed || input.click {
            self.started = true;
            self.vel = FLAP;
        }
        if !self.started {
            return;
        }
        self.vel += GRAVITY * dt;
        self.y += self.vel * dt;
        if self.y < ui::TOP + RADIUS {
            self.y = ui::TOP + RADIUS;
            self.vel = 0.0;
        }

        let step = self.speed() * dt;
        self.travelled += step;
        for pipe in &mut self.pipes {
            pipe.x -= step;
            if !pipe.passed && pipe.x + PIPE_W < BIRD_X {
                pipe.passed = true;
                self.score += 1;
            }
        }
        if self.pipes[0].x < -PIPE_W {
            self.pipes.remove(0);
            let last = self.pipes[self.pipes.len() - 1].x;
            self.add_pipe(last + PIPE_SPACING);
        }

        let bird = vec2(BIRD_X, self.y);
        let hit = self
            .pipes
            .iter()
            .any(|p| p.rects().iter().any(|r| touches(bird, r)));
        if hit || self.y > GROUND - RADIUS {
            self.status = Status::Lost;
        }
    }

    fn draw(&self) {
        let height = ui::HEIGHT - ui::TOP;
        draw_rectangle(0.0, ui::TOP, ui::WIDTH, height, Color::new(0.09, 0.15, 0.27, 1.0));
        for pipe in &self.pipes {
            let [top, bottom] = pipe.rects();
            let (body, lip) = (
                Color::new(0.28, 0.68, 0.40, 1.0),
                Color::new(0.36, 0.80, 0.49, 1.0),
            );
            for r in [&top, &bottom] {
                draw_rectangle(r.x, r.y, r.w, r.h, body);
            }
            draw_rectangle(pipe.x - 5.0, top.bottom() - 18.0, PIPE_W + 10.0, 18.0, lip);
            draw_rectangle(pipe.x - 5.0, bottom.y, PIPE_W + 10.0, 18.0, lip);
        }
        draw_rectangle(0.0, GROUND, ui::WIDTH, 30.0, Color::new(0.42, 0.33, 0.22, 1.0));
        let mut x = -(self.travelled % 40.0);
        while x < ui::WIDTH {
            draw_rectangle(x, GROUND, 20.0, 6.0, Color::new(0.55, 0.45, 0.30, 1.0));
            x += 40.0;
        }

        let y = self.y;
        draw_circle(BIRD_X, y, RADIUS, ui::ACCENT);
        let wing = if self.vel < 0.0 { 6.0 } else { -4.0 };
        draw_triangle(
            vec2(BIRD_X - 12.0, y),
            vec2(BIRD_X + 2.0, y),
            vec2(BIRD_X - 12.0, y + wing * 1.6),
            Color::new(0.93, 0.60, 0.20, 1.0),
        );
        draw_circle(BIRD_X + 5.0, y - 5.0, 4.0, WHITE);
        draw_circle(BIRD_X + 6.5, y - 5.0, 2.0, BLACK);
        draw_triangle(
            vec2(BIRD_X + 12.0, y - 2.0),
            vec2(BIRD_X + 12.0, y + 6.0),
            vec2(BIRD_X + 22.0, y + 2.0),
            Color::new(0.95, 0.42, 0.28, 1.0),
        );
        if !self.started {
            ui::text_centered("Press Space to flap", ui::WIDTH / 2.0, 180.0, 28.0, ui::TEXT);
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        format!("Pipes {}", self.score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn waits_for_the_first_flap_then_falls() {
        let mut g = Flappy::new();
        g.update(&Input::default(), DT);
        assert_eq!(g.y, 280.0);
        g.started = true;
        for _ in 0..120 {
            if g.status == Status::Playing {
                g.update(&Input::default(), DT);
            }
        }
        assert_eq!(g.status, Status::Lost);
    }

    #[test]
    fn a_steady_player_can_pass_many_pipes() {
        // Flap whenever the bird sinks to the lower part of the next opening.
        let best = (0..10)
            .map(|_| {
                let mut g = Flappy::new();
                while g.status == Status::Playing && g.score < 60 {
                    let next = g.pipes.iter().find(|p| p.x + PIPE_W + RADIUS > BIRD_X);
                    let low = next.map_or(300.0, |p| p.gap + p.size / 2.0 - RADIUS - 16.0);
                    let input = Input {
                        fire_pressed: !g.started || g.y > low,
                        ..Default::default()
                    };
                    g.update(&input, DT);
                }
                g.score
            })
            .max();
        assert!(best >= Some(30), "best run was {best:?}");
    }
}
