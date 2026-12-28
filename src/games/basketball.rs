use macroquad::prelude::*;

use crate::{
    Game, Hand, HandStyle, Input, Status,
    swing::{Flick, HandSwing, Swing},
    ui,
};

// Positions are in meters: x to the right, y up, z away from the player.
const GRAVITY: f32 = 9.8;
const BALL_RADIUS: f32 = 0.12;
/// Height the ball is thrown from.
const HANDS: f32 = 1.3;
const RIM_HEIGHT: f32 = 3.05;
const RIM_RADIUS: f32 = 0.23;
const RIM_THICKNESS: f32 = 0.012;
/// Distance to the middle of the rim.
const HOOP_Z: f32 = 4.2;
const BOARD_Z: f32 = HOOP_Z + RIM_RADIUS + 0.15;
const BOARD_HALF: f32 = 0.9;
const BOARD_BOTTOM: f32 = 2.9;
const BOARD_TOP: f32 = 3.95;

const RIM_BOUNCE: f32 = 0.5;
const BOARD_BOUNCE: f32 = 0.55;
const FLOOR_BOUNCE: f32 = 0.6;
const STEPS: u32 = 8;

/// Upwards and forwards parts of a throw, before its speed.
const ANGLE: (f32, f32) = (0.866, 0.5);
/// How much slower or faster than perfect the weakest and strongest are.
const SPEED_RANGE: f32 = 0.13;
/// Above 1, medium powers differ less, as nobody swings the same way twice.
const SPEED_CURVE: f32 = 2.2;
/// Power that goes in when straight, shown on the gauge.
const GOOD_POWER: (f32, f32) = (0.41, 0.63);
/// Power that goes in off the board.
const BANK_POWER: (f32, f32) = (0.82, 0.90);

const MAX_X: f32 = 1.0;
const MOVE_SPEED: f32 = 1.3;
/// How much a slanted swing turns the ball.
const SWING_GAIN: f32 = 0.06;
const MAX_SLOPE: f32 = 0.12;
/// Seconds for the keyboard's power to go from nothing to full.
const CHARGE_TIME: f32 = 0.9;

const GAME_TIME: f32 = 60.0;
/// Time until the next ball is in hand.
const RELOAD: f32 = 0.45;
const BALL_LIFE: f32 = 4.0;
/// Baskets in a row that make the ball catch fire, for double points.
const HOT_STREAK: u32 = 3;

const ORANGE: Color = Color::new(0.93, 0.50, 0.20, 1.0);
const RED: Color = Color::new(0.93, 0.30, 0.34, 1.0);
const GREEN: Color = Color::new(0.42, 0.84, 0.50, 1.0);

struct Ball {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    touched: bool,
    scored: bool,
    /// Its basket or miss has been counted.
    settled: bool,
    hot: bool,
}

/// Text that floats up where something happened.
struct Note {
    text: String,
    color: Color,
    age: f32,
}

pub struct Basketball {
    /// Where the player stands.
    x: f32,
    hoop_x: f32,
    hoop_vel: f32,
    /// How far the hoop moves to each side, and where it is in its cycle.
    sway: f32,
    phase: f32,
    balls: Vec<Ball>,
    reload: f32,
    /// Time Space has been held.
    charge: Option<f32>,
    last_power: Option<f32>,
    flick: Flick,
    swing: HandSwing,
    hand: Hand,
    time: f32,
    /// Starts with the first throw, so there is time to set up the camera.
    clock: Option<f32>,
    streak: u32,
    baskets: u32,
    notes: Vec<Note>,
    score: u32,
    status: Status,
}

impl Default for Basketball {
    fn default() -> Self {
        Self::new()
    }
}

/// Speed at which a straight throw comes down in the middle of the rim.
fn perfect_speed() -> f32 {
    let (up, forward) = ANGLE;
    let time_squared = 2.0 * (HOOP_Z * up / forward - (RIM_HEIGHT - HANDS)) / GRAVITY;
    // A little long, because the front of the rim is less forgiving.
    1.005 * HOOP_Z / forward / time_squared.sqrt()
}

