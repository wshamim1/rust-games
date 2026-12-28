use std::collections::VecDeque;

use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Hand, HandStyle, Input, Status, ui};

const GRAVITY: f32 = 520.0;
const LIVES: u32 = 3;
const FRUIT_POINTS: u32 = 10;
/// Fruit cut this soon after each other counts as one combo.
const COMBO_TIME: f32 = 0.35;
const COMBO_MIN: u32 = 3;

/// The blade only cuts while it moves at least this fast.
const CUT_SPEED: f32 = 350.0;
/// Its speed is measured over this time, as the camera is slower than the game.
const SPEED_TIME: f32 = 0.12;
const TRAIL_TIME: f32 = 0.18;
const KEY_SPEED: f32 = 900.0;
/// Fast hands blur, so a slash goes on through a gap this long.
const BLUR_TIME: f32 = 0.25;

/// Time without bombs at the start.
const SAFE_TIME: f32 = 8.0;
/// Bombs never come closer than this to fruit, so all fruit can be cut safely.
const BOMB_GAP: f32 = 110.0;
const FLASH_TIME: f32 = 0.4;

const RED: Color = Color::new(0.93, 0.26, 0.30, 1.0);

struct Kind {
    radius: f32,
    skin: Color,
    flesh: Color,
}

const KINDS: [Kind; 5] = [
    // Watermelon, orange, apple, lemon, plum
    Kind {
        radius: 44.0,
        skin: Color::new(0.20, 0.58, 0.28, 1.0),
        flesh: Color::new(0.95, 0.35, 0.38, 1.0),
    },
    Kind {
        radius: 34.0,
        skin: Color::new(0.96, 0.56, 0.16, 1.0),
        flesh: Color::new(1.00, 0.74, 0.36, 1.0),
    },
    Kind {
        radius: 32.0,
        skin: Color::new(0.86, 0.18, 0.22, 1.0),
        flesh: Color::new(0.98, 0.94, 0.80, 1.0),
    },
    Kind {
        radius: 29.0,
        skin: Color::new(0.97, 0.84, 0.22, 1.0),
        flesh: Color::new(1.00, 0.95, 0.62, 1.0),
    },
    Kind {
        radius: 27.0,
        skin: Color::new(0.52, 0.26, 0.68, 1.0),
        flesh: Color::new(0.88, 0.62, 0.40, 1.0),
    },
];
const BOMB_RADIUS: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Fruit(usize),
    Bomb,
}

struct Flyer {
    item: Item,
    pos: Vec2,
    vel: Vec2,
    angle: f32,
    spin: f32,
}

impl Flyer {
    /// Thrown up from below the screen.
    fn launch(item: Item) -> Self {
        let from = vec2(gen_range(130.0, ui::WIDTH - 130.0), ui::HEIGHT + 45.0);
        let peak = gen_range(130.0, 290.0);
        let up = (2.0 * GRAVITY * (from.y - peak)).sqrt();
        // Cross towards a random place, which keeps it on the screen.
        let flight = 2.0 * up / GRAVITY;
        let to = gen_range(100.0, ui::WIDTH - 100.0);
        Self {
            item,
            pos: from,
            vel: vec2((to - from.x) / flight * 0.8, -up),
            angle: 0.0,
            spin: gen_range(-3.0, 3.0),
        }
    }

    fn radius(&self) -> f32 {
        match self.item {
            Item::Fruit(kind) => KINDS[kind].radius,
            Item::Bomb => BOMB_RADIUS,
        }
    }
}

/// How close two flyers will come. Both fall alike, so seen from one the other
/// moves in a straight line.
fn closest(a: &Flyer, b: &Flyer) -> f32 {
    const LONGEST_FLIGHT: f32 = 3.0;
    let (from, vel) = (b.pos - a.pos, b.vel - a.vel);
    distance_to_line(Vec2::ZERO, from, from + vel * LONGEST_FLIGHT)
}

