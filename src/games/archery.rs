use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Hand, HandStyle, Input, Status, ui};

const TARGET: Vec2 = vec2(ui::WIDTH / 2.0, 290.0);
const ARROWS: usize = 3;

struct Round {
    meters: u32,
    /// Radius of the target on the screen.
    radius: f32,
    /// Strongest wind, in screen units of drift.
    wind: f32,
}

const ROUNDS: [Round; 4] = [
    Round {
        meters: 30,
        radius: 150.0,
        wind: 15.0,
    },
    Round {
        meters: 50,
        radius: 120.0,
        wind: 40.0,
    },
    Round {
        meters: 70,
        radius: 95.0,
        wind: 65.0,
    },
    Round {
        meters: 90,
        radius: 72.0,
        wind: 90.0,
    },
];
/// Units of drift per m/s shown.
const DRIFT_PER_WIND: f32 = 10.0;

/// Time to pull the string all the way.
const DRAW_TIME: f32 = 0.8;
/// Arms tire: after this long at full draw, the bow shakes more and more.
const STEADY_TIME: f32 = 2.0;
/// Pulls weaker than this put the arrow back.
const MIN_PULL: f32 = 0.25;
/// How far an arrow drops with hardly any pull.
const WEAK_DROP: f32 = 260.0;
const FLIGHT_TIME: f32 = 0.55;
const RESULT_TIME: f32 = 1.5;
const KEY_SPEED: f32 = 170.0;

const RED: Color = Color::new(0.90, 0.27, 0.30, 1.0);
/// From the outside in, two rings each.
const RING_COLORS: [Color; 5] = [
    Color::new(0.95, 0.95, 0.95, 1.0),
    Color::new(0.16, 0.17, 0.21, 1.0),
    Color::new(0.27, 0.58, 0.92, 1.0),
    RED,
    Color::new(0.99, 0.82, 0.25, 1.0),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Aiming,
    Flying { time: f32, from: Vec2, to: Vec2 },
    Result { time: f32, points: u32 },
}

pub struct Archery {
    round: usize,
    /// Where arrows of this round hit, and their points.
    hits: Vec<(Vec2, u32)>,
    aim: Vec2,
    /// Where the mouse or hand wants the aim, until the keys are used.
    goal: Option<Vec2>,
    /// Mouse position last frame, to notice when it moves.
    mouse: Option<Vec2>,
    /// Time the string has been pulled.
    pull: Option<f32>,
    /// Whether the hand pulls it, rather than the mouse or Space.
    pull_by_hand: bool,
    /// Drift to the right, in screen units.
    wind: f32,
    time: f32,
    phase: Phase,
    score: u32,
    status: Status,
}

impl Default for Archery {
    fn default() -> Self {
        Self::new()
    }
}

/// Points for an arrow this far from the middle.
fn points_at(distance: f32, radius: f32) -> u32 {
    10u32.saturating_sub((distance / radius * 10.0) as u32)
}

impl Archery {
    pub fn new() -> Self {
        let mut game = Self {
            round: 0,
            hits: Vec::new(),
            aim: TARGET + vec2(60.0, 80.0),
            goal: None,
            mouse: None,
            pull: None,
            pull_by_hand: false,
            wind: 0.0,
            time: 0.0,
            phase: Phase::Aiming,
            score: 0,
            status: Status::Playing,
        };
        game.change_wind();
        game
    }

    fn change_wind(&mut self) {
        let most = ROUNDS[self.round].wind;
        self.wind = gen_range(-most, most);
    }

    fn strength(&self) -> f32 {
        self.pull.map_or(0.0, |t| (t / DRAW_TIME).min(1.0))
    }

    /// Where the bow points: near the aim, but never quite still.
    fn sight(&self) -> Vec2 {
        let tired = self.pull.map_or(0.0, |t| (t - DRAW_TIME - STEADY_TIME).max(0.0));
        let sway = 4.0 + 12.0 * tired.min(4.0);
        let t = self.time;
        self.aim + vec2((t * 1.7).sin() + (t * 2.9).sin() * 0.5, (t * 2.3).cos()) * sway
    }

    /// Where an arrow aimed at `sight` lands.
    fn landing(&self, sight: Vec2, strength: f32) -> Vec2 {
        sight + vec2(self.wind, WEAK_DROP * (1.0 - strength).powi(2))
    }