fn throw_velocity(power: f32, slope: f32) -> Vec3 {
    let off = 2.0 * power - 1.0;
    let change = SPEED_RANGE * off.abs().powf(SPEED_CURVE) * off.signum();
    let speed = perfect_speed() * (1.0 + change);
    let forward = speed * ANGLE.1;
    vec3(slope * forward, speed * ANGLE.0, forward)
}

impl Ball {
    fn new(pos: Vec3, vel: Vec3, hot: bool) -> Self {
        Self {
            pos,
            vel,
            age: 0.0,
            touched: false,
            scored: false,
            settled: false,
            hot,
        }
    }

    fn step(&mut self, hoop_x: f32, hoop_vel: f32, dt: f32) {
        let old = self.pos;
        self.vel.y -= GRAVITY * dt;
        self.pos += self.vel * dt;

        let from_hoop = vec2(self.pos.x - hoop_x, self.pos.z - HOOP_Z);
        if !self.scored {
            if old.y >= RIM_HEIGHT && self.pos.y < RIM_HEIGHT && from_hoop.length() < RIM_RADIUS {
                self.scored = true;
                // The net slows the ball and drops it straight down.
                self.vel = vec3(hoop_vel, self.vel.y.max(-2.5), self.vel.z * 0.15);
            } else {
                self.hit_rim(from_hoop, hoop_x, hoop_vel);
            }
        }
        self.hit_board(old, hoop_x);
        if self.pos.y < BALL_RADIUS && self.vel.y < 0.0 {
            self.pos.y = BALL_RADIUS;
            self.vel.y *= -FLOOR_BOUNCE;
        }
    }

    fn hit_rim(&mut self, from_hoop: Vec2, hoop_x: f32, hoop_vel: f32) {
        let ring = from_hoop.normalize_or(vec2(0.0, -1.0)) * RIM_RADIUS;
        let nearest = vec3(hoop_x + ring.x, RIM_HEIGHT, HOOP_Z + ring.y);
        let away = self.pos - nearest;
        let reach = BALL_RADIUS + RIM_THICKNESS;
        if away.length() >= reach {
            return;
        }
        let normal = away.normalize_or(Vec3::Y);
        self.pos = nearest + normal * reach;
        let closing = (self.vel - vec3(hoop_vel, 0.0, 0.0)).dot(normal);
        if closing < 0.0 {
            self.vel -= normal * closing * (1.0 + RIM_BOUNCE);
            self.touched = true;
        }
    }

    fn hit_board(&mut self, old: Vec3, hoop_x: f32) {
        let face = BOARD_Z - BALL_RADIUS;
        let beside = (self.pos.x - hoop_x).abs() > BOARD_HALF + BALL_RADIUS / 2.0;
        let heights = BOARD_BOTTOM - BALL_RADIUS / 2.0..BOARD_TOP + BALL_RADIUS / 2.0;
        if old.z <= face && self.pos.z > face && !beside && heights.contains(&self.pos.y) {
            self.pos.z = face;
            self.vel.z *= -BOARD_BOUNCE;
            self.touched = true;
        }
    }

    fn is_missed(&self) -> bool {
        // Coming down below the rim, or stuck on it.
        let below = self.vel.y < 0.0 && self.pos.y < RIM_HEIGHT - 0.3;
        !self.scored && (below || self.age > BALL_LIFE)
    }
}

impl Basketball {
    pub fn new() -> Self {
        Self {
            x: 0.0,
            hoop_x: 0.0,
            hoop_vel: 0.0,
            sway: 0.0,
            phase: 0.0,
            balls: Vec::new(),
            reload: 0.0,
            charge: None,
            last_power: None,
            flick: Flick::default(),
            swing: HandSwing::default(),
            hand: Hand::Off,
            time: 0.0,
            clock: None,
            streak: 0,
            baskets: 0,
            notes: Vec::new(),
            score: 0,
            status: Status::Playing,
        }
    }

    fn time_left(&self) -> f32 {
        self.clock.unwrap_or(GAME_TIME)
    }

    fn can_throw(&self) -> bool {
        self.reload <= 0.0 && self.time_left() > 0.0
    }

    fn throw(&mut self, power: f32, slope: f32) {
        if !self.can_throw() {
            return;
        }
        self.clock.get_or_insert(GAME_TIME);
        self.reload = RELOAD;
        self.last_power = Some(power);
        let from = vec3(self.x, HANDS, 0.0);
        let hot = self.streak >= HOT_STREAK;
        let vel = throw_velocity(power, slope);
        self.balls.push(Ball::new(from, vel, hot));
    }

