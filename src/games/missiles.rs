use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, HandStyle, Input, Status, ui};

const GROUND: f32 = ui::HEIGHT - 40.0;
const BASE: Vec2 = vec2(ui::WIDTH / 2.0, GROUND - 26.0);
const CITIES: [f32; 6] = [80.0, 180.0, 280.0, 520.0, 620.0, 720.0];

const AIM_SPEED: f32 = 480.0;
/// Lowest point that can be aimed at.
const AIM_BOTTOM: f32 = GROUND - 60.0;
const SHOT_SPEED: f32 = 620.0;

const BLAST_RADIUS: f32 = 44.0;
const BLAST_TIME: f32 = 1.1;
/// Pause between waves.
const BREAK_TIME: f32 = 2.2;

const HIT_POINTS: u32 = 25;
const CITY_POINTS: u32 = 100;
const AMMO_POINTS: u32 = 5;
/// Shots lost when the base is hit.
const BASE_DAMAGE: u32 = 5;

const RED: Color = Color::new(0.95, 0.38, 0.36, 1.0);
const BLUE: Color = Color::new(0.40, 0.75, 1.00, 1.0);

/// Something flying in a straight line: an enemy missile or a shot.
struct Flight {
    from: Vec2,
    pos: Vec2,
    to: Vec2,
}

impl Flight {
    fn new(from: Vec2, to: Vec2) -> Self {
        Self {
            from,
            pos: from,
            to,
        }
    }

    /// Moves towards the target. Returns whether it arrived.
    fn advance(&mut self, distance: f32) -> bool {
        self.pos = self.pos.move_towards(self.to, distance);
        self.pos == self.to
    }
}

struct Blast {
    pos: Vec2,
    age: f32,
}

impl Blast {
    /// Grows, then shrinks again.
    fn radius(&self) -> f32 {
        let t = (self.age / BLAST_TIME).clamp(0.0, 1.0);
        BLAST_RADIUS * (t * std::f32::consts::PI).sin()
    }
}

pub struct Missiles {
    aim: Vec2,
    /// Mouse position last frame, to notice when it moves.
    mouse: Option<Vec2>,
    cities: [bool; CITIES.len()],
    ammo: u32,
    enemies: Vec<Flight>,
    shots: Vec<Flight>,
    blasts: Vec<Blast>,
    wave: u32,
    /// Enemies still to appear in this wave.
    waiting: u32,
    spawn_timer: f32,
    /// Time left before the wave starts.
    pause: f32,
    /// Points for the cities and shots left after the last wave.
    bonus: u32,
    score: u32,
    status: Status,
}

impl Default for Missiles {
    fn default() -> Self {
        Self::new()
    }
}

impl Missiles {
    pub fn new() -> Self {
        let mut game = Self {
            aim: vec2(ui::WIDTH / 2.0, 260.0),
            mouse: None,
            cities: [true; CITIES.len()],
            ammo: 0,
            enemies: Vec::new(),
            shots: Vec::new(),
            blasts: Vec::new(),
            wave: 0,
            waiting: 0,
            spawn_timer: 0.0,
            pause: 0.0,
            bonus: 0,
            score: 0,
            status: Status::Playing,
        };
        game.start_wave();
        game
    }

    fn start_wave(&mut self) {
        self.wave += 1;
        self.waiting = (6 + 2 * self.wave).min(28);
        self.ammo = self.waiting * 2;
        self.spawn_timer = 0.0;
        self.pause = BREAK_TIME;
    }

    fn enemy_speed(&self) -> f32 {
        (34.0 + 7.0 * self.wave as f32).min(120.0)
    }

    fn cities_left(&self) -> u32 {
        self.cities.iter().filter(|&&c| c).count() as u32
    }

    fn spawn(&mut self) {
        // Aim at the base or a city that still stands.
        let mut targets = vec![BASE];
        for (&x, _) in CITIES.iter().zip(self.cities).filter(|(_, alive)| *alive) {
            targets.push(vec2(x, GROUND - 8.0));
        }
        let to = targets[gen_range(0, targets.len())];
        let from = vec2(gen_range(20.0, ui::WIDTH - 20.0), ui::TOP);
        self.enemies.push(Flight::new(from, to));
        self.waiting -= 1;
        self.spawn_timer = gen_range(0.5, 1.0) * (2.0 - 0.12 * self.wave as f32).max(0.8);
    }

    fn move_aim(&mut self, input: &Input, dt: f32) {
        let axis = |minus: bool, plus: bool| plus as i32 as f32 - minus as i32 as f32;
        let dir = vec2(axis(input.left, input.right), axis(input.up, input.down));
        self.aim += dir.normalize_or_zero() * AIM_SPEED * dt;
        // Follow the mouse only while it is in use, so keys work as well.
        let moved = self.mouse.is_some_and(|m| m != input.mouse);
        if moved || input.click {
            self.aim = input.mouse;
        }
        self.mouse = Some(input.mouse);
        self.aim = self.aim.clamp(
            vec2(10.0, ui::TOP + 10.0),
            vec2(ui::WIDTH - 10.0, AIM_BOTTOM),
        );
    }

