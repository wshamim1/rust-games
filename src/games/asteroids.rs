use std::f32::consts::TAU;

use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const TURN_SPEED: f32 = 4.2;
const THRUST: f32 = 320.0;
const DRAG: f32 = 0.6;
const MAX_SPEED: f32 = 420.0;
const SHIP_RADIUS: f32 = 11.0;
const SAFE_TIME: f32 = 2.5;

const BULLET_SPEED: f32 = 520.0;
const BULLET_LIFE: f32 = 1.0;
const FIRE_EVERY: f32 = 0.2;

const ROCK_POINTS: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Size {
    Large,
    Medium,
    Small,
}

impl Size {
    fn radius(self) -> f32 {
        match self {
            Size::Large => 44.0,
            Size::Medium => 25.0,
            Size::Small => 13.0,
        }
    }

    fn points(self) -> u32 {
        match self {
            Size::Large => 20,
            Size::Medium => 50,
            Size::Small => 100,
        }
    }

    fn smaller(self) -> Option<Size> {
        match self {
            Size::Large => Some(Size::Medium),
            Size::Medium => Some(Size::Small),
            Size::Small => None,
        }
    }
}

struct Rock {
    pos: Vec2,
    vel: Vec2,
    size: Size,
    angle: f32,
    spin: f32,
    /// Distance of each corner from the center, relative to the radius.
    outline: [f32; ROCK_POINTS],
}

struct Bullet {
    pos: Vec2,
    vel: Vec2,
    life: f32,
}

struct Particle {
    pos: Vec2,
    vel: Vec2,
    life: f32,
}

pub struct Asteroids {
    pos: Vec2,
    vel: Vec2,
    angle: f32,
    thrusting: bool,
    /// Seconds of protection left after spawning.
    safe: f32,
    cooldown: f32,
    rocks: Vec<Rock>,
    bullets: Vec<Bullet>,
    particles: Vec<Particle>,
    stars: Vec<Vec2>,
    lives: u32,
    wave: u32,
    score: u32,
}

impl Default for Asteroids {
    fn default() -> Self {
        Self::new()
    }
}

