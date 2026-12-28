use macroquad::prelude::*;

use crate::{Game, Input, Status, ui};

const TILE: f32 = 40.0;
const START_ROW: usize = 13;
const MIDDLE_ROW: usize = 6;
const HOMES: usize = 5;
const HOP_POINTS: u32 = 10;
const HOME_POINTS: u32 = 50;
const LEVEL_POINTS: u32 = 200;
/// Half the frog's width when checking for collisions.
const HALF: f32 = 13.0;

/// A row of evenly spaced cars or logs.
struct Lane {
    /// Units per second; negative moves left.
    speed: f32,
    length: f32,
    spacing: f32,
    color: Color,
}

const fn lane(speed: f32, length: f32, spacing: f32, color: Color) -> Lane {
    Lane { speed, length, spacing, color }
}

const LOG: Color = Color::new(0.55, 0.38, 0.24, 1.0);

/// Rows 1 to 5.
const RIVER: [Lane; 5] = [
    lane(55.0, 150.0, 270.0, LOG),
    lane(-75.0, 120.0, 240.0, LOG),
    lane(95.0, 200.0, 330.0, LOG),
    lane(-50.0, 130.0, 230.0, LOG),
    lane(65.0, 170.0, 290.0, LOG),
];

/// Rows 7 to 12.
const ROAD: [Lane; 6] = [
    lane(-150.0, 44.0, 330.0, Color::new(0.94, 0.38, 0.42, 1.0)),
    lane(90.0, 90.0, 300.0, Color::new(0.62, 0.68, 0.80, 1.0)),
    lane(-110.0, 44.0, 220.0, Color::new(0.98, 0.76, 0.30, 1.0)),
    lane(130.0, 44.0, 270.0, Color::new(0.40, 0.70, 0.98, 1.0)),
    lane(-70.0, 90.0, 280.0, Color::new(0.68, 0.50, 0.95, 1.0)),
    lane(75.0, 44.0, 200.0, Color::new(0.45, 0.85, 0.55, 1.0)),
];

fn lane_at(row: usize) -> Option<&'static Lane> {
    match row {
        1..=5 => Some(&RIVER[row - 1]),
        7..=12 => Some(&ROAD[row - 7]),
        _ => None,
    }
}

fn is_river(row: usize) -> bool {
    (1..MIDDLE_ROW).contains(&row)
}

fn row_y(row: usize) -> f32 {
    ui::TOP + row as f32 * TILE
}

fn home_x(i: usize) -> f32 {
    80.0 + i as f32 * 160.0
}

impl Lane {
    /// Left edges of everything in the lane at time `t`.
    fn items(&self, t: f32) -> impl Iterator<Item = f32> {
        let count = ((ui::WIDTH + self.length) / self.spacing).ceil();
        let loop_len = count * self.spacing;
        let (speed, spacing, length) = (self.speed, self.spacing, self.length);
        (0..count as u32)
            .map(move |i| (i as f32 * spacing + speed * t).rem_euclid(loop_len) - length)
    }
}

#[derive(Clone)]
pub struct Crossing {
    /// Center of the frog.
    x: f32,
    row: usize,
    /// The furthest row reached by this frog, for scoring.
    best_row: usize,
    facing: Vec2,
    /// Lane time. It runs faster on later levels.
    time: f32,
    homes: [bool; HOMES],
    level: u32,
    lives: u32,
    score: u32,
}

impl Default for Crossing {
    fn default() -> Self {
        Self::new()
    }
}

impl Crossing {
    pub fn new() -> Self {
        Self {
            x: ui::WIDTH / 2.0,
            row: START_ROW,
            best_row: START_ROW,
            facing: vec2(0.0, -1.0),
            time: 0.0,
            homes: [false; HOMES],
            level: 1,
            lives: 3,
            score: 0,
        }
    }

    fn pace(&self) -> f32 {
        (1.0 + 0.15 * (self.level - 1) as f32).min(2.0)
    }