    fn explode(&mut self, pos: Vec2) {
        self.blasts.push(Blast { pos, age: 0.0 });
    }

    /// An enemy reached the ground at `pos`.
    fn impact(&mut self, pos: Vec2) {
        self.explode(pos);
        if pos == BASE {
            self.ammo = self.ammo.saturating_sub(BASE_DAMAGE);
        } else if let Some(i) = CITIES.iter().position(|&x| x == pos.x) {
            self.cities[i] = false;
        }
    }
}

fn draw_city(x: f32, alive: bool) {
    if !alive {
        let rubble = Color::new(0.30, 0.26, 0.28, 1.0);
        draw_triangle(
            vec2(x - 26.0, GROUND),
            vec2(x + 26.0, GROUND),
            vec2(x - 4.0, GROUND - 9.0),
            rubble,
        );
        return;
    }
    let wall = Color::new(0.36, 0.52, 0.78, 1.0);
    for (dx, w, h) in [(-28.0, 16.0, 20.0), (-11.0, 14.0, 34.0), (4.0, 12.0, 25.0), (17.0, 12.0, 16.0)] {
        draw_rectangle(x + dx, GROUND - h, w, h, wall);
        let mut y = GROUND - h + 5.0;
        while y < GROUND - 6.0 {
            draw_rectangle(x + dx + 3.0, y, 3.0, 4.0, ui::ACCENT);
            draw_rectangle(x + dx + w - 6.0, y, 3.0, 4.0, ui::ACCENT);
            y += 8.0;
        }
    }
}

impl Game for Missiles {
    fn update(&mut self, input: &Input, dt: f32) {
        self.move_aim(input, dt);
        if self.pause > 0.0 {
            self.pause -= dt;
            return;
        }

        if (input.fire_pressed || input.click) && self.ammo > 0 {
            self.ammo -= 1;
            self.shots.push(Flight::new(BASE, self.aim));
        }
        self.spawn_timer -= dt;
        if self.waiting > 0 && self.spawn_timer <= 0.0 && self.cities_left() > 0 {
            self.spawn();
        }

        for blast in &mut self.blasts {
            blast.age += dt;
        }
        self.blasts.retain(|b| b.age < BLAST_TIME);
        for shot in self.shots.extract_if(.., |s| s.advance(SHOT_SPEED * dt)) {
            self.blasts.push(Blast {
                pos: shot.pos,
                age: 0.0,
            });
        }

        // Destroyed enemies explode too, which can start a chain.
        let caught = |e: &mut Flight| {
            self.blasts
                .iter()
                .any(|b| b.pos.distance(e.pos) < b.radius())
        };
        let hits: Vec<Flight> = self.enemies.extract_if(.., caught).collect();
        for enemy in hits {
            self.score += HIT_POINTS;
            self.explode(enemy.pos);
        }
        let step = self.enemy_speed() * dt;
        let landed: Vec<Flight> = self.enemies.extract_if(.., |e| e.advance(step)).collect();
        for enemy in landed {
            self.impact(enemy.pos);
        }

        let quiet = self.enemies.is_empty() && self.shots.is_empty() && self.blasts.is_empty();
        if !quiet {
            return;
        }
        if self.cities_left() == 0 {
            self.status = Status::Lost;
        } else if self.waiting == 0 {
            self.bonus = CITY_POINTS * self.cities_left() + AMMO_POINTS * self.ammo;
            self.score += self.bonus;
            self.start_wave();
        }
    }

