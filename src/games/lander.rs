use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

/// Horizontal distance between points of the ground.
const STEP: f32 = 20.0;
const POINTS: usize = (ui::WIDTH / STEP) as usize + 1;
const HIGHEST: f32 = 330.0;
const LOWEST: f32 = ui::HEIGHT - 30.0;

const THRUST: f32 = 78.0;
const TURN_SPEED: f32 = 2.0;
const MAX_TILT: f32 = 1.4;
const FULL_TANK: f32 = 100.0;
const BURN_RATE: f32 = 8.0;

// Distance from the middle of the ship to its feet.
const FEET_X: f32 = 11.0;
const FEET_Y: f32 = 14.0;

// The most a landing can take.
const SAFE_DOWN: f32 = 42.0;
const SAFE_SIDEWAYS: f32 = 18.0;
const SAFE_TILT: f32 = 0.2;

const RESULT_TIME: f32 = 2.0;

const RED: Color = Color::new(0.95, 0.38, 0.36, 1.0);
const GREEN: Color = Color::new(0.42, 0.84, 0.50, 1.0);

struct Pad {
    /// First and last ground point.
    from: usize,
    to: usize,
    multiplier: u32,
}

impl Pad {
    fn left(&self) -> f32 {
        self.from as f32 * STEP
    }

    fn right(&self) -> f32 {
        self.to as f32 * STEP
    }
}

/// What the ship is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Flying,
    Landed { points: u32 },
    Crashed { reason: &'static str },
}

pub struct Lander {
    pos: Vec2,
    vel: Vec2,
    /// Radians clockwise from upright.
    tilt: f32,
    fuel: f32,
    burning: bool,
    ground: [f32; POINTS],
    pads: Vec<Pad>,
    phase: Phase,
    /// Time left showing how a flight ended.
    timer: f32,
    level: u32,
    ships: u32,
    score: u32,
    status: Status,
}

impl Default for Lander {
    fn default() -> Self {
        Self::new()
    }
}

impl Lander {
    pub fn new() -> Self {
        let mut game = Self {
            pos: Vec2::ZERO,
            vel: Vec2::ZERO,
            tilt: 0.0,
            fuel: 0.0,
            burning: false,
            ground: [LOWEST; POINTS],
            pads: Vec::new(),
            phase: Phase::Flying,
            timer: 0.0,
            level: 1,
            ships: 3,
            score: 0,
            status: Status::Playing,
        };
        game.build_ground();
        game.start_flight();
        game
    }

    fn build_ground(&mut self) {
        let mut y = gen_range(HIGHEST, LOWEST);
        for point in &mut self.ground {
            *point = y;
            y = (y + gen_range(-48.0, 48.0)).clamp(HIGHEST, LOWEST);
        }
        // One pad in each third of the ground. Narrow pads are worth more.
        let mut pads = [(4, 1), (3, 2), (2, 4)];
        for i in (1..pads.len()).rev() {
            pads.swap(i, gen_range(0, i + 1));
        }
        let third = (POINTS - 1) / pads.len();
        self.pads.clear();
        for (i, (width, multiplier)) in pads.into_iter().enumerate() {
            let from = i * third + gen_range(1, third - width);
            let to = from + width;
            let y = self.ground[from];
            self.ground[from..=to].fill(y);
            self.pads.push(Pad {
                from,
                to,
                multiplier,
            });
        }
    }

    fn start_flight(&mut self) {
        self.pos = vec2(gen_range(120.0, ui::WIDTH - 120.0), ui::TOP + 50.0);
        // Drift towards the middle.
        let speed = gen_range(15.0, 35.0);
        self.vel = vec2((ui::WIDTH / 2.0 - self.pos.x).signum() * speed, 0.0);
        self.tilt = 0.0;
        self.fuel = FULL_TANK;
        self.burning = false;
        self.phase = Phase::Flying;
    }

    fn gravity(&self) -> f32 {
        (24.0 + 2.0 * self.level as f32).min(46.0)
    }

