use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const COLS: usize = 11;
const ROWS: usize = 5;
const SPACING: Vec2 = vec2(48.0, 36.0);
/// Size of one sprite pixel. Sprites are 11 by 8 pixels.
const PIXEL: f32 = 3.0;
const ALIEN: Vec2 = vec2(11.0 * PIXEL, 8.0 * PIXEL);
const EDGE: f32 = 16.0;
const DROP: f32 = 16.0;

const SHIP: Vec2 = vec2(40.0, 16.0);
const SHIP_Y: f32 = ui::HEIGHT - 40.0;
const SHIP_SPEED: f32 = 330.0;
const SAFE_TIME: f32 = 2.0;
const FIRE_EVERY: f32 = 0.45;
const SHOT_SPEED: f32 = 520.0;
const BOMB_SPEED: f32 = 230.0;

const SHIELD_Y: f32 = 470.0;
const SHIELD_BLOCK: f32 = 7.0;

/// One number per pixel row, with the leftmost pixel in the highest of 11 bits.
type Sprite = [u16; 8];

const SQUID: Sprite = [
    0b00000100000,
    0b00001110000,
    0b00011111000,
    0b00110101100,
    0b00111111100,
    0b00001010000,
    0b00010101000,
    0b00101010100,
];
const CRAB: Sprite = [
    0b00100000100,
    0b00010001000,
    0b00111111100,
    0b01101110110,
    0b11111111111,
    0b10111111101,
    0b10100000101,
    0b00011011000,
];
const OCTOPUS: Sprite = [
    0b00011111000,
    0b01111111110,
    0b11111111111,
    0b11100100111,
    0b11111111111,
    0b00110001100,
    0b01101110110,
    0b11000000011,
];

/// Sprite, color and points for each row, from the top.
const KINDS: [(Sprite, Color, u32); ROWS] = [
    (SQUID, Color::new(0.94, 0.45, 0.75, 1.0), 30),
    (CRAB, Color::new(0.40, 0.75, 0.98, 1.0), 20),
    (CRAB, Color::new(0.40, 0.75, 0.98, 1.0), 20),
    (OCTOPUS, Color::new(0.45, 0.87, 0.52, 1.0), 10),
    (OCTOPUS, Color::new(0.45, 0.87, 0.52, 1.0), 10),
];

pub struct Invaders {
    /// Center of the ship.
    ship: f32,
    /// Seconds of protection left after being hit.
    safe: f32,
    cooldown: f32,
    aliens: [[bool; COLS]; ROWS],
    /// Top left corner of the formation.
    origin: Vec2,
    dir: f32,
    shots: Vec<Vec2>,
    bombs: Vec<Vec2>,
    bomb_timer: f32,
    shields: Vec<Rect>,
    lives: u32,
    wave: u32,
    score: u32,
}

impl Default for Invaders {
    fn default() -> Self {
        Self::new()
    }
}

fn build_shields() -> Vec<Rect> {
    const SHAPE: [u16; 6] = [
        0b0011111100,
        0b0111111110,
        0b1111111111,
        0b1111111111,
        0b1110000111,
        0b1100000011,
    ];
    let b = SHIELD_BLOCK;
    let mut blocks = Vec::new();
    for shield in 0..4 {
        let left = ui::WIDTH * (shield as f32 + 0.5) / 4.0 - 5.0 * b;
        for (y, bits) in SHAPE.iter().enumerate() {
            for x in (0..10).filter(|x| bits >> (9 - x) & 1 == 1) {
                blocks.push(Rect::new(left + x as f32 * b, SHIELD_Y + y as f32 * b, b, b));
            }
        }
    }
    blocks
}

impl Invaders {
    pub fn new() -> Self {
        let mut game = Self {
            ship: ui::WIDTH / 2.0,
            safe: 0.0,
            cooldown: 0.0,
            aliens: [[false; COLS]; ROWS],
            origin: Vec2::ZERO,
            dir: 1.0,
            shots: Vec::new(),
            bombs: Vec::new(),
            bomb_timer: 0.0,
            shields: Vec::new(),
            lives: 3,
            wave: 0,
            score: 0,
        };
        game.next_wave();
        game
    }