    fn throw_swing(&mut self, swing: Swing) {
        let slope = (SWING_GAIN * swing.lean).clamp(-MAX_SLOPE, MAX_SLOPE);
        self.throw(swing.power, slope);
    }

    /// Power after holding Space for `held` seconds: up, down and up again.
    fn charged(held: f32) -> f32 {
        let t = (held / CHARGE_TIME) % 2.0;
        if t < 1.0 { t } else { 2.0 - t }
    }

    fn aim(&mut self, input: &Input, dt: f32) {
        let side = input.right as i32 as f32 - input.left as i32 as f32;
        self.x += side * MOVE_SPEED * dt;
        if let Some(held) = self.charge {
            if input.fire {
                self.charge = Some(held + dt);
            } else {
                self.charge = None;
                self.throw(Self::charged(held), 0.0);
            }
        } else if input.fire_pressed && self.can_throw() {
            self.charge = Some(0.0);
        }

        if let Some(swing) = self.flick.update(input, self.time) {
            self.throw_swing(swing);
        } else if self.flick.is_aiming() {
            self.x = (input.mouse.x - ui::WIDTH / 2.0) / scale_at(0.0);
        }

        if let Some(swing) = self.swing.update(self.hand, dt) {
            self.throw_swing(swing);
        } else if let Hand::Seen { pos, .. } = self.hand
            && !self.swing.is_swinging()
            && !self.flick.is_held()
        {
            let target = ((pos.x - 0.5) * 3.0).clamp(-MAX_X, MAX_X);
            // Glide, because tracking trembles a little.
            self.x += (target - self.x) * (10.0 * dt).min(1.0);
        }
        self.x = self.x.clamp(-MAX_X, MAX_X);
    }

    /// The hoop stands still, then sways, then sways further and faster.
    fn move_hoop(&mut self, dt: f32) {
        let played = GAME_TIME - self.time_left();
        let (sway, speed) = match played {
            ..20.0 => (0.0, 0.8),
            ..40.0 => (0.45, 0.8),
            _ => (0.75, 1.2),
        };
        self.sway += (sway - self.sway).clamp(-0.3 * dt, 0.3 * dt);
        self.phase += speed * dt;
        let x = self.sway * self.phase.sin();
        self.hoop_vel = if dt > 0.0 { (x - self.hoop_x) / dt } else { 0.0 };
        self.hoop_x = x;
    }

    fn note(&mut self, text: impl Into<String>, color: Color) {
        self.notes.push(Note {
            text: text.into(),
            color,
            age: 0.0,
        });
    }

    fn move_balls(&mut self, dt: f32) {
        // The hoop has already moved, so go back to where the frame began.
        let start = self.hoop_x - self.hoop_vel * dt;
        for ball in &mut self.balls {
            ball.age += dt;
            for i in 1..=STEPS {
                let at = start + self.hoop_vel * dt * i as f32 / STEPS as f32;
                ball.step(at, self.hoop_vel, dt / STEPS as f32);
            }
        }
        for i in 0..self.balls.len() {
            let ball = &mut self.balls[i];
            if ball.settled {
                continue;
            }
            if ball.scored {
                ball.settled = true;
                let swish = !ball.touched;
                let points = if swish { 3 } else { 2 } * if ball.hot { 2 } else { 1 };
                self.score += points;
                self.baskets += 1;
                self.streak += 1;
                let name = if swish { "Swish!" } else { "Basket" };
                self.note(format!("{name} +{points}"), if swish { GREEN } else { ui::ACCENT });
                if self.streak == HOT_STREAK {
                    self.note("On fire! Double points", ORANGE);
                }
            } else if ball.is_missed() {
                ball.settled = true;
                self.streak = 0;
            }
        }
        self.balls.retain(|b| b.age < BALL_LIFE || !b.settled);
    }
}

// ---- Drawing ----

const EYE: Vec3 = vec3(0.0, 1.9, -2.4);

/// Screen units per meter at distance `z`.
fn scale_at(z: f32) -> f32 {
    680.0 / (z - EYE.z).max(0.3)
}