    /// Height of the ground at `x`.
    fn ground_at(&self, x: f32) -> f32 {
        let at = (x / STEP).clamp(0.0, (POINTS - 1) as f32);
        let i = (at as usize).min(POINTS - 2);
        let t = at - i as f32;
        self.ground[i] * (1.0 - t) + self.ground[i + 1] * t
    }

    fn fly(&mut self, input: &Input, dt: f32) {
        let turn = input.right as i32 as f32 - input.left as i32 as f32;
        self.tilt = (self.tilt + turn * TURN_SPEED * dt).clamp(-MAX_TILT, MAX_TILT);
        self.burning = input.up && self.fuel > 0.0;
        if self.burning {
            self.fuel = (self.fuel - BURN_RATE * dt).max(0.0);
            self.vel += vec2(self.tilt.sin(), -self.tilt.cos()) * THRUST * dt;
        }
        self.vel.y += self.gravity() * dt;
        self.pos += self.vel * dt;

        // The edges of the screen stop the ship.
        let min = vec2(FEET_X, ui::TOP + FEET_Y);
        let max = vec2(ui::WIDTH - FEET_X, ui::HEIGHT);
        let inside = self.pos.clamp(min, max);
        if inside.x != self.pos.x {
            self.vel.x = 0.0;
        }
        if inside.y != self.pos.y {
            self.vel.y = 0.0;
        }
        self.pos = inside;
    }

    /// How the flight ends if the ship touches the ground here.
    fn touch_down(&self) -> Phase {
        let (left, right) = (self.pos.x - FEET_X, self.pos.x + FEET_X);
        let pad = self
            .pads
            .iter()
            .find(|p| p.left() <= left && right <= p.right());
        let reason = match pad {
            None => "Missed the pad",
            _ if self.vel.y > SAFE_DOWN => "Too fast",
            _ if self.vel.x.abs() > SAFE_SIDEWAYS => "Drifting sideways",
            _ if self.tilt.abs() > SAFE_TILT => "Not upright",
            Some(pad) => {
                let points = (100 + self.fuel as u32) * pad.multiplier;
                return Phase::Landed { points };
            }
        };
        Phase::Crashed { reason }
    }

    fn check_ground(&mut self) {
        let touching = [-FEET_X, 0.0, FEET_X]
            .iter()
            .any(|dx| self.pos.y + FEET_Y >= self.ground_at(self.pos.x + dx));
        if !touching {
            return;
        }
        self.phase = self.touch_down();
        self.timer = RESULT_TIME;
        self.burning = false;
        match self.phase {
            Phase::Landed { points } => {
                self.score += points;
                self.tilt = 0.0;
                self.pos.y = self.ground_at(self.pos.x) - FEET_Y;
            }
            _ => self.ships -= 1,
        }
    }

    fn draw_ship(&self) {
        let turn = Vec2::from_angle(self.tilt);
        let at = |x: f32, y: f32| self.pos + turn.rotate(vec2(x, y));
        let line = |a: Vec2, b: Vec2| draw_line(a.x, a.y, b.x, b.y, 2.5, ui::TEXT);
        if self.burning {
            let length = 24.0 + gen_range(0.0, 10.0);
            draw_triangle(at(-5.0, 7.0), at(5.0, 7.0), at(0.0, length), ui::ACCENT);
        }
        for side in [-1.0, 1.0] {
            line(at(side * 6.0, 4.0), at(side * FEET_X, FEET_Y));
            line(at(side * (FEET_X - 4.0), FEET_Y), at(side * (FEET_X + 3.0), FEET_Y));
        }
        let body = Color::new(0.70, 0.75, 0.86, 1.0);
        draw_triangle(at(-9.0, 7.0), at(9.0, 7.0), at(9.0, 0.0), body);
        draw_triangle(at(-9.0, 7.0), at(9.0, 0.0), at(-9.0, 0.0), body);
        let cabin = at(0.0, -5.0);
        draw_circle(cabin.x, cabin.y, 8.0, body);
        draw_circle(cabin.x, cabin.y, 4.0, Color::new(0.25, 0.50, 0.80, 1.0));
    }

