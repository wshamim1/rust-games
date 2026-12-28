use std::collections::VecDeque;

use macroquad::prelude::*;

use crate::{Game, Hand, HandStyle, Input, Status, ui};

// The lane is measured in meters: x from its middle, y from the foul line.
const LANE_HALF: f32 = 0.525;
const HEAD_PIN: f32 = 18.29;
const PIN_SPACING: f32 = 0.305;
const ROW_DEPTH: f32 = 0.264;
const LANE_END: f32 = 19.5;
/// Side walls beside the pins, which knocked pins bounce off.
const WALL: f32 = 0.78;

const BALL_RADIUS: f32 = 0.108;
const BALL_MASS: f32 = 6.8;
const PIN_RADIUS: f32 = 0.06;
/// Fallen pins lie on their side and reach further.
const FALLEN_RADIUS: f32 = 0.09;
const PIN_MASS: f32 = 1.55;
const PIN_HEIGHT: f32 = 0.38;
const BOUNCE: f32 = 0.6;
const PIN_FRICTION: f32 = 2.5;
/// Slowest hit that knocks a pin over.
const TOPPLE_SPEED: f32 = 0.35;
const STEPS: u32 = 8;

const MIN_SPEED: f32 = 5.0;
const MAX_SPEED: f32 = 11.0;
/// Furthest from the middle the ball can start.
const MAX_START: f32 = 0.40;
/// Most sideways meters per meter forward.
const MAX_SLOPE: f32 = 0.045;
/// How much a slanted swing turns the ball. Lanes are long, so only a little.
const SWING_GAIN: f32 = 0.045;

const SETTLE_TIME: f32 = 1.6;
const RESULT_TIME: f32 = 1.6;

// Swings are measured in screen or picture heights per second.
const MOUSE_MIN: f32 = 0.5;
const MOUSE_FULL: f32 = 3.0;
const HAND_MIN: f32 = 0.7;
const HAND_FULL: f32 = 3.0;
/// Shortest upward hand movement that counts as a throw.
const HAND_RISE: f32 = 0.15;
/// How long the hand must be still before a throw.
const HAND_STILL: f32 = 0.35;
/// Fast hands blur and vanish, so a swing that disappears still counts.
const HAND_LOST: f32 = 0.12;

const RED: Color = Color::new(0.93, 0.30, 0.34, 1.0);
const GREEN: Color = Color::new(0.42, 0.84, 0.50, 1.0);

// ---- Scoring ----

/// Splits rolls into frames. The last one may be unfinished.
fn frames(rolls: &[u32]) -> Vec<&[u32]> {
    let mut rest = rolls;
    let mut frames = Vec::new();
    while !rest.is_empty() {
        let full = if frames.len() == 9 {
            // The tenth frame has a third ball after a strike or spare.
            if rest.iter().take(2).sum::<u32>() >= 10 { 3 } else { 2 }
        } else if rest[0] == 10 {
            1
        } else {
            2
        };
        let (frame, after) = rest.split_at(full.min(rest.len()));
        frames.push(frame);
        rest = after;
    }
    frames
}

/// Whether `frame`, the frame with this index, needs no more balls.
fn is_complete(index: usize, frame: &[u32]) -> bool {
    let sum: u32 = frame.iter().sum();
    match (index, frame.len()) {
        (9, 2) => sum < 10,
        (9, n) => n == 3,
        (_, n) => n == 2 || sum == 10,
    }
}

/// Points of each frame so far, and whether they are final.
fn frame_points(rolls: &[u32]) -> Vec<(u32, bool)> {
    let mut start = 0;
    let mut points = Vec::new();
    for (i, frame) in frames(rolls).into_iter().enumerate() {
        // Strikes and spares also count the balls that follow.
        let counted = if i < 9 && frame.iter().sum::<u32>() == 10 {
            3
        } else {
            frame.len()
        };
        let end = (start + counted).min(rolls.len());
        let known = is_complete(i, frame) && start + counted <= rolls.len();
        points.push((rolls[start..end].iter().sum(), known));
        start += frame.len();
    }
    points
}

/// Whether all ten pins stand for the next ball.
fn fresh_rack(rolls: &[u32]) -> bool {
    let frames = frames(rolls);
    let Some(last) = frames.last() else {
        return true;
    };
    let after_ten = match last {
        [.., 10] => true,
        [a, b] => a + b == 10,
        _ => false,
    };
    is_complete(frames.len() - 1, last) || after_ten
}

/// How a frame's balls are written on a score card.
fn symbols(frame: &[u32]) -> Vec<String> {
    let mut standing = 10;
    let mut fresh = true;
    let mut out = Vec::new();
    for &roll in frame {
        out.push(match roll {
            10 if fresh => "X".to_string(),
            _ if roll == standing => "/".to_string(),
            0 => "-".to_string(),
            n => n.to_string(),
        });
        standing -= roll;
        fresh = standing == 0;
        if fresh {
            standing = 10;
        }
    }
    out
}