fn project(p: Vec3) -> Vec2 {
    let scale = scale_at(p.z);
    vec2(
        ui::WIDTH / 2.0 + (p.x - EYE.x) * scale,
        315.0 - (p.y - EYE.y) * scale,
    )
}

fn draw_ball_at(pos: Vec3, spin: f32, hot: bool, alpha: f32) {
    let c = project(pos);
    let r = BALL_RADIUS * scale_at(pos.z);
    let fade = |color: Color| Color::new(color.r, color.g, color.b, color.a * alpha);
    if hot {
        draw_circle(c.x, c.y, r * 1.35, fade(Color::new(1.0, 0.75, 0.25, 0.35)));
    }
    draw_circle(c.x, c.y, r, fade(if hot { RED } else { ORANGE }));
    let seam = fade(Color::new(0.25, 0.12, 0.06, 1.0));
    let width = (r * 0.07).max(1.0);
    let turn = Vec2::from_angle(spin);
    let at = |x: f32, y: f32| c + turn.rotate(vec2(x, y)) * r;
    let line = |a: Vec2, b: Vec2| draw_line(a.x, a.y, b.x, b.y, width, seam);
    line(at(-1.0, 0.0), at(1.0, 0.0));
    line(at(0.0, -1.0), at(0.0, 1.0));
    for side in [-1.0, 1.0] {
        // Curved seams on both sides.
        let curve = |i: i32| {
            let y = i as f32 / 4.0 * 0.8;
            at(side * (0.45 + 0.23 * y * y), y)
        };
        (-4..4).for_each(|i| line(curve(i), curve(i + 1)));
    }
}

/// Points around the rim; the first half is the back.
fn rim_point(hoop_x: f32, i: i32, height: f32, radius: f32) -> Vec2 {
    let angle = i as f32 * std::f32::consts::TAU / 24.0;
    project(vec3(
        hoop_x + radius * angle.cos(),
        height,
        HOOP_Z + radius * angle.sin(),
    ))
}

impl Basketball {
    fn draw_rim(&self, half: std::ops::Range<i32>) {
        for i in half {
            let a = rim_point(self.hoop_x, i, RIM_HEIGHT, RIM_RADIUS);
            let b = rim_point(self.hoop_x, i + 1, RIM_HEIGHT, RIM_RADIUS);
            draw_line(a.x, a.y, b.x, b.y, 4.0, Color::new(0.95, 0.35, 0.18, 1.0));
        }
    }

    fn draw_net(&self) {
        // The net swings while a ball falls through it.
        let full = self
            .balls
            .iter()
            .any(|b| b.scored && (2.4..RIM_HEIGHT).contains(&b.pos.y));
        let (length, bottom) = if full { (0.48, 0.17) } else { (0.42, 0.13) };
        let string = Color::new(0.92, 0.94, 0.98, 0.65);
        let point = |i: i32, row: i32| {
            let t = row as f32 / 3.0;
            let radius = RIM_RADIUS + (bottom - RIM_RADIUS) * t;
            rim_point(self.hoop_x, i, RIM_HEIGHT - length * t, radius)
        };
        for row in 0..3 {
            for i in (12..=24).step_by(2) {
                for next in [i - 2, i + 2] {
                    if (12..=24).contains(&next) {
                        let (a, b) = (point(i, row), point((i + next) / 2, row + 1));
                        draw_line(a.x, a.y, b.x, b.y, 1.5, string);
                    }
                }
            }
        }
    }

    fn draw_court(&self) {
        let horizon = project(vec3(0.0, 0.0, 7.0)).y;
        let wall = Color::new(0.10, 0.12, 0.20, 1.0);
        draw_rectangle(0.0, ui::TOP, ui::WIDTH, horizon - ui::TOP, wall);
        let wood = Color::new(0.62, 0.42, 0.26, 1.0);
        draw_rectangle(0.0, horizon, ui::WIDTH, ui::HEIGHT - horizon, wood);
        let paint = Color::new(0.90, 0.86, 0.78, 0.6);
        let line = |a: Vec3, b: Vec3| {
            let (a, b) = (project(a), project(b));
            draw_line(a.x, a.y, b.x, b.y, 3.0, paint);
        };
        for x in [-1.8, 1.8] {
            line(vec3(x, 0.0, 0.0), vec3(x, 0.0, 5.4));
        }
        line(vec3(-6.0, 0.0, 5.4), vec3(6.0, 0.0, 5.4));
        line(vec3(-1.8, 0.0, 0.6), vec3(1.8, 0.0, 0.6));
    }