    fn next_wave(&mut self) {
        self.wave += 1;
        self.aliens = [[true; COLS]; ROWS];
        let width = (COLS - 1) as f32 * SPACING.x + ALIEN.x;
        // Later waves start lower.
        let lower = (self.wave - 1).min(5) as f32 * DROP;
        self.origin = vec2((ui::WIDTH - width) / 2.0, ui::TOP + 40.0 + lower);
        self.dir = 1.0;
        self.shots.clear();
        self.bombs.clear();
        self.bomb_timer = 1.5;
        self.shields = build_shields();
    }

    fn alien_rect(&self, row: usize, col: usize) -> Rect {
        let pos = self.origin + vec2(col as f32, row as f32) * SPACING;
        Rect::new(pos.x, pos.y, ALIEN.x, ALIEN.y)
    }

    fn alive(&self) -> Vec<(usize, usize)> {
        (0..ROWS)
            .flat_map(|r| (0..COLS).map(move |c| (r, c)))
            .filter(|&(r, c)| self.aliens[r][c])
            .collect()
    }

    fn ship_rect(&self) -> Rect {
        Rect::new(self.ship - SHIP.x / 2.0, SHIP_Y, SHIP.x, SHIP.y)
    }

    fn move_aliens(&mut self, dt: f32) {
        let alive = self.alive();
        let killed = (ROWS * COLS - alive.len()) as f32;
        // The fewer that are left, the faster they go.
        let speed = 18.0 + killed * 2.3 + self.wave as f32 * 5.0;
        self.origin.x += self.dir * speed * dt;

        let rects: Vec<Rect> = alive.iter().map(|&(r, c)| self.alien_rect(r, c)).collect();
        let at_edge = rects.iter().any(|r| {
            (self.dir > 0.0 && r.right() > ui::WIDTH - EDGE) || (self.dir < 0.0 && r.x < EDGE)
        });
        if at_edge {
            self.dir = -self.dir;
            self.origin.y += DROP;
        }
        self.shields.retain(|s| !rects.iter().any(|r| r.overlaps(s)));
        if rects.iter().any(|r| r.bottom() >= SHIP_Y) {
            self.lives = 0;
        }
    }

    fn drop_bomb(&mut self, dt: f32) {
        self.bomb_timer -= dt;
        if self.bomb_timer > 0.0 {
            return;
        }
        let slowest = (1.3 - self.wave as f32 * 0.1).max(0.6);
        self.bomb_timer = gen_range(0.3, slowest);
        let alive = self.alive();
        if alive.is_empty() {
            return;
        }
        // Only the lowest alien in a column has a clear line of fire.
        let col = alive[gen_range(0, alive.len())].1;
        if let Some(row) = (0..ROWS).rev().find(|&r| self.aliens[r][col]) {
            let r = self.alien_rect(row, col);
            self.bombs.push(vec2(r.x + r.w / 2.0, r.bottom()));
        }
    }

    /// Removes a shield block touching `point`. Returns whether there was one.
    fn chip_shield(shields: &mut Vec<Rect>, point: Vec2) -> bool {
        let Some(i) = shields.iter().position(|s| s.contains(point)) else {
            return false;
        };
        let hit = shields.swap_remove(i).center();
        shields.retain(|s| s.center().distance(hit) > SHIELD_BLOCK * 1.1);
        true
    }

    fn move_shots(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|shot| {
            shot.y -= SHOT_SPEED * dt;
            if shot.y < ui::TOP || Self::chip_shield(&mut self.shields, *shot) {
                return false;
            }
            for (row, col) in self.alive() {
                if self.alien_rect(row, col).contains(*shot) {
                    self.aliens[row][col] = false;
                    self.score += KINDS[row].2;
                    return false;
                }
            }
            true
        });
        self.shots = shots;
    }

    fn move_bombs(&mut self, dt: f32) {
        let ship = self.ship_rect();
        let mut hit = false;
        self.bombs.retain_mut(|bomb| {
            bomb.y += BOMB_SPEED * dt;
            if self.safe == 0.0 && ship.contains(*bomb) {
                hit = true;
                return false;
            }
            bomb.y < ui::HEIGHT && !Self::chip_shield(&mut self.shields, *bomb)
        });
        if hit {
            self.lives -= 1;
            self.safe = SAFE_TIME;
            self.bombs.clear();
        }
    }
}