    fn draw(&self) {
        for i in 0..60 {
            // Stars at fixed, scattered positions.
            let x = (i * 197 % 800) as f32;
            let y = ui::TOP + (i * 113 % 430) as f32;
            draw_rectangle(x, y, 2.0, 2.0, ui::LINE);
        }
        let earth = Color::new(0.34, 0.27, 0.22, 1.0);
        draw_rectangle(0.0, GROUND, ui::WIDTH, ui::HEIGHT - GROUND, earth);
        for (&x, alive) in CITIES.iter().zip(self.cities) {
            draw_city(x, alive);
        }
        draw_triangle(
            vec2(BASE.x - 46.0, GROUND),
            vec2(BASE.x + 46.0, GROUND),
            vec2(BASE.x, GROUND - 40.0),
            earth,
        );
        let barrel = BASE + (self.aim - BASE).normalize_or_zero() * 24.0;
        draw_line(BASE.x, BASE.y, barrel.x, barrel.y, 7.0, BLUE);
        draw_circle(BASE.x, BASE.y, 11.0, BLUE);
        let ammo = self.ammo.to_string();
        ui::text_centered(&ammo, BASE.x, GROUND + 26.0, 26.0, ui::TEXT);

        for e in &self.enemies {
            let trail = Color::new(RED.r, RED.g, RED.b, 0.5);
            draw_line(e.from.x, e.from.y, e.pos.x, e.pos.y, 2.0, trail);
            draw_circle(e.pos.x, e.pos.y, 3.5, WHITE);
        }
        for s in &self.shots {
            draw_line(s.from.x, s.from.y, s.pos.x, s.pos.y, 2.0, BLUE);
            let (x, y) = (s.to.x, s.to.y);
            draw_line(x - 5.0, y - 5.0, x + 5.0, y + 5.0, 2.0, BLUE);
            draw_line(x - 5.0, y + 5.0, x + 5.0, y - 5.0, 2.0, BLUE);
        }
        for b in &self.blasts {
            let r = b.radius();
            draw_circle(b.pos.x, b.pos.y, r, Color::new(0.98, 0.55, 0.25, 0.85));
            draw_circle(b.pos.x, b.pos.y, r * 0.6, Color::new(1.0, 0.92, 0.65, 0.95));
        }

        let Vec2 { x, y } = self.aim;
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let (near, far) = (5.0, 14.0);
            draw_line(x + dx * near, y + dy * near, x + dx * far, y + dy * far, 2.5, ui::ACCENT);
        }
        if self.pause > 0.0 {
            let cx = ui::WIDTH / 2.0;
            ui::text_centered(&format!("Wave {}", self.wave), cx, 180.0, 44.0, ui::TEXT);
            if self.bonus > 0 {
                let bonus = format!("Bonus {}", self.bonus);
                ui::text_centered(&bonus, cx, 214.0, 26.0, ui::ACCENT);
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
        format!("Wave {}   Cities {}", self.wave, self.cities_left())
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Pointer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn undefended_cities_all_fall() {
        let mut g = Missiles::new();
        for _ in 0..60 * 600 {
            if g.status == Status::Playing {
                g.update(&Input::default(), DT);
            }
        }
        assert_eq!(g.status, Status::Lost);
        assert_eq!(g.cities_left(), 0);
    }

    #[test]
    fn a_blast_destroys_enemies_and_chains() {
        let mut g = Missiles::new();
        g.pause = 0.0;
        g.spawn_timer = 100.0;
        let down = vec2(0.0, 300.0);
        // The second is out of reach of the first blast but not of the chain.
        for x in [100.0, 135.0] {
            g.enemies.push(Flight::new(vec2(x, 200.0), vec2(x, 200.0) + down));
        }
        g.explode(vec2(70.0, 210.0));
        for _ in 0..120 {
            g.update(&Input::default(), DT);
        }
        assert!(g.enemies.is_empty());
        assert_eq!(g.score, 2 * HIT_POINTS);
    }

    #[test]
    fn hitting_the_base_costs_shots_and_hitting_a_city_destroys_it() {
        let mut g = Missiles::new();
        let ammo = g.ammo;
        g.impact(BASE);
        assert_eq!((g.ammo, g.cities_left()), (ammo - BASE_DAMAGE, 6));
        g.impact(vec2(CITIES[2], GROUND - 8.0));
        assert!(!g.cities[2]);
        assert_eq!(g.cities_left(), 5);
    }

    #[test]
    fn mouse_aims_only_when_it_moves() {
        let mut g = Missiles::new();
        let start = g.aim;
        let mut input = Input {
            mouse: vec2(100.0, 100.0),
            ..Default::default()
        };
        g.update(&input, DT);
        assert_eq!(g.aim, start);
        input.mouse = vec2(120.0, 130.0);
        g.update(&input, DT);
        assert_eq!(g.aim, vec2(120.0, 130.0));
        input.right = true;
        g.update(&input, DT);
        assert!(g.aim.x > 120.0);
    }

    #[test]
    fn a_careful_player_clears_waves() {
        let mut g = Missiles::new();
        let mut wait = 0.0;
        while g.status == Status::Playing && g.wave < 5 {
            let mut input = Input::default();
            wait -= DT;
            // Shoot a little ahead of the lowest enemy, one shot at a time.
            let lowest = g.enemies.iter().max_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
            if let Some(e) = lowest
                && wait <= 0.0
            {
                let flight = BASE.distance(e.pos) / SHOT_SPEED + 0.3;
                input.mouse = e.pos.move_towards(e.to, g.enemy_speed() * flight);
                input.click = true;
                wait = 0.7;
            }
            g.update(&input, DT);
        }
        assert_eq!(g.wave, 5);
        assert!(g.cities_left() >= 3, "{} cities left", g.cities_left());
    }
}