    /// Speed, tilt and fuel, green when safe to land.
    fn draw_gauges(&self) {
        let color = |safe| if safe { GREEN } else { RED };
        let (down, sideways) = (self.vel.y, self.vel.x.abs());
        let tilt = self.tilt.abs();
        for (i, (text, color)) in [
            (format!("Down     {:>3.0}", down.max(0.0)), color(down <= SAFE_DOWN)),
            (format!("Sideways {sideways:>3.0}"), color(sideways <= SAFE_SIDEWAYS)),
            (format!("Tilt     {:>3.0}", tilt.to_degrees()), color(tilt <= SAFE_TILT)),
        ]
        .into_iter()
        .enumerate()
        {
            ui::text(&text, 16.0, ui::TOP + 26.0 + i as f32 * 20.0, 20.0, color);
        }
        let (x, y, w) = (ui::WIDTH - 176.0, ui::TOP + 14.0, 160.0);
        let left = self.fuel / FULL_TANK;
        ui::text("Fuel", x - 48.0, y + 12.0, 20.0, ui::TEXT);
        draw_rectangle(x, y, w, 14.0, ui::PANEL);
        draw_rectangle(x, y, w * left, 14.0, if left > 0.25 { ui::ACCENT } else { RED });
    }
}

impl Game for Lander {
    fn update(&mut self, input: &Input, dt: f32) {
        if self.phase == Phase::Flying {
            self.fly(input, dt);
            self.check_ground();
            return;
        }
        self.timer -= dt;
        if self.timer > 0.0 {
            return;
        }
        if self.ships == 0 {
            self.status = Status::Lost;
            return;
        }
        if matches!(self.phase, Phase::Landed { .. }) {
            self.level += 1;
            self.build_ground();
        }
        self.start_flight();
    }