    fn draw_board(&self) {
        let x = self.hoop_x;
        let steel = Color::new(0.30, 0.33, 0.42, 1.0);
        let (top, foot) = (
            project(vec3(x, BOARD_BOTTOM + 0.4, BOARD_Z + 0.3)),
            project(vec3(x, 0.0, BOARD_Z + 0.3)),
        );
        draw_line(top.x, top.y, foot.x, foot.y, 12.0, steel);
        let rect = |half: f32, low: f32, high: f32| {
            let a = project(vec3(x - half, high, BOARD_Z));
            let b = project(vec3(x + half, low, BOARD_Z));
            Rect::new(a.x, a.y, b.x - a.x, b.y - a.y)
        };
        let r = rect(BOARD_HALF, BOARD_BOTTOM, BOARD_TOP);
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.86, 0.89, 0.95, 1.0));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 6.0, steel);
        let r = rect(0.3, RIM_HEIGHT + 0.08, RIM_HEIGHT + 0.53);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 6.0, RED);
        // What holds the rim.
        let a = project(vec3(x, RIM_HEIGHT, BOARD_Z));
        let b = project(vec3(x, RIM_HEIGHT, HOOP_Z + RIM_RADIUS));
        draw_line(a.x, a.y, b.x, b.y, 10.0, Color::new(0.75, 0.25, 0.14, 1.0));
    }

    /// Dots along the start of a perfect throw, to line it up.
    fn draw_guide(&self) {
        let vel = throw_velocity(0.5, 0.0);
        for i in 1..=9 {
            let t = i as f32 * 0.09;
            let drop = vec3(0.0, GRAVITY * t * t / 2.0, 0.0);
            let p = vec3(self.x, HANDS, 0.0) + vel * t - drop;
            let c = project(p);
            let color = Color::new(1.0, 1.0, 1.0, 0.55 - 0.045 * i as f32);
            draw_circle(c.x, c.y, 0.022 * scale_at(p.z), color);
        }
    }

    fn draw_power(&self) {
        let power = match self.charge {
            Some(held) => Some(Self::charged(held)),
            None => self.last_power,
        };
        let r = Rect::new(752.0, 330.0, 22.0, 200.0);
        let at = |power: f32| r.bottom() - r.h * power;
        draw_rectangle(r.x, r.y, r.w, r.h, ui::PANEL);
        for ((low, high), color) in [
            (GOOD_POWER, Color::new(0.25, 0.62, 0.36, 1.0)),
            (BANK_POWER, Color::new(0.20, 0.38, 0.30, 1.0)),
        ] {
            draw_rectangle(r.x, at(high), r.w, at(low) - at(high), color);
        }
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, ui::MUTED);
        if let Some(power) = power {
            draw_rectangle(r.x - 5.0, at(power) - 2.0, r.w + 10.0, 4.0, ui::ACCENT);
        }
        ui::text_centered("Power", r.x + r.w / 2.0 - 4.0, r.bottom() + 22.0, 18.0, ui::TEXT);
    }

    fn hint(&self) -> Option<(&'static str, Color)> {
        if self.charge.is_some() {
            Some(("Let go in the green", ui::TEXT))
        } else if self.flick.is_held() {
            Some(("Flick up and let go", ui::TEXT))
        } else {
            let start = "Drag up and let go, hold Space, or C to use your hand";
            let off = self.clock.is_none().then_some((start, ui::TEXT));
            self.swing.hint(self.hand).or(off)
        }
    }
}

impl Game for Basketball {
    fn update(&mut self, input: &Input, dt: f32) {
        self.time += dt;
        self.hand = input.hand;
        self.reload = (self.reload - dt).max(0.0);
        if let Some(clock) = &mut self.clock {
            *clock = (*clock - dt).max(0.0);
        }
        self.move_hoop(dt);
        if self.time_left() > 0.0 {
            self.aim(input, dt);
        }
        self.move_balls(dt);
        for note in &mut self.notes {
            note.age += dt;
        }
        self.notes.retain(|n| n.age < 1.3);

        // Balls in the air at the buzzer still count.
        let flying = self.balls.iter().any(|b| !b.settled);
        if self.time_left() == 0.0 && !flying && self.notes.is_empty() {
            // There is no opponent, so the end is like any other high score.
            self.status = Status::Lost;
        }
    }