    fn move_aim(&mut self, input: &Input, dt: f32) {
        let axis = |minus: bool, plus: bool| plus as i32 as f32 - minus as i32 as f32;
        let dir = vec2(axis(input.left, input.right), axis(input.up, input.down));
        self.aim += dir.normalize_or_zero() * KEY_SPEED * dt;
        if dir != Vec2::ZERO {
            self.goal = None;
        }
        if input.click || self.mouse.is_some_and(|m| m != input.mouse) {
            self.goal = Some(input.mouse);
        }
        if let Some(goal) = self.goal {
            // Glide, so that a trembling hand or letting go matters less.
            self.aim += (goal - self.aim) * (9.0 * dt).min(1.0);
        }
        self.mouse = Some(input.mouse);
        self.aim = self.aim.clamp(
            vec2(40.0, ui::TOP + 30.0),
            vec2(ui::WIDTH - 40.0, ui::HEIGHT - 60.0),
        );
    }

    fn handle_bow(&mut self, input: &Input, dt: f32) {
        let holding = input.fire || input.mouse_down;
        match self.pull {
            None if input.fire_pressed || input.click => {
                self.pull = Some(0.0);
                self.pull_by_hand = input.click && matches!(input.hand, Hand::Seen { .. });
            }
            None => {}
            Some(time) if holding => self.pull = Some(time + dt),
            Some(_) => {
                let strength = self.strength();
                self.pull = None;
                // Losing sight of the hand is not letting go.
                let lost = self.pull_by_hand && input.hand == Hand::Missing;
                if strength >= MIN_PULL && !lost {
                    let from = self.sight();
                    self.phase = Phase::Flying {
                        time: 0.0,
                        from,
                        to: self.landing(from, strength),
                    };
                }
            }
        }
    }

    fn next_arrow(&mut self) {
        self.phase = Phase::Aiming;
        if self.hits.len() == ARROWS {
            if self.round + 1 == ROUNDS.len() {
                // There is no opponent, so the end is like any other high score.
                self.status = Status::Lost;
                return;
            }
            self.round += 1;
            self.hits.clear();
            self.change_wind();
        }
    }

    fn draw_field(&self) {
        let sky = Color::new(0.42, 0.66, 0.86, 1.0);
        draw_rectangle(0.0, ui::TOP, ui::WIDTH, 350.0, sky);
        for (x, y, r) in [(140.0, 110.0, 24.0), (620.0, 90.0, 28.0), (400.0, 75.0, 18.0)] {
            // Clouds drift with the wind.
            let x = (x + self.time * self.wind * 0.3).rem_euclid(ui::WIDTH + 200.0) - 100.0;
            for (dx, dr) in [(-1.1, 0.75), (0.0, 1.0), (1.1, 0.7)] {
                draw_circle(x + dx * r, y, r * dr, Color::new(1.0, 1.0, 1.0, 0.8));
            }
        }
        for i in 0..12 {
            let r = 50.0 + (i * 37 % 40) as f32;
            let green = Color::new(0.16, 0.40, 0.25, 1.0);
            draw_circle(i as f32 * 75.0, 395.0, r, green);
        }
        let grass = Color::new(0.34, 0.62, 0.33, 1.0);
        draw_rectangle(0.0, 385.0, ui::WIDTH, ui::HEIGHT - 385.0, grass);
        for i in 0..4 {
            // Mown stripes
            let y = 385.0 + (i * i) as f32 * 14.0;
            let light = Color::new(0.38, 0.67, 0.37, 1.0);
            draw_rectangle(0.0, y, ui::WIDTH, 7.0 + i as f32 * 5.0, light);
        }
    }

    fn draw_target(&self) {
        let r = ROUNDS[self.round].radius;
        let wood = Color::new(0.45, 0.31, 0.20, 1.0);
        for side in [-1.0, 1.0] {
            let foot = TARGET + vec2(side * r * 0.85, r + 45.0);
            draw_line(TARGET.x, TARGET.y - r, foot.x, foot.y, 8.0, wood);
        }
        ui::big_circle(TARGET.x, TARGET.y, r + 6.0, wood);
        for ring in 0..10 {
            let size = r * (10 - ring) as f32 / 10.0;
            let line = if ring == 2 || ring == 3 { ui::MUTED } else { ui::BACKGROUND };
            ui::big_circle(TARGET.x, TARGET.y, size, line);
            ui::big_circle(TARGET.x, TARGET.y, size - 1.2, RING_COLORS[ring / 2]);
        }
        for &(hit, _) in &self.hits {
            // An arrow seen from behind
            draw_circle(hit.x, hit.y, 5.0, BLACK);
            for angle in [0.5f32, 2.6, 4.7] {
                let end = hit + Vec2::from_angle(angle) * 12.0;
                draw_line(hit.x, hit.y, end.x, end.y, 4.0, Color::new(0.55, 0.95, 0.45, 1.0));
            }
        }
    }