    fn draw(&self) {
        for i in 0..70 {
            // Stars at fixed, scattered positions.
            let x = (i * 197 % 800) as f32;
            let y = ui::TOP + (i * 113 % 540) as f32;
            draw_rectangle(x, y, 2.0, 2.0, ui::LINE);
        }
        let rock = Color::new(0.24, 0.25, 0.32, 1.0);
        for (i, pair) in self.ground.windows(2).enumerate() {
            let a = vec2(i as f32 * STEP, pair[0]);
            let b = vec2((i + 1) as f32 * STEP, pair[1]);
            let (below_a, below_b) = (vec2(a.x, ui::HEIGHT), vec2(b.x, ui::HEIGHT));
            draw_triangle(a, b, below_a, rock);
            draw_triangle(b, below_a, below_b, rock);
            draw_line(a.x, a.y, b.x, b.y, 2.5, ui::MUTED);
        }
        for pad in &self.pads {
            let y = self.ground[pad.from];
            draw_rectangle(pad.left(), y - 2.0, pad.right() - pad.left(), 6.0, GREEN);
            let cx = (pad.left() + pad.right()) / 2.0;
            ui::text_centered(&format!("x{}", pad.multiplier), cx, y + 23.0, 22.0, GREEN);
        }

        if let Phase::Crashed { .. } = self.phase {
            // Pieces fly apart and fade.
            let t = 1.0 - (self.timer / RESULT_TIME).clamp(0.0, 1.0);
            for i in 0..14 {
                let dir = Vec2::from_angle(i as f32 * 2.4);
                let p = self.pos + dir * t * (40.0 + (i % 5) as f32 * 14.0);
                let color = Color::new(0.98, 0.60, 0.30, 1.0 - t);
                draw_circle(p.x, p.y, 5.0 - (i % 3) as f32, color);
            }
        } else {
            self.draw_ship();
        }
        self.draw_gauges();

        let (title, detail, color) = match self.phase {
            Phase::Flying => return,
            Phase::Landed { points } => ("Landed!", format!("+{points}"), GREEN),
            Phase::Crashed { reason } => ("Crashed", reason.to_string(), RED),
        };
        ui::text_centered(title, ui::WIDTH / 2.0, 190.0, 44.0, color);
        ui::text_centered(&detail, ui::WIDTH / 2.0, 222.0, 26.0, ui::TEXT);
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        format!("Level {}   Ships {}", self.level, self.ships)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A ship just above the middle of a pad, sinking slowly.
    fn above_pad(pad: usize) -> Lander {
        let mut g = Lander::new();
        let p = &g.pads[pad];
        g.pos = vec2((p.left() + p.right()) / 2.0, g.ground[p.from] - FEET_Y - 1.0);
        g.vel = vec2(0.0, 20.0);
        g
    }

    fn settle(g: &mut Lander) {
        for _ in 0..10 {
            if g.phase == Phase::Flying {
                g.update(&Input::default(), DT);
            }
        }
    }

    #[test]
    fn pads_are_flat_apart_and_inside_the_screen() {
        for _ in 0..500 {
            let g = Lander::new();
            assert_eq!(g.pads.len(), 3);
            for pad in &g.pads {
                let flat = &g.ground[pad.from..=pad.to];
                assert!(flat.iter().all(|&y| y == flat[0]));
            }
            assert!(g.pads.windows(2).all(|p| p[0].to < p[1].from));
        }
    }

    #[test]
    fn a_gentle_landing_scores_by_pad() {
        for i in 0..3 {
            let mut g = above_pad(i);
            settle(&mut g);
            let expected = 200 * g.pads[i].multiplier;
            assert_eq!(g.phase, Phase::Landed { points: expected });
            assert_eq!((g.score, g.ships), (expected, 3));
        }
    }

    #[test]
    fn rough_landings_crash() {
        let crash = |change: fn(&mut Lander)| {
            let mut g = above_pad(0);
            change(&mut g);
            settle(&mut g);
            assert_eq!(g.ships, 2);
            g.phase
        };
        let reason = |reason| Phase::Crashed { reason };
        assert_eq!(crash(|g| g.vel.y = 90.0), reason("Too fast"));
        assert_eq!(crash(|g| g.vel.x = 25.0), reason("Drifting sideways"));
        assert_eq!(crash(|g| g.tilt = 0.5), reason("Not upright"));
        assert_eq!(crash(|g| g.pos.x = g.pads[0].left()), reason("Missed the pad"));
    }

    #[test]
    fn doing_nothing_loses_every_ship() {
        let mut g = Lander::new();
        for _ in 0..60 * 60 {
            if g.status == Status::Playing {
                g.update(&Input::default(), DT);
            }
        }
        assert_eq!((g.status, g.ships, g.score), (Status::Lost, 0, 0));
    }

    #[test]
    fn a_steady_pilot_can_land_many_times() {
        let mut g = Lander::new();
        while g.status == Status::Playing && g.level < 8 {
            let nearest = g
                .pads
                .iter()
                .map(|p| (p.left() + p.right()) / 2.0 - g.pos.x)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap();
            // Fly level until above the pad, then sink.
            let sideways = (nearest * 0.5).clamp(-40.0, 40.0);
            let tilt = ((sideways - g.vel.x) * 0.04).clamp(-0.5, 0.5);
            let low = g.ground_at(g.pos.x) - g.pos.y < 70.0;
            let down = match (nearest.abs() < 12.0, low) {
                (false, _) => 4.0,
                (true, true) => 28.0,
                (true, false) => 60.0,
            };
            let input = Input {
                left: g.tilt > tilt + 0.03,
                right: g.tilt < tilt - 0.03,
                up: g.vel.y > down,
                ..Default::default()
            };
            g.update(&input, DT);
        }
        assert_eq!(g.level, 8, "lost all ships on level {}", g.level);
    }
}