    fn draw(&self) {
        self.draw_court();
        self.draw_board();
        self.draw_rim(0..12);
        // Balls behind the front of the rim are drawn before it.
        let front = HOOP_Z - RIM_RADIUS;
        let mut balls: Vec<&Ball> = self.balls.iter().collect();
        balls.sort_by(|a, b| b.pos.z.total_cmp(&a.pos.z));
        let behind = balls.partition_point(|b| b.pos.z > front);
        let draw = |ball: &&Ball| {
            let shadow = project(vec3(ball.pos.x, 0.0, ball.pos.z));
            let r = BALL_RADIUS * scale_at(ball.pos.z);
            draw_ellipse(shadow.x, shadow.y, r, r * 0.3, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
            let alpha = ((BALL_LIFE - ball.age) * 2.0).clamp(0.0, 1.0);
            draw_ball_at(ball.pos, -ball.age * 5.0, ball.hot, alpha);
        };
        balls[..behind].iter().for_each(draw);
        self.draw_net();
        self.draw_rim(12..24);
        balls[behind..].iter().for_each(draw);

        if self.can_throw() {
            self.draw_guide();
            let hot = self.streak >= HOT_STREAK;
            draw_ball_at(vec3(self.x, HANDS, 0.0), 0.3, hot, 1.0);
        }

        self.draw_power();
        self.swing.draw(self.hand, vec2(20.0, 60.0));
        let left = self.time_left();
        let color = if left <= 10.0 { RED } else { ui::TEXT };
        ui::text_centered(&format!("{:.0}", left.ceil()), 716.0, 104.0, 56.0, color);
        if self.streak >= 2 {
            let hot = self.streak >= HOT_STREAK;
            let streak = format!("{} in a row", self.streak);
            let color = if hot { ORANGE } else { ui::MUTED };
            ui::text_centered(&streak, 716.0, 130.0, 20.0, color);
        }
        let cx = ui::WIDTH / 2.0;
        for (i, note) in self.notes.iter().enumerate() {
            let y = 330.0 - 40.0 * note.age + 36.0 * i as f32;
            let shadow = Color::new(0.0, 0.0, 0.0, 0.6);
            ui::text_centered(&note.text, cx + 2.0, y + 2.0, 40.0, shadow);
            ui::text_centered(&note.text, cx, y, 40.0, note.color);
        }
        if let Some((hint, color)) = self.hint().filter(|h| !h.0.is_empty() && left > 0.0) {
            let w = ui::text_width(hint, 22.0) + 28.0;
            let dark = Color::new(0.02, 0.02, 0.05, 0.78);
            draw_rectangle(cx - w / 2.0, 558.0, w, 34.0, dark);
            ui::text_centered(hint, cx, 581.0, 22.0, color);
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        format!("Baskets {}", self.baskets)
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Own
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Throws one ball and returns the points it earns.
    fn shoot(x: f32, power: f32, slope: f32) -> u32 {
        let mut g = Basketball::new();
        g.x = x;
        g.throw(power, slope);
        while g.balls.iter().any(|b| !b.settled) {
            g.update(&Input::default(), DT);
        }
        g.score
    }

    #[test]
    fn the_perfect_throw_is_a_swish() {
        assert_eq!(shoot(0.0, 0.5, 0.0), 3);
    }

    #[test]
    fn the_gauge_shows_which_powers_score() {
        let line: String = (0..=50)
            .map(|i| char::from(b'0' + shoot(0.0, i as f32 / 50.0, 0.0) as u8))
            .collect();
        println!("by power: {line}");
        for (low, high) in [GOOD_POWER, BANK_POWER] {
            for i in 0..=20 {
                let power = low + (high - low) * i as f32 / 20.0;
                assert!(shoot(0.0, power, 0.0) > 0, "power {power}");
            }
        }
        assert_eq!(shoot(0.0, 0.0, 0.0), 0);
        assert_eq!(shoot(0.0, 1.0, 0.0), 0);
    }

    #[test]
    fn aim_matters_but_forgives_a_little() {
        let line: String = (-20..=20)
            .map(|i| char::from(b'0' + shoot(i as f32 * 0.02, 0.5, 0.0) as u8))
            .collect();
        println!("by aim: {line}");
        assert!(shoot(0.08, 0.5, 0.0) > 0 && shoot(-0.08, 0.5, 0.0) > 0);
        assert_eq!(shoot(0.5, 0.5, 0.0), 0);
        // Leaning the swing makes up for standing to the side.
        assert!(shoot(-0.4, 0.5, 0.4 / HOOP_Z) > 0);
    }

    #[test]
    fn a_streak_doubles_points_and_a_miss_ends_it() {
        let mut g = Basketball::new();
        let throw = |g: &mut Basketball, power| {
            g.reload = 0.0;
            g.throw(power, 0.0);
            while g.balls.iter().any(|b| !b.settled) {
                g.update(&Input::default(), DT);
            }
        };
        for _ in 0..4 {
            throw(&mut g, 0.5);
        }
        assert_eq!((g.score, g.streak), (3 * 3 + 6, 4));
        throw(&mut g, 0.0);
        assert_eq!((g.score, g.streak), (15, 0));
    }

    #[test]
    fn the_clock_starts_with_the_first_throw_and_ends_the_game() {
        let mut g = Basketball::new();
        for _ in 0..600 {
            g.update(&Input::default(), DT);
        }
        assert_eq!(g.time_left(), GAME_TIME);
        g.throw(0.5, 0.0);
        let mut time = 0.0;
        while g.status == Status::Playing {
            g.update(&Input::default(), DT);
            time += DT;
            assert!(time < 70.0);
        }
        assert!(time >= GAME_TIME - 0.1);
    }

    #[test]
    fn a_ball_in_the_air_at_the_buzzer_counts() {
        let mut g = Basketball::new();
        g.throw(0.5, 0.0);
        while g.balls[0].pos.z < 3.5 {
            g.update(&Input::default(), DT);
        }
        g.clock = Some(0.01);
        while g.status == Status::Playing {
            g.update(&Input::default(), DT);
        }
        assert_eq!(g.score, 3);
    }

    #[test]
    fn holding_and_releasing_space_throws() {
        let mut g = Basketball::new();
        let mut input = Input {
            fire: true,
            fire_pressed: true,
            ..Default::default()
        };
        g.update(&input, DT);
        input.fire_pressed = false;
        while g.charge.is_some_and(|t| Basketball::charged(t) < 0.5) {
            g.update(&input, DT);
        }
        assert!(g.balls.is_empty());
        g.update(&Input::default(), DT);
        assert_eq!(g.balls.len(), 1);
    }

    #[test]
    fn a_hand_swing_throws() {
        let mut g = Basketball::new();
        for i in 0..150 {
            let time = (i as f32 * DT * 15.0).floor() / 15.0;
            let rise = ((time - 1.0) * 1.85).clamp(0.0, 0.6);
            let hand = Hand::Seen {
                pos: vec2(0.5, 0.8 - rise),
                time,
                pinch: None,
            };
            let input = Input {
                hand,
                ..Default::default()
            };
            g.update(&input, DT);
        }
        assert_eq!(g.balls.len(), 1);
        println!("medium swing power: {:?}", g.last_power);
        assert!((0.35..0.65).contains(&g.last_power.unwrap()));
    }

    #[test]
    fn a_player_who_lines_up_can_score_on_the_moving_hoop() {
        let mut g = Basketball::new();
        while g.status == Status::Playing {
            // Stand where the hoop will be when the ball arrives.
            let flight = HOOP_Z / throw_velocity(0.5, 0.0).z;
            g.x = (g.hoop_x + g.hoop_vel * flight).clamp(-MAX_X, MAX_X);
            if g.streak == 0 || g.time % 1.0 < 0.1 {
                g.throw(0.5, 0.0);
            }
            g.update(&Input::default(), DT);
        }
        println!("baskets: {}", g.baskets);
        assert!(g.baskets >= 25);
    }
}