    fn draw_wind(&self) {
        let (cx, y) = (700.0, 86.0);
        draw_rectangle(620.0, 52.0, 160.0, 66.0, Color::new(0.02, 0.02, 0.05, 0.7));
        let speed = self.wind.abs() / DRIFT_PER_WIND;
        ui::text_centered(&format!("Wind {speed:.1}"), cx, 72.0, 20.0, ui::TEXT);
        let dir = self.wind.signum();
        let half = 12.0 + speed * 5.0;
        let tip = cx + dir * half;
        draw_line(cx - dir * half, y + 12.0, tip, y + 12.0, 4.0, ui::ACCENT);
        draw_triangle(
            vec2(tip + dir * 10.0, y + 12.0),
            vec2(tip, y + 4.0),
            vec2(tip, y + 20.0),
            ui::ACCENT,
        );
    }

    fn draw_bow(&self) {
        let sight = self.sight();
        let strength = self.strength();
        let hand = vec2(sight.x, ui::HEIGHT + 10.0);
        let wood = Color::new(0.50, 0.28, 0.16, 1.0);
        // The bow lies flat, below the sight; its string comes back when pulled.
        let grip = hand - vec2(0.0, 105.0);
        let tip = |side: f32| grip + vec2(side * (150.0 - 25.0 * strength), 30.0 + 22.0 * strength);
        let nock = grip + vec2(0.0, 34.0 + 66.0 * strength);
        for side in [-1.0, 1.0] {
            let mut last = grip;
            for i in 1..=8 {
                let t = i as f32 / 8.0;
                let end = tip(side);
                let next = vec2(
                    grip.x + (end.x - grip.x) * t,
                    grip.y + (end.y - grip.y) * t * t,
                );
                draw_line(last.x, last.y, next.x, next.y, 11.0 - 6.0 * t, wood);
                last = next;
            }
            draw_line(tip(side).x, tip(side).y, nock.x, nock.y, 2.0, ui::TEXT);
        }
        let head = grip - vec2(0.0, 26.0);
        draw_line(nock.x, nock.y, head.x, head.y, 5.0, Color::new(0.85, 0.72, 0.48, 1.0));
        draw_triangle(
            head - vec2(0.0, 14.0),
            head - vec2(7.0, 0.0),
            head + vec2(7.0, 0.0),
            ui::MUTED,
        );

        // The sight closes as the string is pulled.
        let ready = strength >= 1.0;
        let color = if ready { Color::new(0.2, 1.0, 0.4, 1.0) } else { WHITE };
        let r = 34.0 - 20.0 * strength;
        draw_circle_lines(sight.x, sight.y, r + 1.5, 6.0, Color::new(0.0, 0.0, 0.0, 0.5));
        draw_circle_lines(sight.x, sight.y, r, 3.0, color);
        draw_circle(sight.x, sight.y, 3.5, BLACK);
        draw_circle(sight.x, sight.y, 2.5, color);
    }
}

impl Game for Archery {
    fn update(&mut self, input: &Input, dt: f32) {
        self.time += dt;
        self.move_aim(input, dt);
        match &mut self.phase {
            Phase::Aiming => self.handle_bow(input, dt),
            Phase::Flying { time, to, .. } => {
                *time += dt;
                if *time >= FLIGHT_TIME {
                    let hit = *to;
                    let points = points_at(hit.distance(TARGET), ROUNDS[self.round].radius);
                    self.score += points;
                    self.hits.push((hit, points));
                    self.phase = Phase::Result { time: 0.0, points };
                }
            }
            Phase::Result { time, .. } => {
                *time += dt;
                if *time >= RESULT_TIME {
                    self.next_arrow();
                }
            }
        }
    }