/// Half of a cut fruit. Its flat side faces `angle`.
struct Half {
    kind: usize,
    pos: Vec2,
    vel: Vec2,
    angle: f32,
    spin: f32,
}

struct Drop {
    pos: Vec2,
    vel: Vec2,
    color: Color,
    age: f32,
}

struct Note {
    text: String,
    pos: Vec2,
    age: f32,
}

pub struct Slicer {
    /// Nothing is thrown until the first fruit, which hangs still, is cut.
    started: bool,
    flyers: Vec<Flyer>,
    halves: Vec<Half>,
    drops: Vec<Drop>,
    notes: Vec<Note>,
    blade: Vec2,
    /// Recent blade positions and their times; empty while it is lifted.
    trail: VecDeque<(f32, Vec2)>,
    /// Mouse position last frame, to notice when it moves.
    mouse: Option<Vec2>,
    /// Whether the hand moved the blade last, rather than the mouse.
    by_hand: bool,
    time: f32,
    next_throw: f32,
    combo: u32,
    combo_age: f32,
    flash: f32,
    lives: u32,
    score: u32,
}

impl Default for Slicer {
    fn default() -> Self {
        Self::new()
    }
}

/// Distance from `point` to the line between `a` and `b`.
fn distance_to_line(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let length = along.length_squared();
    let t = if length > 0.0 {
        ((point - a).dot(along) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(a + along * t)
}

impl Slicer {
    pub fn new() -> Self {
        Self {
            started: false,
            flyers: vec![Flyer {
                item: Item::Fruit(0),
                pos: vec2(ui::WIDTH / 2.0, 300.0),
                vel: Vec2::ZERO,
                angle: 0.0,
                spin: 0.6,
            }],
            halves: Vec::new(),
            drops: Vec::new(),
            notes: Vec::new(),
            blade: vec2(ui::WIDTH / 2.0, 480.0),
            trail: VecDeque::new(),
            mouse: None,
            by_hand: false,
            time: 0.0,
            next_throw: 0.8,
            combo: 0,
            combo_age: 0.0,
            flash: 0.0,
            lives: LIVES,
            score: 0,
        }
    }

    fn move_blade(&mut self, input: &Input, dt: f32) {
        let old = self.blade;
        let axis = |minus: bool, plus: bool| plus as i32 as f32 - minus as i32 as f32;
        let dir = vec2(axis(input.left, input.right), axis(input.up, input.down));
        self.blade += dir.normalize_or_zero() * KEY_SPEED * dt;
        match self.mouse {
            Some(mouse) if mouse == input.mouse => {}
            _ => self.blade = input.mouse,
        }
        self.mouse = Some(input.mouse);
        self.blade = self
            .blade
            .clamp(vec2(0.0, ui::TOP), vec2(ui::WIDTH, ui::HEIGHT));

        let was_by_hand = self.by_hand;
        match input.hand {
            Hand::Seen { .. } => self.by_hand = true,
            // Wait for the hand, unless the mouse or keys are used meanwhile.
            Hand::Missing if self.blade == old => return,
            _ => self.by_hand = false,
        }
        // A blade that was elsewhere has been put down here, not slashed.
        let late = |&(t, _): &(f32, Vec2)| self.time - t > BLUR_TIME;
        if self.by_hand != was_by_hand || self.trail.back().is_some_and(late) {
            self.trail.clear();
        }
        self.trail.push_back((self.time, self.blade));
    }

    /// The line the blade moved along this frame, if it was fast enough.
    fn slash(&self) -> Option<(Vec2, Vec2)> {
        let &(now, end) = self.trail.back()?;
        let &(before, start) = self.trail.iter().rev().nth(1)?;
        // Nothing was added this frame if the hand is out of sight.
        if now < self.time || start == end {
            return None;
        }
        let since = self.trail.iter().find(|(t, _)| now - t <= SPEED_TIME)?;
        let (time, from) = if since.0 < now {
            (now - since.0, since.1)
        } else {
            // The previous position is from before a blur.
            (now - before, start)
        };
        (end.distance(from) / time >= CUT_SPEED).then_some((start, end))
    }

    fn cut(&mut self, (from, to): (Vec2, Vec2)) {
        let mut cut = Vec::new();
        self.flyers.retain_mut(|f| {
            let hit = distance_to_line(f.pos, from, to) < f.radius();
            if hit {
                cut.push((f.item, f.pos, f.vel));
            }
            !hit
        });
        let along = (to - from).normalize_or(Vec2::X);
        for (item, pos, vel) in cut {
            match item {
                Item::Fruit(kind) => self.cut_fruit(kind, pos, vel, along),
                Item::Bomb => {
                    self.lives = self.lives.saturating_sub(1);
                    self.flash = FLASH_TIME;
                    self.combo = 0;
                    self.note("Boom!", pos);
                    self.splash(pos, ui::ACCENT, 30);
                }
            }
        }
    }

    fn cut_fruit(&mut self, kind: usize, pos: Vec2, vel: Vec2, along: Vec2) {
        self.started = true;
        self.score += FRUIT_POINTS;
        self.combo += 1;
        self.combo_age = 0.0;
        for side in [-1.0, 1.0] {
            let away = along.perp() * side;
            self.halves.push(Half {
                kind,
                pos: pos + away * 5.0,
                vel: vel * 0.6 + away * 110.0 + along * 40.0,
                angle: (-away).to_angle(),
                spin: side * 2.5,
            });
        }
        self.splash(pos, KINDS[kind].flesh, 14);
    }

    fn splash(&mut self, pos: Vec2, color: Color, count: u32) {
        for _ in 0..count {
            let dir = Vec2::from_angle(gen_range(0.0, std::f32::consts::TAU));
            self.drops.push(Drop {
                pos,
                vel: dir * gen_range(60.0, 320.0),
                color,
                age: 0.0,
            });
        }
    }

    fn note(&mut self, text: impl Into<String>, pos: Vec2) {
        self.notes.push(Note {
            text: text.into(),
            pos: pos.clamp(vec2(120.0, 120.0), vec2(ui::WIDTH - 120.0, 520.0)),
            age: 0.0,
        });
    }

    fn finish_combo(&mut self, dt: f32) {
        self.combo_age += dt;
        if self.combo == 0 || self.combo_age < COMBO_TIME {
            return;
        }
        if self.combo >= COMBO_MIN {
            let bonus = FRUIT_POINTS * self.combo;
            self.score += bonus;
            self.note(format!("{} combo +{bonus}", self.combo), self.blade);
        }
        self.combo = 0;
    }

    /// Whether `new` keeps away from every bomb, or from every fruit if it is one.
    fn is_clear(&self, new: &Flyer) -> bool {
        let is_bomb = |f: &Flyer| f.item == Item::Bomb;
        self.flyers
            .iter()
            .filter(|f| is_bomb(f) != is_bomb(new))
            .all(|f| closest(f, new) >= BOMB_GAP)
    }

    /// Throws more at once, more often and with more bombs as time passes.
    fn throw_group(&mut self) {
        let most = (2 + (self.time / 15.0) as i32).min(5);
        for _ in 0..gen_range(1, most + 1) {
            let fruit = Flyer::launch(Item::Fruit(gen_range(0, KINDS.len())));
            if self.is_clear(&fruit) {
                self.flyers.push(fruit);
            }
        }
        if self.time > SAFE_TIME && gen_range(0.0, 1.0) < (0.2 + self.time * 0.004).min(0.55) {
            // On a crowded screen there may be no room for a bomb.
            let bomb = (0..30)
                .map(|_| Flyer::launch(Item::Bomb))
                .find(|bomb| self.is_clear(bomb));
            self.flyers.extend(bomb);
        }
        self.next_throw = gen_range(0.9, 1.3) * (1.6 - self.time * 0.008).max(0.8);
    }

    fn move_things(&mut self, dt: f32) {
        for f in &mut self.flyers {
            f.angle += f.spin * dt;
            if self.started {
                f.vel.y += GRAVITY * dt;
                f.pos += f.vel * dt;
            }
        }
        let mut missed = Vec::new();
        self.flyers.retain(|f| {
            let gone = f.vel.y > 0.0 && f.pos.y > ui::HEIGHT + 50.0;
            if gone && f.item != Item::Bomb {
                missed.push(f.pos);
            }
            !gone
        });
        for pos in missed {
            self.lives = self.lives.saturating_sub(1);
            self.note("Missed", pos);
        }
        for h in &mut self.halves {
            h.vel.y += GRAVITY * dt;
            h.pos += h.vel * dt;
            h.angle += h.spin * dt;
        }
        self.halves.retain(|h| h.pos.y < ui::HEIGHT + 60.0);
        for d in &mut self.drops {
            d.vel.y += GRAVITY * dt;
            d.pos += d.vel * dt;
            d.age += dt;
        }
        self.drops.retain(|d| d.age < 0.7);
        for n in &mut self.notes {
            n.age += dt;
        }
        self.notes.retain(|n| n.age < 1.0);
    }
}

fn draw_fruit(kind: usize, pos: Vec2, angle: f32) {
    let Kind { radius, skin, .. } = KINDS[kind];
    draw_circle(pos.x, pos.y, radius, skin);
    let turn = Vec2::from_angle(angle);
    let at = |x: f32, y: f32| pos + turn.rotate(vec2(x, y)) * radius;
    if kind == 0 {
        // Watermelon stripes
        for x in [-0.55, 0.0, 0.55] {
            let (a, b) = (at(x, -0.78), at(x, 0.78));
            draw_line(a.x, a.y, b.x, b.y, 6.0, Color::new(0.11, 0.38, 0.18, 1.0));
        }
    } else {
        let (a, b) = (at(0.0, -0.85), at(0.12, -1.25));
        draw_line(a.x, a.y, b.x, b.y, 4.0, Color::new(0.42, 0.30, 0.18, 1.0));
        let leaf = Color::new(0.35, 0.70, 0.32, 1.0);
        draw_triangle(at(0.05, -1.0), at(0.5, -1.25), at(0.4, -0.95), leaf);
    }
    let shine = pos + vec2(-0.35, -0.4) * radius;
    draw_circle(shine.x, shine.y, radius * 0.18, Color::new(1.0, 1.0, 1.0, 0.45));
}

fn draw_half(half: &Half) {
    let Kind {
        radius,
        skin,
        flesh,
    } = KINDS[half.kind];
    // The round side points away from `angle`.
    let fan = |r: f32, color: Color| {
        let edge = |i: i32| {
            let turn = half.angle + std::f32::consts::FRAC_PI_2;
            half.pos + Vec2::from_angle(turn + i as f32 / 12.0 * std::f32::consts::PI) * r
        };
        (0..12).for_each(|i| draw_triangle(half.pos, edge(i), edge(i + 1), color));
    };
    fan(radius, skin);
    fan(radius * 0.84, flesh);
}

fn draw_bomb(pos: Vec2, angle: f32, time: f32) {
    draw_circle(pos.x, pos.y, BOMB_RADIUS + 3.0, RED);
    draw_circle(pos.x, pos.y, BOMB_RADIUS, Color::new(0.13, 0.14, 0.18, 1.0));
    let dir = Vec2::from_angle(angle);
    let (a, b) = (pos + dir * BOMB_RADIUS, pos + dir * (BOMB_RADIUS + 14.0));
    draw_line(a.x, a.y, b.x, b.y, 5.0, ui::MUTED);
    let spark = 5.0 + 3.0 * (time * 30.0).sin();
    draw_circle(b.x, b.y, spark, ui::ACCENT);
    for turn in [0.8, -0.8] {
        let d = Vec2::from_angle(angle + turn) * 12.0;
        draw_line(pos.x - d.x, pos.y - d.y, pos.x + d.x, pos.y + d.y, 5.0, RED);
    }
}

impl Game for Slicer {
    fn update(&mut self, input: &Input, dt: f32) {
        self.time += dt;
        self.move_blade(input, dt);
        if let Some(slash) = self.slash() {
            self.cut(slash);
        }
        let now = self.time;
        // Always keep the newest, so a slash can go on after a blur.
        while self.trail.len() > 1 && now - self.trail[0].0 > TRAIL_TIME {
            self.trail.pop_front();
        }
        self.finish_combo(dt);
        self.flash = (self.flash - dt).max(0.0);
        self.move_things(dt);
        if self.started {
            self.next_throw -= dt;
            if self.next_throw <= 0.0 {
                self.throw_group();
            }
        } else {
            // Time spent getting ready doesn't make the game harder.
            let wait = self.time;
            self.time = 0.0;
            self.trail.iter_mut().for_each(|(t, _)| *t -= wait);
        }
    }

    fn draw(&self) {
        let wood = Color::new(0.20, 0.14, 0.12, 1.0);
        draw_rectangle(0.0, ui::TOP, ui::WIDTH, ui::HEIGHT - ui::TOP, wood);
        for i in 0..7 {
            let y = ui::TOP + i as f32 * 80.0;
            draw_rectangle(0.0, y, ui::WIDTH, 3.0, Color::new(0.14, 0.09, 0.08, 1.0));
        }
        for d in &self.drops {
            let color = Color::new(d.color.r, d.color.g, d.color.b, 1.0 - d.age / 0.7);
            draw_circle(d.pos.x, d.pos.y, 5.0, color);
        }
        self.halves.iter().for_each(draw_half);
        for f in &self.flyers {
            match f.item {
                Item::Fruit(kind) => draw_fruit(kind, f.pos, f.angle),
                Item::Bomb => draw_bomb(f.pos, f.angle, self.time),
            }
        }
        // The blade's trail is thin and faint at its old end.
        for (i, (a, b)) in self.trail.iter().zip(self.trail.iter().skip(1)).enumerate() {
            let t = (i + 1) as f32 / self.trail.len() as f32;
            let color = Color::new(0.85, 0.95, 1.0, 0.2 + 0.8 * t);
            draw_line(a.1.x, a.1.y, b.1.x, b.1.y, 2.0 + 7.0 * t, color);
        }
        draw_circle(self.blade.x, self.blade.y, 5.0, WHITE);

        for i in 0..LIVES {
            let color = if i < self.lives { RED } else { ui::LINE };
            let x = 24.0 + i as f32 * 28.0;
            draw_circle(x - 4.5, 62.0, 6.0, color);
            draw_circle(x + 4.5, 62.0, 6.0, color);
            let (a, b) = (vec2(x - 10.0, 65.0), vec2(x + 10.0, 65.0));
            draw_triangle(a, b, vec2(x, 77.0), color);
        }
        for n in &self.notes {
            let y = n.pos.y - 40.0 * n.age;
            let dark = Color::new(0.0, 0.0, 0.0, 0.6);
            ui::text_centered(&n.text, n.pos.x + 2.0, y + 2.0, 34.0, dark);
            ui::text_centered(&n.text, n.pos.x, y, 34.0, ui::ACCENT);
        }
        if self.flash > 0.0 {
            let color = Color::new(1.0, 0.9, 0.8, self.flash / FLASH_TIME * 0.7);
            draw_rectangle(0.0, ui::TOP, ui::WIDTH, ui::HEIGHT - ui::TOP, color);
        }
        if !self.started {
            let cx = ui::WIDTH / 2.0;
            ui::text_centered("Slash the melon to start", cx, 180.0, 34.0, ui::TEXT);
            let hint = "Swipe the mouse, no button needed, or press C to use your hand";
            ui::text_centered(hint, cx, 420.0, 20.0, ui::MUTED);
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        if self.lives > 0 {
            Status::Playing
        } else {
            Status::Lost
        }
    }

    fn info(&self) -> String {
        match self.combo {
            0..COMBO_MIN => format!("Lives {}", self.lives),
            n => format!("Combo {n}"),
        }
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Pointer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn at(pos: Vec2) -> Input {
        Input {
            mouse: pos,
            ..Default::default()
        }
    }

    /// A started game with nothing thrown for a while.
    fn quiet() -> Slicer {
        let mut g = Slicer::new();
        g.started = true;
        g.flyers.clear();
        g.next_throw = 1000.0;
        g
    }

    fn put(g: &mut Slicer, item: Item, x: f32) {
        g.flyers.push(Flyer {
            item,
            pos: vec2(x, 300.0),
            vel: Vec2::ZERO,
            angle: 0.0,
            spin: 0.0,
        });
    }

    /// Moves the mouse from x 100 to 700 at y 300.
    fn swipe(g: &mut Slicer, speed: f32) {
        let mut x = 100.0;
        while x < 700.0 {
            g.update(&at(vec2(x, 300.0)), DT);
            x += speed * DT;
        }
    }

    #[test]
    fn the_first_cut_starts_the_game() {
        let mut g = Slicer::new();
        for _ in 0..600 {
            g.update(&at(vec2(100.0, 300.0)), DT);
        }
        assert!(!g.started && g.lives == LIVES && g.time == 0.0);
        swipe(&mut g, 2000.0);
        assert!(g.started);
        assert_eq!(g.score, FRUIT_POINTS);
    }

    #[test]
    fn only_a_fast_blade_cuts() {
        let mut slow = Slicer::new();
        swipe(&mut slow, 200.0);
        assert!(!slow.started);
        let mut fast = Slicer::new();
        swipe(&mut fast, 1200.0);
        assert!(fast.started);
    }

    #[test]
    fn three_in_one_slash_is_a_combo() {
        let mut g = quiet();
        for x in [300.0, 400.0, 500.0] {
            put(&mut g, Item::Fruit(1), x);
        }
        swipe(&mut g, 4000.0);
        for _ in 0..30 {
            g.update(&at(vec2(700.0, 300.0)), DT);
        }
        assert_eq!(g.score, 3 * FRUIT_POINTS + 3 * FRUIT_POINTS);
    }

    #[test]
    fn bombs_and_missed_fruit_cost_lives_but_missed_bombs_do_not() {
        let mut g = quiet();
        put(&mut g, Item::Bomb, 400.0);
        swipe(&mut g, 4000.0);
        assert_eq!((g.lives, g.score), (LIVES - 1, 0));
        put(&mut g, Item::Bomb, 300.0);
        put(&mut g, Item::Fruit(2), 500.0);
        for _ in 0..180 {
            g.update(&at(vec2(700.0, 300.0)), DT);
        }
        assert!(g.flyers.is_empty());
        assert_eq!(g.lives, LIVES - 2);
    }

    /// A hand moves across the fruit but is unseen from x 250 to 550 for `gap`.
    fn slash_with_gap(gap: f32) -> Slicer {
        let mut g = Slicer::new();
        let show = |g: &mut Slicer, x: f32, visible: bool, frames: u32| {
            let pos = vec2(x, 300.0);
            let hand = Hand::Seen {
                pos,
                time: 0.0,
                pinch: None,
            };
            let input = Input {
                mouse: pos,
                hand: if visible { hand } else { Hand::Missing },
                ..Default::default()
            };
            (0..frames).for_each(|_| g.update(&input, DT));
        };
        show(&mut g, 150.0, true, 4);
        show(&mut g, 250.0, true, 4);
        show(&mut g, 250.0, false, (gap / DT) as u32);
        show(&mut g, 550.0, true, 4);
        g
    }

    #[test]
    fn a_slash_survives_a_blur_but_not_a_long_absence() {
        assert!(slash_with_gap(0.15).started);
        assert!(!slash_with_gap(1.0).started);
    }

    #[test]
    fn a_hand_that_appears_does_not_cut_what_is_on_the_way() {
        let mut g = Slicer::new();
        let mouse = vec2(100.0, 300.0);
        (0..30).for_each(|_| g.update(&at(mouse), DT));
        let hand = Hand::Seen {
            pos: Vec2::ZERO,
            time: 0.0,
            pinch: None,
        };
        let input = Input {
            mouse: vec2(700.0, 300.0),
            hand,
            ..Default::default()
        };
        (0..30).for_each(|_| g.update(&input, DT));
        assert!(!g.started);
    }

    #[test]
    fn the_mouse_cuts_while_the_camera_sees_no_hand() {
        let mut g = Slicer::new();
        for i in 0..20 {
            let input = Input {
                mouse: vec2(200.0 + i as f32 * 20.0, 300.0),
                hand: Hand::Missing,
                ..Default::default()
            };
            g.update(&input, DT);
        }
        assert!(g.started);
    }

    #[test]
    fn a_trembling_hand_does_not_cut() {
        let mut g = Slicer::new();
        for i in 0..600 {
            // A new camera picture every four frames, a few units off.
            let shake = if i / 4 % 2 == 0 { 6.0 } else { -6.0 };
            g.update(&at(vec2(400.0 + shake, 300.0)), DT);
        }
        assert!(!g.started);
    }

    #[test]
    fn everything_thrown_can_be_reached() {
        for _ in 0..300 {
            let mut g = quiet();
            g.flyers.push(Flyer::launch(Item::Fruit(0)));
            let mut top = f32::MAX;
            while !g.flyers.is_empty() {
                let pos = g.flyers[0].pos;
                top = top.min(pos.y);
                assert!((40.0..760.0).contains(&pos.x), "{pos}");
                g.move_things(DT);
            }
            assert!((ui::TOP + 44.0..340.0).contains(&top), "{top}");
        }
    }

    #[test]
    fn bombs_keep_away_from_fruit() {
        let mut bombs = 0;
        for _ in 0..200 {
            let mut g = quiet();
            g.time = 60.0;
            for _ in 0..3 {
                g.throw_group();
                (0..40).for_each(|_| g.move_things(DT));
            }
            for _ in 0..150 {
                g.move_things(DT);
                for bomb in g.flyers.iter().filter(|f| f.item == Item::Bomb) {
                    bombs += 1;
                    for f in g.flyers.iter().filter(|f| f.item != Item::Bomb) {
                        let gap = f.pos.distance(bomb.pos);
                        assert!(gap > BOMB_GAP - 10.0, "gap {gap}");
                    }
                }
            }
        }
        assert!(bombs > 0);
    }

    #[test]
    fn a_good_player_lasts_and_an_idle_one_loses() {
        let mut g = Slicer::new();
        swipe(&mut g, 2000.0);
        let mut frame = 0;
        while g.status() == Status::Playing && g.time < 60.0 {
            frame += 1;
            // Slash through one fruit at a time, away from any bomb.
            let bombs: Vec<Vec2> = (g.flyers.iter())
                .filter(|f| f.item == Item::Bomb)
                .map(|f| f.pos)
                .collect();
            let target = g.flyers.iter().find(|f| {
                f.item != Item::Bomb
                    && f.pos.y < 540.0
                    && bombs.iter().all(|b| b.distance(f.pos) > 80.0)
            });
            let Some(pos) = target.map(|f| f.pos) else {
                g.trail.clear();
                g.update(&at(g.blade), DT);
                continue;
            };
            let side = if frame % 2 == 0 { 40.0 } else { -40.0 };
            g.trail.clear();
            g.blade = pos - vec2(side, 0.0);
            g.trail.push_back((g.time, g.blade));
            g.mouse = Some(g.blade);
            g.update(&at(pos + vec2(side, 0.0)), DT);
        }
        assert!(g.time >= 60.0, "lost after {} with {}", g.time, g.score);

        let mut idle = Slicer::new();
        swipe(&mut idle, 2000.0);
        while idle.status() == Status::Playing {
            idle.update(&at(vec2(0.0, 0.0)), DT);
            assert!(idle.time < 60.0);
        }
    }
}