    fn restart_frog(&mut self) {
        self.x = ui::WIDTH / 2.0;
        self.row = START_ROW;
        self.best_row = START_ROW;
        self.facing = vec2(0.0, -1.0);
    }

    fn hop(&mut self, dx: f32, dy: i32) {
        self.facing = vec2(dx, dy as f32);
        if dy < 0 && self.row == 1 {
            self.enter_home();
            return;
        }
        self.x = (self.x + dx * TILE).clamp(TILE / 2.0, ui::WIDTH - TILE / 2.0);
        self.row = (self.row as i32 + dy).clamp(1, START_ROW as i32) as usize;
        if self.row < self.best_row {
            self.best_row = self.row;
            self.score += HOP_POINTS;
        }
    }

    /// Hops into the home ahead. Blocked by the bank or a home already taken.
    fn enter_home(&mut self) {
        let Some(i) = (0..HOMES).find(|&i| (home_x(i) - self.x).abs() < 28.0) else {
            return;
        };
        if self.homes[i] {
            return;
        }
        self.homes[i] = true;
        self.score += HOME_POINTS;
        self.restart_frog();
        if self.homes.iter().all(|&h| h) {
            self.homes = [false; HOMES];
            self.level += 1;
            self.score += LEVEL_POINTS;
        }
    }

    /// Whether the frog has been run over, or is in the water.
    fn is_dead(&self) -> bool {
        let Some(lane) = lane_at(self.row) else {
            return false;
        };
        let mut items = lane.items(self.time);
        if is_river(self.row) {
            let off_screen = self.x < 0.0 || self.x > ui::WIDTH;
            // The frog's middle must be on the log.
            off_screen || !items.any(|x| (x - 4.0..x + lane.length + 4.0).contains(&self.x))
        } else {
            items.any(|x| self.x + HALF > x && self.x - HALF < x + lane.length)
        }
    }
}

impl Game for Crossing {
    fn update(&mut self, input: &Input, dt: f32) {
        let dt = dt * self.pace();
        self.time += dt;
        if is_river(self.row)
            && let Some(lane) = lane_at(self.row)
        {
            self.x += lane.speed * dt;
        }

        if input.up_pressed {
            self.hop(0.0, -1);
        } else if input.down_pressed {
            self.hop(0.0, 1);
        } else if input.left_pressed {
            self.hop(-1.0, 0);
        } else if input.right_pressed {
            self.hop(1.0, 0);
        }

        if self.is_dead() {
            self.lives -= 1;
            self.restart_frog();
        }
    }