impl Game for Invaders {
    fn update(&mut self, input: &Input, dt: f32) {
        let dir = input.right as i32 - input.left as i32;
        let half = SHIP.x / 2.0 + 6.0;
        self.ship = (self.ship + dir as f32 * SHIP_SPEED * dt).clamp(half, ui::WIDTH - half);
        self.safe = (self.safe - dt).max(0.0);
        self.cooldown = (self.cooldown - dt).max(0.0);
        if input.fire && self.cooldown == 0.0 {
            self.cooldown = FIRE_EVERY;
            self.shots.push(vec2(self.ship, SHIP_Y - 8.0));
        }

        self.drop_bomb(dt);
        // Shots and bombs move in small steps so they can't skip a target.
        for _ in 0..4 {
            self.move_shots(dt / 4.0);
            self.move_bombs(dt / 4.0);
            if self.lives == 0 {
                return;
            }
        }
        if self.alive().is_empty() {
            self.next_wave();
        } else {
            self.move_aliens(dt);
        }
    }

    fn draw(&self) {
        for (row, col) in self.alive() {
            let r = self.alien_rect(row, col);
            let (sprite, color, _) = &KINDS[row];
            for (y, bits) in sprite.iter().enumerate() {
                for x in (0..11).filter(|x| bits >> (10 - x) & 1 == 1) {
                    let (px, py) = (r.x + x as f32 * PIXEL, r.y + y as f32 * PIXEL);
                    draw_rectangle(px, py, PIXEL, PIXEL, *color);
                }
            }
        }
        for s in &self.shields {
            draw_rectangle(s.x, s.y, s.w, s.h, Color::new(0.36, 0.62, 0.45, 1.0));
        }
        for shot in &self.shots {
            draw_rectangle(shot.x - 1.5, shot.y, 3.0, 12.0, ui::TEXT);
        }
        for bomb in &self.bombs {
            draw_rectangle(bomb.x - 2.0, bomb.y - 12.0, 4.0, 12.0, ui::ACCENT);
        }
        // Blink while protected.
        if self.lives > 0 && (self.safe * 8.0) as i32 % 2 == 0 {
            let r = self.ship_rect();
            let hull = Color::new(0.35, 0.85, 0.95, 1.0);
            draw_rectangle(r.x, r.y + 6.0, r.w, r.h - 6.0, hull);
            draw_rectangle(r.x + 5.0, r.y + 2.0, r.w - 10.0, 5.0, hull);
            draw_rectangle(self.ship - 3.0, r.y - 6.0, 6.0, 9.0, hull);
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
        format!("Wave {}   Lives {}", self.wave, self.lives)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn shooting_an_alien_scores() {
        let mut g = Invaders::new();
        g.shots = vec![g.alien_rect(0, 3).center()];
        g.move_shots(0.001);
        assert!(!g.aliens[0][3] && g.shots.is_empty());
        assert_eq!(g.score, 30);
    }

    #[test]
    fn bomb_costs_a_life_unless_protected() {
        let mut g = Invaders::new();
        g.bombs = vec![g.ship_rect().center()];
        g.move_bombs(0.001);
        assert_eq!(g.lives, 2);
        g.bombs = vec![g.ship_rect().center()];
        g.move_bombs(0.001);
        assert_eq!(g.lives, 2);
    }

    #[test]
    fn shields_stop_bombs_and_wear_away() {
        let mut g = Invaders::new();
        let before = g.shields.len();
        g.bombs = vec![g.shields[0].center()];
        g.move_bombs(0.001);
        assert!(g.bombs.is_empty() && g.shields.len() < before);
    }

    #[test]
    fn clearing_a_wave_starts_the_next() {
        let mut g = Invaders::new();
        g.aliens = [[false; COLS]; ROWS];
        g.update(&Input::default(), DT);
        assert_eq!((g.wave, g.alive().len()), (2, 55));
    }

    #[test]
    fn aliens_that_land_end_the_game() {
        let mut g = Invaders::new();
        g.lives = u32::MAX;
        for _ in 0..60 * 600 {
            if g.status() == Status::Playing {
                g.update(&Input::default(), DT);
            }
        }
        assert_eq!(g.status(), Status::Lost);
    }
}