// ---- Swings ----

/// Recent positions of the mouse or hand.
#[derive(Default)]
struct Trail(VecDeque<(f32, Vec2)>);

impl Trail {
    fn push(&mut self, time: f32, pos: Vec2) {
        self.0.push_back((time, pos));
        while self.0.front().is_some_and(|(t, _)| time - t > 0.5) {
            self.0.pop_front();
        }
    }

    /// The oldest position at most `span` seconds before the newest.
    fn since(&self, span: f32) -> Option<(f32, Vec2)> {
        let (now, _) = *self.0.back()?;
        self.0.iter().copied().find(|(t, _)| now - t <= span)
    }

    /// Average velocity over the last `span` seconds.
    fn velocity(&self, span: f32) -> Vec2 {
        match (self.since(span), self.0.back()) {
            (Some((t0, p0)), Some(&(t1, p1))) if t1 > t0 => (p1 - p0) / (t1 - t0),
            _ => Vec2::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Throw {
    /// From 0 to 1.
    power: f32,
    slope: f32,
}

/// Turns a swing's direction into the direction of the ball.
fn swing_slope(dir: Vec2) -> f32 {
    (SWING_GAIN * dir.x / (-dir.y).max(0.01)).clamp(-MAX_SLOPE, MAX_SLOPE)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Gesture {
    /// Waiting for the hand to be low and still.
    #[default]
    Waiting,
    Ready,
    Swinging {
        start: Vec2,
        end: Vec2,
        peak: f32,
    },
}

/// Recognises an underarm throw: hold the hand low, then swing it up.
#[derive(Default)]
struct HandSwing {
    trail: Trail,
    gesture: Gesture,
    still_since: Option<f32>,
    /// Time since the hand was last seen.
    unseen: f32,
}

impl HandSwing {
    fn update(&mut self, hand: Hand, dt: f32) -> Option<Throw> {
        self.unseen += dt;
        if let Hand::Seen { pos, time, .. } = hand {
            // The camera is slower than the game, so pictures repeat.
            if self.trail.0.back().is_none_or(|&(t, _)| t != time) {
                self.unseen = 0.0;
                // Pictures are wider than high; use the same unit both ways.
                return self.moved(vec2(pos.x * 4.0 / 3.0, pos.y), time);
            }
        }
        match self.gesture {
            Gesture::Swinging { .. } if self.unseen > HAND_LOST => self.release(),
            _ if self.unseen > 1.0 => {
                self.reset();
                None
            }
            _ => None,
        }
    }

    fn moved(&mut self, pos: Vec2, time: f32) -> Option<Throw> {
        self.trail.push(time, pos);
        let vel = self.trail.velocity(0.2);
        let up = -vel.y;
        match self.gesture {
            Gesture::Waiting => {
                if pos.y < 0.5 || vel.length() > 0.35 {
                    self.still_since = None;
                } else if time - *self.still_since.get_or_insert(time) >= HAND_STILL {
                    self.gesture = Gesture::Ready;
                }
            }
            Gesture::Ready if up > HAND_MIN => {
                let start = self.trail.since(0.2).map_or(pos, |(_, p)| p);
                self.gesture = Gesture::Swinging {
                    start,
                    end: pos,
                    peak: up,
                };
            }
            // Raised slowly: not a throw.
            Gesture::Ready if pos.y < 0.35 => self.reset(),
            Gesture::Ready => {}
            Gesture::Swinging { start, end, peak } => {
                let slowing = up < 0.6 * peak;
                self.gesture = Gesture::Swinging {
                    start,
                    end: if pos.y < end.y { pos } else { end },
                    peak: peak.max(up),
                };
                if slowing || pos.y < 0.1 {
                    return self.release();
                }
            }
        }
        None
    }

    fn release(&mut self) -> Option<Throw> {
        let gesture = self.gesture;
        self.reset();
        match gesture {
            Gesture::Swinging { start, end, peak } if start.y - end.y >= HAND_RISE => Some(Throw {
                power: ((peak - HAND_MIN) / (HAND_FULL - HAND_MIN)).clamp(0.0, 1.0),
                slope: swing_slope(end - start),
            }),
            _ => None,
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

// ---- Game ----

#[derive(Clone, Copy)]
struct Pin {
    pos: Vec2,
    vel: Vec2,
    down: bool,
    /// Fell in an earlier roll and was cleared away.
    gone: bool,
    /// 0 when upright, 1 when flat.
    fall: f32,
    /// Side of the screen it falls towards.
    side: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Aiming,
    Rolling,
    Result,
}

/// Steps of a throw with the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
enum KeyAim {
    Idle,
    Direction,
    Power { slope: f32 },
}

pub struct Bowling {
    ball: Vec2,
    vel: Vec2,
    gutter: bool,
    pins: [Pin; 10],
    rolls: Vec<u32>,
    phase: Phase,
    /// Time left in `Rolling` after the ball is gone, or in `Result`.
    timer: f32,
    message: String,
    key_aim: KeyAim,
    key_time: f32,
    /// Set while the ball is held with the mouse.
    drag: Option<Trail>,
    swing: HandSwing,
    hand: Hand,
    time: f32,
    status: Status,
}

impl Default for Bowling {
    fn default() -> Self {
        Self::new()
    }
}

fn rack() -> [Pin; 10] {
    let mut spots = (0..4).flat_map(|row| {
        (0..=row).map(move |i| {
            vec2(
                (i as f32 - row as f32 / 2.0) * PIN_SPACING,
                HEAD_PIN + row as f32 * ROW_DEPTH,
            )
        })
    });
    std::array::from_fn(|_| Pin {
        pos: spots.next().unwrap_or_default(),
        vel: Vec2::ZERO,
        down: false,
        gone: false,
        fall: 0.0,
        side: 1.0,
    })
}

/// Speeds after two round things touch, or `None` if they don't collide.
fn collide(
    (p1, v1, m1): (Vec2, Vec2, f32),
    (p2, v2, m2): (Vec2, Vec2, f32),
    reach: f32,
) -> Option<(Vec2, Vec2, f32)> {
    if p1.distance_squared(p2) > reach * reach {
        return None;
    }
    let normal = (p2 - p1).normalize_or(vec2(0.0, 1.0));
    let closing = (v1 - v2).dot(normal);
    if closing <= 0.0 {
        return None;
    }
    let impulse = (1.0 + BOUNCE) * closing / (1.0 / m1 + 1.0 / m2);
    Some((
        v1 - normal * impulse / m1,
        v2 + normal * impulse / m2,
        closing,
    ))
}

impl Pin {
    fn knock(&mut self, vel: Vec2) {
        self.vel = vel;
        if !self.down {
            self.down = true;
            self.side = if vel.x < 0.0 { -1.0 } else { 1.0 };
        }
    }
}

impl Bowling {
    pub fn new() -> Self {
        Self {
            ball: Vec2::ZERO,
            vel: Vec2::ZERO,
            gutter: false,
            pins: rack(),
            rolls: Vec::new(),
            phase: Phase::Aiming,
            timer: 0.0,
            message: String::new(),
            key_aim: KeyAim::Idle,
            key_time: 0.0,
            drag: None,
            swing: HandSwing::default(),
            hand: Hand::Off,
            time: 0.0,
            status: Status::Playing,
        }
    }

    fn throw(&mut self, throw: Throw) {
        let speed = MIN_SPEED + (MAX_SPEED - MIN_SPEED) * throw.power;
        self.vel = vec2(throw.slope * speed, speed);
        self.gutter = false;
        self.phase = Phase::Rolling;
        self.timer = SETTLE_TIME;
        self.key_aim = KeyAim::Idle;
        self.drag = None;
        self.swing.reset();
    }

    fn key_slope(&self) -> f32 {
        0.8 * MAX_SLOPE * (self.key_time * 2.2).sin()
    }

    fn key_power(&self) -> f32 {
        0.5 - 0.5 * (self.key_time * 3.0).cos()
    }

    fn aim_with_keys(&mut self, input: &Input, dt: f32) {
        self.key_time += dt;
        let side = input.right as i32 as f32 - input.left as i32 as f32;
        self.ball.x += side * 0.5 * dt;
        if !input.fire_pressed {
            return;
        }
        match self.key_aim {
            KeyAim::Idle => self.key_aim = KeyAim::Direction,
            KeyAim::Direction => {
                let slope = self.key_slope();
                self.key_aim = KeyAim::Power { slope };
            }
            KeyAim::Power { slope } => {
                let power = self.key_power();
                self.throw(Throw { power, slope });
            }
        }
        self.key_time = 0.0;
    }

    fn aim_with_mouse(&mut self, input: &Input) {
        if input.click {
            self.drag = Some(Trail::default());
        }
        let Some(trail) = &mut self.drag else {
            return;
        };
        trail.push(self.time, input.mouse / ui::HEIGHT);
        let vel = trail.velocity(0.12);
        let up = -vel.y;
        if !input.mouse_down {
            self.drag = None;
            if up > MOUSE_MIN {
                self.throw(Throw {
                    power: ((up - MOUSE_MIN) / (MOUSE_FULL - MOUSE_MIN)).clamp(0.0, 1.0),
                    slope: swing_slope(vel),
                });
            }
        } else if up < MOUSE_MIN {
            // The ball stays put once the swing starts.
            self.ball.x = (input.mouse.x - ui::WIDTH / 2.0) / scale_at(0.0);
        }
    }

    fn aim_with_hand(&mut self, dt: f32) {
        if let Some(throw) = self.swing.update(self.hand, dt) {
            self.throw(throw);
        } else if let Hand::Seen { pos, .. } = self.hand
            && !matches!(self.swing.gesture, Gesture::Swinging { .. })
        {
            let target = ((pos.x - 0.5) * 1.4).clamp(-MAX_START, MAX_START);
            // Glide, because tracking trembles a little.
            self.ball.x += (target - self.ball.x) * (10.0 * dt).min(1.0);
        }
    }

    /// Moves the ball and pins and handles their collisions.
    fn step(&mut self, dt: f32) {
        self.ball += self.vel * dt;
        if !self.gutter && self.ball.x.abs() > LANE_HALF && self.ball.y < HEAD_PIN {
            self.gutter = true;
            self.vel.x = 0.0;
        }
        if self.gutter {
            self.ball.x = self.ball.x.signum() * (LANE_HALF + BALL_RADIUS);
        }

        for pin in self.pins.iter_mut().filter(|p| p.down && !p.gone) {
            pin.pos += pin.vel * dt;
            pin.fall = (pin.fall + 4.0 * dt).min(1.0);
            let speed = pin.vel.length();
            pin.vel = pin.vel.normalize_or_zero() * (speed - PIN_FRICTION * dt).max(0.0);
            if pin.pos.x.abs() > WALL {
                pin.pos.x = pin.pos.x.clamp(-WALL, WALL);
                pin.vel.x *= -0.6;
            }
        }

        if !self.gutter {
            for pin in self.pins.iter_mut().filter(|p| !p.gone) {
                let ball = (self.ball, self.vel, BALL_MASS);
                let target = (pin.pos, pin.vel, PIN_MASS);
                if let Some((ball, hit, _)) = collide(ball, target, BALL_RADIUS + PIN_RADIUS) {
                    self.vel = vec2(ball.x, ball.y.max(1.5));
                    pin.knock(hit);
                }
            }
        }
        for i in 0..self.pins.len() {
            for j in 0..self.pins.len() {
                let (a, b) = (self.pins[i], self.pins[j]);
                // Fallen pins knock over standing ones.
                if !a.down || a.gone || b.down {
                    continue;
                }
                let reach = FALLEN_RADIUS + PIN_RADIUS;
                let (from, to) = ((a.pos, a.vel, PIN_MASS), (b.pos, b.vel, PIN_MASS));
                if let Some((va, vb, closing)) = collide(from, to, reach) {
                    self.pins[i].vel = va;
                    if closing > TOPPLE_SPEED {
                        self.pins[j].knock(vb);
                    }
                }
            }
        }
    }

    /// Counts the pins that fell and works out what to call it.
    fn finish_roll(&mut self) {
        let count = self.pins.iter().filter(|p| p.down && !p.gone).count() as u32;
        let fresh = fresh_rack(&self.rolls);
        self.rolls.push(count);
        let left = self.pins.iter().filter(|p| !p.down).count();
        self.message = match (count, left) {
            (_, 0) if fresh => "Strike!".to_string(),
            (_, 0) => "Spare!".to_string(),
            (0, _) if self.gutter => "Gutter ball".to_string(),
            (0, _) => "Missed".to_string(),
            (1, _) => "1 pin".to_string(),
            (n, _) => format!("{n} pins"),
        };
        self.phase = Phase::Result;
        self.timer = RESULT_TIME;
    }

    fn is_over(&self) -> bool {
        let frames = frames(&self.rolls);
        frames.len() == 10 && is_complete(9, frames[9])
    }

    fn next_roll(&mut self) {
        if self.is_over() {
            // There is no opponent, so the end is like any other high score.
            self.status = Status::Lost;
            return;
        }
        if fresh_rack(&self.rolls) {
            self.pins = rack();
        } else {
            for pin in &mut self.pins {
                pin.gone = pin.down;
            }
        }
        self.ball = Vec2::ZERO;
        self.vel = Vec2::ZERO;
        self.gutter = false;
        self.phase = Phase::Aiming;
    }

    /// Frame and ball numbers of the current or coming roll.
    fn turn(&self) -> (usize, usize) {
        let frames = frames(&self.rolls);
        match frames.last() {
            None => (1, 1),
            Some(last) if is_complete(frames.len() - 1, last) && frames.len() < 10 => {
                (frames.len() + 1, 1)
            }
            Some(last) => (frames.len(), (last.len() + 1).min(3)),
        }
    }

    fn hint(&self) -> (&'static str, Color) {
        match (self.key_aim, self.drag.is_some()) {
            (KeyAim::Direction, _) => return ("Space to set the direction", ui::TEXT),
            (KeyAim::Power { .. }, _) => return ("Space to throw", ui::TEXT),
            (_, true) => return ("Flick up and let go", ui::TEXT),
            _ => {}
        }
        match (self.hand, self.swing.gesture) {
            (Hand::Off, _) => ("Drag up and let go, press Space, or C to use your hand", ui::TEXT),
            (Hand::Starting, _) => ("Starting the camera...", ui::MUTED),
            (Hand::Failed(reason), _) => (reason, RED),
            (_, Gesture::Ready) => ("Swing your hand up to throw!", GREEN),
            (_, Gesture::Swinging { .. }) => ("", GREEN),
            (Hand::Missing, _) => ("Show your hand to the camera", ui::ACCENT),
            (Hand::Seen { .. }, _) => ("Hold your hand low and still", ui::ACCENT),
        }
    }
}

// ---- Drawing ----

/// Screen units per meter at `y`. The lane is drawn shorter than it is and the
/// pins further apart, so that both are easy to see.
fn scale_at(y: f32) -> f32 {
    let depth = 3.0 + y.min(HEAD_PIN) * 7.0 / HEAD_PIN + (y - HEAD_PIN).max(0.0) * 2.5;
    1030.0 / depth
}

/// Where a point on the floor appears.
fn project(p: Vec2) -> Vec2 {
    let scale = scale_at(p.y);
    vec2(ui::WIDTH / 2.0 + p.x * scale, 84.0 + 1.415 * scale)
}

/// Draws the floor between two distances from the middle.
fn draw_strip(x0: f32, x1: f32, color: Color) {
    let (near, far) = (-1.0, LANE_END);
    let [a, b] = [x0, x1].map(|x| project(vec2(x, near)));
    let [c, d] = [x0, x1].map(|x| project(vec2(x, far)));
    draw_triangle(a, b, c, color);
    draw_triangle(b, c, d, color);
}

fn draw_pin(pin: &Pin) {
    /// Height and half width of points along a pin, as parts of its height.
    const SHAPE: [(f32, f32); 7] = [
        (0.0, 0.08),
        (0.15, 0.14),
        (0.32, 0.16),
        (0.52, 0.11),
        (0.70, 0.065),
        (0.86, 0.09),
        (1.0, 0.04),
    ];
    let base = project(pin.pos);
    let size = PIN_HEIGHT * scale_at(pin.pos.y);
    let turn = Vec2::from_angle(pin.side * pin.fall * std::f32::consts::FRAC_PI_2);
    let at = |x: f32, h: f32| base + turn.rotate(vec2(x, -h) * size);
    let shade = 1.0 - (pin.pos.y - HEAD_PIN).clamp(0.0, 1.0) * 0.3;
    let white = Color::new(0.96 * shade, 0.95 * shade, 0.92 * shade, 1.0);
    for pair in SHAPE.windows(2) {
        let [(h0, w0), (h1, w1)] = [pair[0], pair[1]];
        // The neck has the red stripe.
        let color = if h0 == 0.52 { RED } else { white };
        draw_triangle(at(-w0, h0), at(w0, h0), at(-w1, h1), color);
        draw_triangle(at(w0, h0), at(-w1, h1), at(w1, h1), color);
    }
}

impl Bowling {
    fn draw_ball(&self) {
        if self.ball.y > LANE_END {
            return;
        }
        let p = project(self.ball);
        let r = BALL_RADIUS * scale_at(self.ball.y);
        // In the gutter the ball sits lower.
        let c = vec2(p.x, p.y - if self.gutter { r * 0.4 } else { r });
        draw_circle(c.x, c.y, r, Color::new(0.20, 0.36, 0.85, 1.0));
        draw_circle(c.x - r * 0.3, c.y - r * 0.35, r * 0.3, Color::new(0.45, 0.60, 1.0, 1.0));
        // Finger holes roll over the front of the ball.
        let roll = self.ball.y / BALL_RADIUS + 0.7;
        if roll.sin() > 0.0 {
            for (dx, dy) in [(-0.14, 0.0), (0.14, 0.0), (0.0, 0.24)] {
                let y = c.y - r * roll.cos() * 0.8 + dy * r * roll.sin();
                draw_circle(c.x + dx * r, y, r * 0.09, ui::BACKGROUND);
            }
        }
    }

    fn draw_card(&self) {
        let frames = frames(&self.rolls);
        let points = frame_points(&self.rolls);
        let (current, _) = self.turn();
        let mut total = 0;
        for i in 0..10 {
            let (x, y) = (31.0 + i as f32 * 72.0, ui::TOP + 8.0);
            let (w, h) = (if i == 9 { 90.0 } else { 68.0 }, 52.0);
            draw_rectangle(x, y, w, h, ui::PANEL);
            if i + 1 == current {
                draw_rectangle_lines(x, y, w, h, 4.0, ui::ACCENT);
            }
            ui::text(&(i + 1).to_string(), x + 7.0, y + 18.0, 16.0, ui::MUTED);
            let Some(frame) = frames.get(i) else {
                continue;
            };
            for (k, symbol) in symbols(frame).iter().enumerate() {
                // A strike goes in the second box, except in the last frame.
                let k = if i < 9 && frame[0] == 10 { 1 } else { k };
                ui::text_centered(symbol, x + 33.0 + k as f32 * 21.0, y + 20.0, 22.0, ui::TEXT);
            }
            total += points[i].0;
            if points[i].1 {
                ui::text_centered(&total.to_string(), x + w / 2.0, y + 44.0, 24.0, ui::ACCENT);
            }
        }
    }

    /// Pins seen from above, as those at the back are hard to see.
    fn draw_pin_map(&self) {
        let (cx, y) = (700.0, 176.0);
        for (pin, spot) in self.pins.iter().zip(rack()) {
            let px = cx + spot.pos.x / PIN_SPACING * 26.0;
            let py = y - (spot.pos.y - HEAD_PIN) / ROW_DEPTH * 18.0 + 34.0;
            let color = if pin.down { ui::LINE } else { ui::TEXT };
            draw_circle(px, py, 7.0, color);
        }
    }

    /// Where the camera sees the hand.
    fn draw_hand(&self) {
        if matches!(self.hand, Hand::Off | Hand::Failed(_)) {
            return;
        }
        let r = Rect::new(20.0, 122.0, 128.0, 96.0);
        draw_rectangle(r.x, r.y, r.w, r.h, ui::PANEL);
        // Hold the hand in the lower half to get ready.
        draw_rectangle(r.x, r.y + r.h / 2.0, r.w, r.h / 2.0, ui::LINE);
        let ready = self.swing.gesture != Gesture::Waiting;
        let color = if ready { GREEN } else { ui::ACCENT };
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 4.0, color);
        if let Hand::Seen { pos, .. } = self.hand {
            let p = vec2(r.x, r.y) + pos.clamp(Vec2::ZERO, Vec2::ONE) * vec2(r.w, r.h);
            draw_circle(p.x, p.y, 8.0, color);
        }
        ui::text("C: next camera / off", r.x, r.bottom() + 18.0, 16.0, ui::MUTED);
    }

    fn draw_aim(&self) {
        let slope = match self.key_aim {
            KeyAim::Idle => return,
            KeyAim::Direction => self.key_slope(),
            KeyAim::Power { slope } => slope,
        };
        for i in 1..=12 {
            let y = i as f32 * 0.9;
            let p = project(self.ball + vec2(slope * y, y));
            draw_circle(p.x, p.y, 0.022 * scale_at(y), ui::ACCENT);
        }
        if let KeyAim::Power { .. } = self.key_aim {
            let (x, y, h) = (730.0, 330.0, 200.0);
            let filled = h * self.key_power();
            draw_rectangle(x, y, 24.0, h, ui::PANEL);
            draw_rectangle(x, y + h - filled, 24.0, filled, ui::ACCENT);
            ui::text_centered("Power", x + 12.0, y + h + 22.0, 20.0, ui::TEXT);
        }
    }
}

impl Game for Bowling {
    fn update(&mut self, input: &Input, dt: f32) {
        self.time += dt;
        self.hand = input.hand;
        match self.phase {
            Phase::Aiming => {
                self.aim_with_keys(input, dt);
                // Each may throw, so check before trying the next.
                if self.phase == Phase::Aiming {
                    self.aim_with_mouse(input);
                }
                let busy = self.key_aim != KeyAim::Idle || self.drag.is_some();
                if self.phase == Phase::Aiming && !busy {
                    self.aim_with_hand(dt);
                }
                if self.phase == Phase::Aiming {
                    self.ball.x = self.ball.x.clamp(-MAX_START, MAX_START);
                }
            }
            Phase::Rolling => {
                for _ in 0..STEPS {
                    self.step(dt / STEPS as f32);
                }
                if self.ball.y > LANE_END {
                    self.timer -= dt;
                    let still = self.pins.iter().all(|p| p.gone || p.vel == Vec2::ZERO);
                    if still || self.timer <= 0.0 {
                        self.finish_roll();
                    }
                }
            }
            Phase::Result => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.next_roll();
                }
            }
        }
    }

    fn draw(&self) {
        let back = project(vec2(0.0, LANE_END)).y;
        draw_rectangle(0.0, back, ui::WIDTH, ui::HEIGHT - back, Color::new(0.13, 0.11, 0.15, 1.0));
        let pit = WALL * scale_at(LANE_END) + 8.0;
        let cx = ui::WIDTH / 2.0;
        draw_rectangle(cx - pit, 128.0, 2.0 * pit, back - 128.0, Color::new(0.02, 0.02, 0.03, 1.0));

        let edge = LANE_HALF + 2.0 * BALL_RADIUS;
        draw_strip(-edge, edge, Color::new(0.07, 0.07, 0.09, 1.0));
        draw_strip(-LANE_HALF, LANE_HALF, Color::new(0.80, 0.60, 0.38, 1.0));
        for i in (0..7).step_by(2) {
            // Boards of slightly different wood.
            let w = 2.0 * LANE_HALF / 7.0;
            let x = -LANE_HALF + i as f32 * w;
            draw_strip(x, x + w, Color::new(0.85, 0.66, 0.43, 1.0));
        }
        let (a, b) = (vec2(-LANE_HALF, 0.0), vec2(LANE_HALF, 0.0));
        let (a, b) = (project(a), project(b));
        draw_line(a.x, a.y, b.x, b.y, 3.0, Color::new(0.35, 0.22, 0.14, 1.0));
        for i in -3i32..=3 {
            // Arrows to aim by.
            let mark = vec2(i as f32 * 0.13, 5.0 - i.abs() as f32 * 0.35);
            let (tip, w) = (project(mark + vec2(0.0, 0.6)), 0.02 * scale_at(mark.y));
            let base = project(mark);
            let dark = Color::new(0.45, 0.28, 0.16, 1.0);
            draw_triangle(tip, base - vec2(w, 0.0), base + vec2(w, 0.0), dark);
        }
        self.draw_aim();

        // Far things first, so near ones cover them.
        let mut pins: Vec<&Pin> = self
            .pins
            .iter()
            .filter(|p| !p.gone && p.pos.y < LANE_END)
            .collect();
        pins.sort_by(|a, b| b.pos.y.total_cmp(&a.pos.y));
        let behind = pins.partition_point(|p| p.pos.y > self.ball.y);
        pins[..behind].iter().for_each(|p| draw_pin(p));
        self.draw_ball();
        pins[behind..].iter().for_each(|p| draw_pin(p));

        // The machine above the pins.
        draw_rectangle(cx - pit, 112.0, 2.0 * pit, 34.0, ui::LINE);
        self.draw_card();
        self.draw_pin_map();
        self.draw_hand();
        match self.phase {
            Phase::Result => {
                let special = self.pins.iter().all(|p| p.down);
                let color = if special { ui::ACCENT } else { ui::TEXT };
                ui::text_centered(&self.message, cx, 330.0, 60.0, Color::new(0.0, 0.0, 0.0, 0.6));
                ui::text_centered(&self.message, cx - 2.0, 327.0, 60.0, color);
            }
            Phase::Aiming => {
                let (hint, color) = self.hint();
                if !hint.is_empty() {
                    let w = ui::text_width(hint, 24.0) + 32.0;
                    let dark = Color::new(0.02, 0.02, 0.05, 0.78);
                    draw_rectangle(cx - w / 2.0, 252.0, w, 36.0, dark);
                    ui::text_centered(hint, cx, 277.0, 24.0, color);
                }
            }
            Phase::Rolling => {}
        }
    }

    fn score(&self) -> u32 {
        frame_points(&self.rolls).iter().map(|p| p.0).sum()
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        let (frame, ball) = self.turn();
        format!("Frame {frame}   Ball {ball}")
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Own
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn total(rolls: &[u32]) -> u32 {
        frame_points(rolls).iter().map(|p| p.0).sum()
    }

    #[test]
    fn known_games_score_correctly() {
        assert_eq!(total(&[10; 12]), 300);
        assert_eq!(total(&[5; 21]), 150);
        assert_eq!(total(&[9, 0].repeat(10)), 90);
        // A well-known example game.
        let game = [1, 4, 4, 5, 6, 4, 5, 5, 10, 0, 1, 7, 3, 6, 4, 10, 2, 8, 6];
        assert_eq!(total(&game), 133);
        assert!(frame_points(&game).iter().all(|p| p.1));
    }

    #[test]
    fn strikes_wait_for_two_more_balls() {
        assert_eq!(frame_points(&[10, 3]), [(13, false), (3, false)]);
        assert_eq!(frame_points(&[10, 3, 4]), [(17, true), (7, true)]);
    }

    #[test]
    fn pins_are_reset_at_the_right_times() {
        assert!(fresh_rack(&[]));
        assert!(!fresh_rack(&[0]));
        assert!(fresh_rack(&[0, 10]));
        assert!(fresh_rack(&[10]));
        let tenth = |balls: &[u32]| fresh_rack(&[&[0; 18], balls].concat());
        assert!(tenth(&[10]));
        assert!(!tenth(&[10, 3]));
        assert!(tenth(&[10, 10]));
        assert!(tenth(&[4, 6]));
        assert_eq!(symbols(&[10, 3, 7]), ["X", "3", "/"]);
        assert_eq!(symbols(&[0, 10]), ["-", "/"]);
    }

    /// Rolls one ball at a full rack and returns the pins it knocks down.
    fn roll(start: f32, slope: f32, power: f32) -> u32 {
        let mut g = Bowling::new();
        g.ball.x = start;
        g.throw(Throw { power, slope });
        while g.phase == Phase::Rolling {
            g.update(&Input::default(), DT);
        }
        g.rolls[0]
    }

    #[test]
    fn balls_hit_what_they_are_aimed_at() {
        assert_eq!(roll(0.4, MAX_SLOPE, 0.5), 0, "gutter");
        assert!((1..=4).contains(&roll(0.45, 0.0, 0.5)), "edge");
        let middle: Vec<u32> = (-10..=10).map(|i| roll(i as f32 * 0.01, 0.0, 0.5)).collect();
        println!("straight: {middle:?}");
        assert!(middle.iter().all(|&n| n >= 5), "{middle:?}");
        let mut strikes = 0;
        for i in -20..=20 {
            for slope in [-0.02, -0.01, 0.0, 0.01, 0.02] {
                strikes += (roll(i as f32 * 0.02, slope, 0.6) == 10) as u32;
            }
        }
        println!("strikes: {strikes} of 205");
        assert!((10..=80).contains(&strikes), "{strikes} strikes");
    }

    #[test]
    fn a_game_ends_after_ten_frames() {
        let mut g = Bowling::new();
        let mut time = 0.0;
        while g.status == Status::Playing {
            let press = Input {
                fire_pressed: true,
                ..Default::default()
            };
            g.update(&press, DT);
            time += DT;
            assert!(time < 600.0);
        }
        assert!((11..=21).contains(&g.rolls.len()));
        assert!(g.score() <= 300);
    }

    #[test]
    fn flicking_the_mouse_throws_and_letting_go_gently_does_not() {
        let drag = |speed: f32| {
            let mut g = Bowling::new();
            let mut input = Input {
                mouse: vec2(420.0, 500.0),
                click: true,
                mouse_down: true,
                ..Default::default()
            };
            for _ in 0..15 {
                g.update(&input, DT);
                input.click = false;
                input.mouse.y -= speed * DT;
            }
            input.mouse_down = false;
            g.update(&input, DT);
            g
        };
        let (slow, fast) = (drag(600.0), drag(1500.0));
        assert_eq!((slow.phase, fast.phase), (Phase::Rolling, Phase::Rolling));
        assert!(fast.vel.y > slow.vel.y);
        assert_eq!(drag(60.0).phase, Phase::Aiming);
    }

    /// Plays hand positions given by `path` as a camera with `fps` would.
    fn wave(fps: f32, seconds: f32, path: impl Fn(f32) -> Option<Vec2>) -> Bowling {
        let mut g = Bowling::new();
        for i in 0..(seconds / DT) as u32 {
            let time = (i as f32 * DT * fps).floor() / fps;
            let hand = path(time).map_or(Hand::Missing, |pos| Hand::Seen {
                pos,
                time,
                pinch: None,
            });
            let input = Input {
                hand,
                ..Default::default()
            };
            g.update(&input, DT);
            if g.phase != Phase::Aiming {
                break;
            }
        }
        g
    }

    /// Still for a second, then up by 0.6 at `speed`, leaning by `lean`.
    fn swing(speed: f32, lean: f32) -> impl Fn(f32) -> Option<Vec2> {
        move |t| {
            let rise = ((t - 1.0) * speed).clamp(0.0, 0.6);
            Some(vec2(0.5 + rise * lean, 0.8 - rise))
        }
    }

    #[test]
    fn swinging_the_hand_up_throws() {
        for fps in [10.0, 15.0, 30.0] {
            let gentle = wave(fps, 3.0, swing(1.2, 0.0));
            let hard = wave(fps, 3.0, swing(2.5, 0.0));
            assert_eq!(gentle.phase, Phase::Rolling, "gentle at {fps} fps");
            assert_eq!(hard.phase, Phase::Rolling, "hard at {fps} fps");
            assert!(hard.vel.y > gentle.vel.y);
            assert!(wave(fps, 3.0, swing(2.0, 0.3)).vel.x > 0.0);
            assert!(wave(fps, 3.0, swing(2.0, -0.3)).vel.x < 0.0);
        }
    }

    #[test]
    fn a_hand_that_blurs_out_of_sight_still_throws() {
        let path = swing(2.0, 0.0);
        let g = wave(15.0, 3.0, |t| path(t).filter(|p| p.y > 0.45));
        assert_eq!(g.phase, Phase::Rolling);
    }

    #[test]
    fn other_hand_movements_do_not_throw() {
        let still = |t: f32| Some(vec2(0.5 + 0.004 * (t * 40.0).sin(), 0.8));
        assert_eq!(wave(15.0, 5.0, still).phase, Phase::Aiming);
        let slow = swing(0.3, 0.0);
        assert_eq!(wave(15.0, 5.0, slow).phase, Phase::Aiming);
        let sideways = |t: f32| Some(vec2(0.5 + 0.4 * (t * 4.0).sin(), 0.8));
        assert_eq!(wave(15.0, 5.0, sideways).phase, Phase::Aiming);
        let hidden = |_| None;
        assert_eq!(wave(15.0, 5.0, hidden).phase, Phase::Aiming);
    }

    #[test]
    fn the_ball_follows_the_hand() {
        let g = wave(15.0, 1.0, |_| Some(vec2(0.7, 0.8)));
        assert!((g.ball.x - 0.28).abs() < 0.02);
    }
}