    fn draw(&self) {
        let grass = Color::new(0.13, 0.28, 0.19, 1.0);
        for row in 0..=START_ROW {
            let color = match row {
                1..=5 => Color::new(0.09, 0.20, 0.38, 1.0),
                7..=12 => Color::new(0.10, 0.11, 0.15, 1.0),
                _ => grass,
            };
            draw_rectangle(0.0, row_y(row), ui::WIDTH, TILE, color);
        }
        for row in 8..=12 {
            let mut x = 10.0;
            while x < ui::WIDTH {
                draw_rectangle(x, row_y(row) - 1.0, 20.0, 2.0, ui::LINE);
                x += 40.0;
            }
        }
        for (i, &taken) in self.homes.iter().enumerate() {
            let x = home_x(i);
            let water = Color::new(0.09, 0.20, 0.38, 1.0);
            draw_rectangle(x - 26.0, row_y(0) + 4.0, 52.0, TILE - 4.0, water);
            if taken {
                draw_frog(vec2(x, row_y(0) + TILE / 2.0), vec2(0.0, 1.0));
            }
        }

        for row in 1..START_ROW {
            let Some(lane) = lane_at(row) else { continue };
            let y = row_y(row) + 5.0;
            let h = TILE - 10.0;
            for x in lane.items(self.time) {
                draw_rectangle(x, y, lane.length, h, lane.color);
                if is_river(row) {
                    for groove in [9.0, 19.0] {
                        let color = Color::new(0.42, 0.28, 0.17, 1.0);
                        draw_rectangle(x + 8.0, y + groove, lane.length - 16.0, 2.0, color);
                    }
                } else {
                    // The windscreen shows which way the car is going.
                    let front = if lane.speed > 0.0 { lane.length - 16.0 } else { 8.0 };
                    draw_rectangle(x + front, y + 4.0, 8.0, h - 8.0, ui::BACKGROUND);
                }
            }
        }
        if self.lives > 0 {
            draw_frog(vec2(self.x, row_y(self.row) + TILE / 2.0), self.facing);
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

fn draw_frog(center: Vec2, facing: Vec2) {
    let skin = Color::new(0.50, 0.93, 0.42, 1.0);
    let side = facing.perp();
    for (f, s) in [(9.0, 11.0), (9.0, -11.0), (-9.0, 11.0), (-9.0, -11.0)] {
        let foot = center + facing * f + side * s;
        draw_circle(foot.x, foot.y, 4.5, skin);
    }
    draw_circle(center.x, center.y, 11.5, skin);
    for s in [5.0, -5.0] {
        let eye = center + facing * 8.0 + side * s;
        draw_circle(eye.x, eye.y, 3.5, WHITE);
        draw_circle(eye.x, eye.y, 1.8, BLACK);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// Searches hops every 0.2 seconds for a way to fill home `target`.
    fn can_reach(target: usize, level: u32) -> bool {
        let mut start = Crossing::new();
        start.level = level;
        let hops = [
            Input::default(),
            Input { up_pressed: true, ..Default::default() },
            Input { down_pressed: true, ..Default::default() },
            Input { left_pressed: true, ..Default::default() },
            Input { right_pressed: true, ..Default::default() },
        ];
        let mut frontier = vec![start];
        for _ in 0..150 {
            let mut seen = HashSet::new();
            let mut next = Vec::new();
            for game in &frontier {
                for hop in &hops {
                    let mut g = game.clone();
                    g.update(hop, 0.02);
                    for _ in 0..9 {
                        g.update(&Input::default(), 0.02);
                    }
                    if g.homes[target] {
                        return true;
                    }
                    let alive = g.lives == 3 && g.homes == [false; HOMES];
                    if alive && seen.insert((g.row, (g.x / 10.0) as i32)) {
                        next.push(g);
                    }
                }
            }
            frontier = next;
        }
        false
    }

    #[test]
    fn every_home_can_be_reached_even_at_top_speed() {
        for level in [1, 10] {
            for home in 0..HOMES {
                assert!(can_reach(home, level), "home {home} at level {level}");
            }
        }
    }

    #[test]
    fn cars_kill_and_water_drowns() {
        let mut g = Crossing::new();
        g.row = 12;
        g.x = ROAD[5].items(0.0).nth(1).unwrap() + 20.0;
        assert!(g.is_dead());

        g.row = 5;
        let log = RIVER[4].items(0.0).nth(1).unwrap();
        g.x = log + 20.0;
        assert!(!g.is_dead());
        g.x = log - 40.0;
        assert!(g.is_dead());
    }

    #[test]
    fn filling_every_home_starts_the_next_level() {
        let mut g = Crossing::new();
        for i in 0..HOMES {
            g.row = 1;
            g.x = home_x(i);
            g.hop(0.0, -1);
            assert_eq!(g.row, START_ROW);
        }
        assert_eq!((g.level, g.homes), (2, [false; HOMES]));
        assert_eq!(g.score, 5 * HOME_POINTS + LEVEL_POINTS);
    }

    #[test]
    fn a_taken_home_is_blocked() {
        let mut g = Crossing::new();
        g.homes[2] = true;
        g.row = 1;
        g.x = home_x(2);
        g.hop(0.0, -1);
        assert_eq!((g.row, g.score), (1, 0));
    }
}