    fn draw(&self) {
        self.draw_field();
        self.draw_target();
        self.draw_wind();
        let cx = ui::WIDTH / 2.0;
        match self.phase {
            Phase::Aiming => {
                self.draw_bow();
                if self.round == 0 && self.hits.is_empty() && self.pull.is_none() {
                    let hint = "Hold the button, Space or a pinch to pull, and let go to shoot";
                    let dark = Color::new(0.02, 0.02, 0.05, 0.7);
                    draw_rectangle(cx - 310.0, 462.0, 620.0, 30.0, dark);
                    ui::text_centered(hint, cx, 483.0, 20.0, ui::TEXT);
                }
            }
            Phase::Flying { time, from, to } => {
                let t = time / FLIGHT_TIME;
                let start = vec2(from.x, ui::HEIGHT - 120.0);
                // Rises to the sight, then drifts and drops to where it lands.
                let p = start.lerp(from, t).lerp(to, t * t);
                let size = 1.0 - 0.8 * t;
                let shaft = Color::new(0.85, 0.72, 0.48, 1.0);
                draw_line(p.x, p.y, p.x, p.y + 90.0 * size, 6.0 * size, shaft);
                draw_circle(p.x, p.y + 90.0 * size, 7.0 * size, Color::new(0.55, 0.95, 0.45, 1.0));
            }
            Phase::Result { points, .. } => {
                let text = match points {
                    10 => "Bullseye! 10".to_string(),
                    0 => "Missed".to_string(),
                    n => n.to_string(),
                };
                let color = if points >= 9 { ui::ACCENT } else { WHITE };
                ui::text_centered(&text, cx + 2.0, 542.0, 56.0, BLACK);
                ui::text_centered(&text, cx, 540.0, 56.0, color);
            }
        }
        for i in 0..ARROWS {
            let (x, y) = (24.0 + i as f32 * 44.0, 56.0);
            draw_rectangle(x, y, 38.0, 34.0, Color::new(0.02, 0.02, 0.05, 0.7));
            if let Some((_, points)) = self.hits.get(i) {
                ui::text_centered(&points.to_string(), x + 19.0, y + 25.0, 26.0, ui::ACCENT);
            }
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        let meters = ROUNDS[self.round].meters;
        let arrow = (self.hits.len() + 1).min(ARROWS);
        format!("{meters} m   Arrow {arrow}/{ARROWS}")
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Pointer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn hold(g: &mut Archery, mouse: Vec2, seconds: f32) {
        for i in 0..(seconds / DT) as u32 {
            let input = Input {
                mouse,
                click: i == 0,
                mouse_down: true,
                ..Default::default()
            };
            g.aim = mouse;
            g.update(&input, DT);
        }
    }

    fn release(g: &mut Archery, mouse: Vec2) {
        let input = Input {
            mouse,
            ..Default::default()
        };
        g.update(&input, DT);
    }

    #[test]
    fn rings_score_from_ten_to_nothing() {
        assert_eq!(points_at(0.0, 100.0), 10);
        assert_eq!(points_at(9.9, 100.0), 10);
        assert_eq!(points_at(10.1, 100.0), 9);
        assert_eq!(points_at(99.0, 100.0), 1);
        assert_eq!(points_at(100.1, 100.0), 0);
        assert_eq!(points_at(900.0, 100.0), 0);
    }

    #[test]
    fn allowing_for_the_wind_scores_well_in_every_round() {
        let play = |allow: bool| {
            let mut g = Archery::new();
            while g.status == Status::Playing {
                let aim = TARGET - vec2(if allow { g.wind } else { 0.0 }, 0.0);
                hold(&mut g, aim, 1.0);
                release(&mut g, aim);
                assert_ne!(g.phase, Phase::Aiming);
                while g.phase != Phase::Aiming && g.status == Status::Playing {
                    release(&mut g, aim);
                }
            }
            g.score
        };
        let average = |allow| (0..20).map(|_| play(allow)).sum::<u32>() / 20;
        let (careful, careless) = (average(true), average(false));
        println!("allowing for wind {careful}, not {careless}, of 120");
        assert!(careful >= 108 && careless + 15 < careful);
    }

    #[test]
    fn weak_pulls_fall_short_and_tiny_ones_do_nothing() {
        let mut g = Archery::new();
        assert!(g.landing(TARGET, 0.4).y > g.landing(TARGET, 1.0).y + 50.0);
        hold(&mut g, TARGET, 0.1);
        release(&mut g, TARGET);
        assert_eq!((g.phase, g.pull), (Phase::Aiming, None));
    }

    #[test]
    fn losing_the_hand_does_not_shoot() {
        let mut g = Archery::new();
        let seen = Hand::Seen {
            pos: Vec2::ZERO,
            time: 0.0,
            pinch: None,
        };
        let mut input = Input {
            mouse: TARGET,
            hand: seen,
            click: true,
            mouse_down: true,
            ..Default::default()
        };
        g.update(&input, DT);
        input.click = false;
        (0..60).for_each(|_| g.update(&input, DT));
        assert_eq!(g.strength(), 1.0);
        input.hand = Hand::Missing;
        input.mouse_down = false;
        g.update(&input, DT);
        assert_eq!((g.phase, g.pull), (Phase::Aiming, None));
    }

    #[test]
    fn the_aim_reaches_a_mouse_that_has_stopped() {
        let mut g = Archery::new();
        release(&mut g, vec2(100.0, 100.0));
        (0..90).for_each(|_| release(&mut g, TARGET));
        assert!(g.aim.distance(TARGET) < 1.0);
    }

    #[test]
    fn space_works_too() {
        let mut g = Archery::new();
        let mut input = Input {
            fire: true,
            fire_pressed: true,
            ..Default::default()
        };
        g.update(&input, DT);
        input.fire_pressed = false;
        (0..60).for_each(|_| g.update(&input, DT));
        g.update(&Input::default(), DT);
        assert!(matches!(g.phase, Phase::Flying { .. }));
    }
}