fn heading(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

fn center() -> Vec2 {
    vec2(ui::WIDTH / 2.0, (ui::TOP + ui::HEIGHT) / 2.0)
}

/// Moves something fully past one edge to the opposite edge.
fn wrap(pos: &mut Vec2, radius: f32) {
    let low = vec2(-radius, ui::TOP - radius);
    let span = vec2(ui::WIDTH, ui::HEIGHT - ui::TOP) + 2.0 * radius;
    pos.x = low.x + (pos.x - low.x).rem_euclid(span.x);
    pos.y = low.y + (pos.y - low.y).rem_euclid(span.y);
}

impl Rock {
    fn new(pos: Vec2, size: Size, speed: f32) -> Self {
        let mut outline = [1.0; ROCK_POINTS];
        for p in &mut outline {
            *p = gen_range(0.75, 1.1);
        }
        Self {
            pos,
            vel: heading(gen_range(0.0, TAU)) * speed,
            size,
            angle: gen_range(0.0, TAU),
            spin: gen_range(-1.2, 1.2),
            outline,
        }
    }
}

impl Asteroids {
    pub fn new() -> Self {
        let mut game = Self {
            pos: center(),
            vel: Vec2::ZERO,
            angle: -TAU / 4.0,
            thrusting: false,
            safe: SAFE_TIME,
            cooldown: 0.0,
            rocks: Vec::new(),
            bullets: Vec::new(),
            particles: Vec::new(),
            stars: (0..90)
                .map(|_| vec2(gen_range(0.0, ui::WIDTH), gen_range(ui::TOP, ui::HEIGHT)))
                .collect(),
            lives: 3,
            wave: 0,
            score: 0,
        };
        game.next_wave();
        game
    }

    fn next_wave(&mut self) {
        self.wave += 1;
        self.safe = self.safe.max(1.5);
        for _ in 0..(self.wave + 3).min(10) {
            // Rocks enter from the edges, away from the ship.
            let mut pos = self.pos;
            while pos.distance(self.pos) < 180.0 {
                pos = if gen_range(0, 2) == 0 {
                    vec2(0.0, gen_range(ui::TOP, ui::HEIGHT))
                } else {
                    vec2(gen_range(0.0, ui::WIDTH), ui::TOP)
                };
            }
            let speed = gen_range(40.0, 80.0) + 6.0 * self.wave as f32;
            self.rocks.push(Rock::new(pos, Size::Large, speed));
        }
    }

    fn explode(&mut self, pos: Vec2, count: usize) {
        for _ in 0..count {
            self.particles.push(Particle {
                pos,
                vel: heading(gen_range(0.0, TAU)) * gen_range(30.0, 170.0),
                life: gen_range(0.3, 0.8),
            });
        }
    }

    fn move_ship(&mut self, input: &Input, dt: f32) {
        let turn = input.right as i32 - input.left as i32;
        self.angle += turn as f32 * TURN_SPEED * dt;
        self.thrusting = input.up;
        if input.up {
            self.vel += heading(self.angle) * THRUST * dt;
        }
        self.vel *= (-DRAG * dt).exp();
        self.vel = self.vel.clamp_length_max(MAX_SPEED);
        self.pos += self.vel * dt;
        wrap(&mut self.pos, SHIP_RADIUS);
        self.safe = (self.safe - dt).max(0.0);

        self.cooldown = (self.cooldown - dt).max(0.0);
        if input.fire && self.cooldown == 0.0 {
            self.cooldown = FIRE_EVERY;
            let dir = heading(self.angle);
            self.bullets.push(Bullet {
                pos: self.pos + dir * 16.0,
                vel: dir * BULLET_SPEED + self.vel,
                life: BULLET_LIFE,
            });
        }
    }

    fn hit_rocks(&mut self) {
        let mut i = 0;
        while i < self.bullets.len() {
            let pos = self.bullets[i].pos;
            let hit = self
                .rocks
                .iter()
                .position(|r| r.pos.distance(pos) < r.size.radius());
            let Some(hit) = hit else {
                i += 1;
                continue;
            };
            self.bullets.swap_remove(i);
            let rock = self.rocks.swap_remove(hit);
            self.score += rock.size.points();
            self.explode(rock.pos, 14);
            if let Some(size) = rock.size.smaller() {
                for _ in 0..2 {
                    let speed = rock.vel.length() * gen_range(1.1, 1.6);
                    self.rocks.push(Rock::new(rock.pos, size, speed));
                }
            }
        }
    }

    fn hit_ship(&mut self) {
        let crashed = self
            .rocks
            .iter()
            .any(|r| r.pos.distance(self.pos) < r.size.radius() * 0.9 + SHIP_RADIUS);
        if self.safe > 0.0 || !crashed {
            return;
        }
        self.explode(self.pos, 40);
        self.lives -= 1;
        self.pos = center();
        self.vel = Vec2::ZERO;
        self.angle = -TAU / 4.0;
        self.thrusting = false;
        self.safe = SAFE_TIME;
    }
}

impl Game for Asteroids {
    fn update(&mut self, input: &Input, dt: f32) {
        self.move_ship(input, dt);
        for rock in &mut self.rocks {
            rock.pos += rock.vel * dt;
            rock.angle += rock.spin * dt;
            wrap(&mut rock.pos, rock.size.radius());
        }
        for bullet in &mut self.bullets {
            bullet.pos += bullet.vel * dt;
            bullet.life -= dt;
            wrap(&mut bullet.pos, 2.0);
        }
        self.bullets.retain(|b| b.life > 0.0);
        for p in &mut self.particles {
            p.pos += p.vel * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);

        self.hit_rocks();
        self.hit_ship();
        if self.rocks.is_empty() {
            self.next_wave();
        }
    }

    fn draw(&self) {
        for star in &self.stars {
            draw_rectangle(star.x, star.y, 1.5, 1.5, ui::LINE);
        }
        for p in &self.particles {
            let color = Color { a: (p.life * 2.0).min(1.0), ..ui::ACCENT };
            draw_circle(p.pos.x, p.pos.y, 1.8, color);
        }
        for b in &self.bullets {
            draw_circle(b.pos.x, b.pos.y, 2.5, ui::TEXT);
        }
        for rock in &self.rocks {
            let corner = |i: usize| {
                let i = i % ROCK_POINTS;
                let angle = rock.angle + i as f32 / ROCK_POINTS as f32 * TAU;
                rock.pos + heading(angle) * rock.size.radius() * rock.outline[i]
            };
            for i in 0..ROCK_POINTS {
                draw_triangle(rock.pos, corner(i), corner(i + 1), ui::PANEL);
            }
            for i in 0..ROCK_POINTS {
                let (a, b) = (corner(i), corner(i + 1));
                draw_line(a.x, a.y, b.x, b.y, 2.0, ui::MUTED);
            }
        }

        // Blink while protected.
        let visible = self.safe == 0.0 || (self.safe * 8.0) as i32 % 2 == 0;
        if self.lives > 0 && visible {
            let at = |angle: f32, dist: f32| self.pos + heading(self.angle + angle) * dist;
            if self.thrusting {
                let flame = Color::new(1.0, 0.55, 0.2, 1.0);
                draw_triangle(at(2.8, 11.0), at(-2.8, 11.0), at(TAU / 2.0, 22.0), flame);
            }
            let hull = Color::new(0.35, 0.85, 0.95, 1.0);
            let (nose, notch) = (at(0.0, 17.0), at(TAU / 2.0, 6.0));
            draw_triangle(nose, at(2.5, 15.0), notch, hull);
            draw_triangle(nose, at(-2.5, 15.0), notch, hull);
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

    fn game_with_rock(pos: Vec2, size: Size) -> Asteroids {
        let mut g = Asteroids::new();
        g.rocks = vec![Rock::new(pos, size, 50.0)];
        g
    }

    fn shoot_at(g: &mut Asteroids, pos: Vec2) {
        g.bullets.push(Bullet { pos, vel: Vec2::ZERO, life: 1.0 });
        g.hit_rocks();
    }

    #[test]
    fn shot_rock_splits_in_two() {
        let pos = vec2(100.0, 100.0);
        let mut g = game_with_rock(pos, Size::Large);
        shoot_at(&mut g, pos);
        assert_eq!(g.score, 20);
        assert!(g.bullets.is_empty());
        assert_eq!(g.rocks.len(), 2);
        assert!(g.rocks.iter().all(|r| r.size == Size::Medium));
    }

    #[test]
    fn clearing_all_rocks_starts_the_next_wave() {
        let pos = vec2(100.0, 100.0);
        let mut g = game_with_rock(pos, Size::Small);
        shoot_at(&mut g, pos);
        assert!(g.rocks.is_empty());
        g.update(&Input::default(), DT);
        assert_eq!((g.wave, g.rocks.len()), (2, 5));
    }

    #[test]
    fn crash_costs_a_life_unless_protected() {
        let mut g = game_with_rock(center(), Size::Large);
        g.hit_ship();
        assert_eq!(g.lives, 3);
        g.safe = 0.0;
        g.hit_ship();
        assert_eq!(g.lives, 2);
        assert!(g.safe > 0.0);
    }

    #[test]
    fn wrapping_moves_to_the_opposite_edge() {
        let mut pos = vec2(ui::WIDTH + 11.0, 300.0);
        wrap(&mut pos, 10.0);
        assert!((pos.x - -9.0).abs() < 0.01 && (pos.y - 300.0).abs() < 0.01);
    }
}
