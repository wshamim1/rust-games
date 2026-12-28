use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, HandStyle, Input, Status, ui};

const LEFT: f32 = 20.0;
const RIGHT: f32 = ui::WIDTH - 20.0;
const TOP: f32 = ui::TOP + 16.0;
const BOTTOM: f32 = ui::HEIGHT - 16.0;
const MIDDLE: Vec2 = vec2((LEFT + RIGHT) / 2.0, (TOP + BOTTOM) / 2.0);
/// Half the height of the opening at each end.
const GOAL_HALF: f32 = 105.0;

const MALLET: f32 = 34.0;
const PUCK: f32 = 22.0;
const MAX_PUCK_SPEED: f32 = 1100.0;
const PLAYER_SPEED: f32 = 1500.0;
const KEY_SPEED: f32 = 650.0;
const BOUNCE: f32 = 0.9;
/// Part of the puck's speed lost each second.
const DRAG: f32 = 0.25;
const STEPS: u32 = 8;

const GOALS_TO_WIN: u32 = 7;
/// Pause after a goal.
const PAUSE: f32 = 1.0;
/// The puck returns to the middle after this long in one half.
const STALL_TIME: f32 = 8.0;

const BLUE: Color = Color::new(0.30, 0.66, 0.98, 1.0);
const RED: Color = Color::new(0.94, 0.33, 0.37, 1.0);

#[derive(Clone, Copy)]
struct Mallet {
    pos: Vec2,
    vel: Vec2,
}

impl Mallet {
    fn at(x: f32) -> Self {
        Self {
            pos: vec2(x, MIDDLE.y),
            vel: Vec2::ZERO,
        }
    }

    /// Heads for `target`, slowing down near it, and stays in its half.
    fn chase(&mut self, target: Vec2, speed: f32, half: (f32, f32), dt: f32) {
        let old = self.pos;
        self.pos += ((target - old) * 18.0).clamp_length_max(speed) * dt;
        self.pos = self.pos.clamp(
            vec2(half.0 + MALLET, TOP + MALLET),
            vec2(half.1 - MALLET, BOTTOM - MALLET),
        );
        self.vel = if dt > 0.0 { (self.pos - old) / dt } else { Vec2::ZERO };
    }
}

pub struct Hockey {
    player: Mallet,
    cpu: Mallet,
    /// Where the player wants the mallet.
    target: Vec2,
    /// Mouse position last frame, to notice when it moves.
    mouse: Option<Vec2>,
    puck: Vec2,
    vel: Vec2,
    pause: f32,
    /// Time since the puck last crossed the middle.
    stall: f32,
    /// Where the computer shoots next.
    cpu_aim: f32,
    /// How far it misjudges the next shot.
    cpu_slip: f32,
    goals: u32,
    cpu_goals: u32,
}

impl Default for Hockey {
    fn default() -> Self {
        Self::new()
    }
}

/// Points to shoot at: both sides of the left goal, directly and off the walls.
const AIMS: [f32; 4] = [
    MIDDLE.y - 65.0,
    MIDDLE.y + 65.0,
    2.0 * (TOP + PUCK) - MIDDLE.y,
    2.0 * (BOTTOM - PUCK) - MIDDLE.y,
];

/// Where the computer, which plays on the right, moves its mallet. `aim` is
/// the height it shoots at, and `slip` how far it misjudges fast shots.
fn think(own: Vec2, puck: Vec2, vel: Vec2, aim: f32, slip: f32) -> Vec2 {
    let home = RIGHT - 110.0;
    let guard = |y: f32| vec2(home, y.clamp(MIDDLE.y - GOAL_HALF, MIDDLE.y + GOAL_HALF));
    if puck.x < MIDDLE.x - PUCK {
        guard(MIDDLE.y + (puck.y - MIDDLE.y) * 0.5)
    } else if puck.x > own.x {
        // Go around the puck, or it would end up in the computer's own goal.
        let side = if puck.y < MIDDLE.y { 1.0 } else { -1.0 };
        let gap = MALLET + PUCK + 8.0;
        let beside = (own.y - puck.y).abs() > MALLET + PUCK;
        let y = if beside { own.y } else { puck.y + side * gap };
        vec2(RIGHT - MALLET, y)
    } else if vel.x > 300.0 {
        // Too fast to hit well: block it.
        let time = ((home - puck.x) / vel.x).max(0.0);
        guard(puck.y + vel.y * time + slip)
    } else {
        // Get behind the puck as seen from the goal, then hit through it.
        let dir = (vec2(LEFT, aim) - puck).normalize();
        let from = puck - own;
        let lined_up = from.normalize_or_zero().dot(dir) > 0.985;
        if lined_up || from.length() > 170.0 {
            puck + dir * 40.0
        } else {
            puck - dir * (MALLET + PUCK + 25.0)
        }
    }
}

impl Hockey {
    pub fn new() -> Self {
        let start = LEFT + 130.0;
        Self {
            player: Mallet::at(start),
            cpu: Mallet::at(RIGHT - 130.0),
            target: vec2(start, MIDDLE.y),
            mouse: None,
            puck: MIDDLE - vec2(110.0, 0.0),
            vel: Vec2::ZERO,
            pause: 0.0,
            stall: 0.0,
            cpu_aim: AIMS[0],
            cpu_slip: 0.0,
            goals: 0,
            cpu_goals: 0,
        }
    }

    fn aim(&mut self, input: &Input, dt: f32) {
        let axis = |minus: bool, plus: bool| plus as i32 as f32 - minus as i32 as f32;
        let dir = vec2(axis(input.left, input.right), axis(input.up, input.down));
        self.target += dir.normalize_or_zero() * KEY_SPEED * dt;
        if self.mouse.is_some_and(|m| m != input.mouse) {
            self.target = input.mouse;
        }
        self.mouse = Some(input.mouse);
        self.target = self.target.clamp(
            vec2(LEFT + MALLET, TOP + MALLET),
            vec2(MIDDLE.x - MALLET, BOTTOM - MALLET),
        );
    }

    /// The computer speeds up as the player scores.
    fn cpu_speed(&self) -> f32 {
        400.0 + 30.0 * self.goals as f32
    }

    /// Bounces the puck off the sides. The ends are open at the goals.
    fn hit_walls(&mut self) {
        let in_goal = (self.puck.y - MIDDLE.y).abs() < GOAL_HALF - PUCK;
        let beyond = self.puck.x < LEFT || self.puck.x > RIGHT;
        let (top, bottom) = if beyond {
            // Already in the opening, so its edges hold the puck in.
            (MIDDLE.y - GOAL_HALF, MIDDLE.y + GOAL_HALF)
        } else {
            (TOP, BOTTOM)
        };
        if self.puck.y < top + PUCK {
            self.puck.y = top + PUCK;
            self.vel.y = self.vel.y.abs() * BOUNCE;
        } else if self.puck.y > bottom - PUCK {
            self.puck.y = bottom - PUCK;
            self.vel.y = -self.vel.y.abs() * BOUNCE;
        }
        if in_goal || beyond {
            return;
        }
        if self.puck.x < LEFT + PUCK {
            self.puck.x = LEFT + PUCK;
            self.vel.x = self.vel.x.abs() * BOUNCE;
        } else if self.puck.x > RIGHT - PUCK {
            self.puck.x = RIGHT - PUCK;
            self.vel.x = -self.vel.x.abs() * BOUNCE;
        }
    }

    fn hit_mallet(&mut self, mut mallet: Mallet) -> Mallet {
        let reach = MALLET + PUCK;
        let away = self.puck - mallet.pos;
        if away.length() >= reach {
            return mallet;
        }
        let normal = away.normalize_or(vec2(1.0, 0.0));
        self.puck = mallet.pos + normal * reach;
        let closing = (self.vel - mallet.vel).dot(normal);
        if closing < 0.0 {
            self.vel -= normal * closing * (1.0 + BOUNCE);
            self.vel = self.vel.clamp_length_max(MAX_PUCK_SPEED);
        }
        // A puck held against the side pushes the mallet back instead.
        self.hit_walls();
        let away = self.puck - mallet.pos;
        if away.length() < reach {
            mallet.pos = self.puck - away.normalize_or(normal) * reach;
        }
        mallet
    }

    fn step(&mut self, dt: f32) {
        let old = self.puck.x;
        self.vel *= 1.0 - DRAG * dt;
        self.puck += self.vel * dt;
        self.hit_walls();
        self.player.chase(self.target, PLAYER_SPEED, (LEFT, MIDDLE.x), dt);
        self.player = self.hit_mallet(self.player);
        let target = think(self.cpu.pos, self.puck, self.vel, self.cpu_aim, self.cpu_slip);
        let speed = self.cpu_speed();
        self.cpu.chase(target, speed, (MIDDLE.x, RIGHT), dt);
        self.cpu = self.hit_mallet(self.cpu);

        self.stall += dt;
        if (old < MIDDLE.x) != (self.puck.x < MIDDLE.x) {
            self.stall = 0.0;
            self.cpu_aim = AIMS[gen_range(0, AIMS.len())];
            // It concentrates more as the player scores.
            let most = 130.0 - 7.0 * self.goals as f32;
            self.cpu_slip = gen_range(-most, most);
        }
    }

    fn check_goal(&mut self) {
        // The side that was scored on gets the puck.
        if self.puck.x < LEFT - PUCK {
            self.cpu_goals += 1;
            self.serve(-110.0);
        } else if self.puck.x > RIGHT + PUCK {
            self.goals += 1;
            self.serve(110.0);
        } else if self.stall > STALL_TIME {
            let side = if self.puck.x < MIDDLE.x { 1.0 } else { -1.0 };
            self.puck = MIDDLE;
            self.vel = vec2(side * 90.0, gen_range(-40.0, 40.0));
            self.stall = 0.0;
        }
    }

    fn serve(&mut self, x: f32) {
        self.puck = MIDDLE + vec2(x, 0.0);
        self.vel = Vec2::ZERO;
        self.stall = 0.0;
        self.pause = PAUSE;
        self.cpu = Mallet::at(RIGHT - 130.0);
        // Mallets must not start on top of the puck.
        self.player = Mallet::at(LEFT + 130.0);
    }
}

fn draw_mallet(pos: Vec2, color: Color) {
    let dark = Color::new(color.r * 0.6, color.g * 0.6, color.b * 0.6, 1.0);
    draw_circle(pos.x, pos.y + 3.0, MALLET, Color::new(0.0, 0.0, 0.0, 0.35));
    draw_circle(pos.x, pos.y, MALLET, dark);
    draw_circle(pos.x, pos.y, MALLET - 5.0, color);
    draw_circle(pos.x, pos.y, 15.0, dark);
    draw_circle(pos.x, pos.y - 2.0, 12.0, color);
}

impl Game for Hockey {
    fn update(&mut self, input: &Input, dt: f32) {
        self.aim(input, dt);
        if self.pause > 0.0 {
            self.pause -= dt;
            self.player.chase(self.target, PLAYER_SPEED, (LEFT, MIDDLE.x), dt);
            // Keep off the waiting puck.
            let away = self.player.pos - self.puck;
            let reach = MALLET + PUCK + 2.0;
            if away.length() < reach {
                self.player.pos = self.puck + away.normalize_or(vec2(-1.0, 0.0)) * reach;
            }
            return;
        }
        for _ in 0..STEPS {
            self.step(dt / STEPS as f32);
        }
        self.check_goal();
    }

    fn draw(&self) {
        let ice = Color::new(0.86, 0.92, 0.97, 1.0);
        draw_rectangle(LEFT - 10.0, TOP - 10.0, RIGHT - LEFT + 20.0, BOTTOM - TOP + 20.0, ui::LINE);
        draw_rectangle(LEFT, TOP, RIGHT - LEFT, BOTTOM - TOP, ice);
        for (x, color) in [(LEFT, BLUE), (RIGHT, RED)] {
            let pale = Color::new(color.r, color.g, color.b, 0.3);
            ui::big_circle(x, MIDDLE.y, GOAL_HALF + 30.0, pale);
            ui::big_circle(x, MIDDLE.y, GOAL_HALF + 25.0, ice);
        }
        // Hide what the goal circles drew outside the table.
        draw_rectangle(0.0, TOP, LEFT - 10.0, BOTTOM - TOP, ui::BACKGROUND);
        draw_rectangle(RIGHT + 10.0, TOP, 10.0, BOTTOM - TOP, ui::BACKGROUND);
        for x in [LEFT - 10.0, RIGHT] {
            draw_rectangle(x, TOP, 10.0, BOTTOM - TOP, ui::LINE);
            let hole = Color::new(0.02, 0.02, 0.04, 1.0);
            draw_rectangle(x, MIDDLE.y - GOAL_HALF, 10.0, 2.0 * GOAL_HALF, hole);
        }
        let line = Color::new(0.94, 0.33, 0.37, 0.5);
        draw_line(MIDDLE.x, TOP, MIDDLE.x, BOTTOM, 4.0, line);
        draw_poly_lines(MIDDLE.x, MIDDLE.y, 72, 70.0, 0.0, 4.0, line);

        for (goals, x, color) in [
            (self.goals, MIDDLE.x - 50.0, BLUE),
            (self.cpu_goals, MIDDLE.x + 50.0, RED),
        ] {
            ui::text_centered(&goals.to_string(), x, TOP + 56.0, 64.0, color);
        }

        if (LEFT - PUCK..RIGHT + PUCK).contains(&self.puck.x) {
            let Vec2 { x, y } = self.puck;
            draw_circle(x, y + 2.0, PUCK, Color::new(0.0, 0.0, 0.0, 0.3));
            draw_circle(x, y, PUCK, Color::new(0.12, 0.13, 0.18, 1.0));
            draw_circle_lines(x, y, PUCK - 6.0, 2.0, ui::MUTED);
        }
        draw_mallet(self.player.pos, BLUE);
        draw_mallet(self.cpu.pos, RED);
    }

    /// Goals count, and winning by more counts extra.
    fn score(&self) -> u32 {
        let lead = self.goals.saturating_sub(self.cpu_goals);
        let bonus = if self.goals == GOALS_TO_WIN { 20 * lead } else { 0 };
        10 * self.goals + bonus
    }

    fn status(&self) -> Status {
        if self.goals == GOALS_TO_WIN {
            Status::Won
        } else if self.cpu_goals == GOALS_TO_WIN {
            Status::Lost
        } else {
            Status::Playing
        }
    }

    fn info(&self) -> String {
        format!("First to {GOALS_TO_WIN}")
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Pointer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn mirror(p: Vec2) -> Vec2 {
        vec2(ui::WIDTH - p.x, p.y)
    }

    /// Plays until someone wins, with the player moved by `play`.
    fn finish(play: impl Fn(&Hockey) -> Vec2) -> Hockey {
        let mut g = Hockey::new();
        let mut time = 0.0;
        while g.status() == Status::Playing {
            let input = Input {
                mouse: play(&g),
                ..Default::default()
            };
            g.update(&input, DT);
            time += DT;
            assert!(time < 1800.0, "{} : {}", g.goals, g.cpu_goals);
            assert!(g.puck.is_finite() && (TOP..BOTTOM).contains(&g.puck.y));
            assert!(g.vel.length() <= MAX_PUCK_SPEED + 1.0);
        }
        g
    }

    #[test]
    fn a_good_player_wins_and_an_idle_one_loses() {
        // The player uses the computer's own tactics, but can move faster.
        let good = |g: &Hockey| {
            let vel = vec2(-g.vel.x, g.vel.y);
            let aim = AIMS[g.cpu_slip.abs() as usize % AIMS.len()];
            mirror(think(mirror(g.player.pos), mirror(g.puck), vel, aim, g.cpu_slip * 0.75))
        };
        // Many short matches, as a few could go either way by luck.
        let wins = (0..100)
            .filter(|_| finish(good).status() == Status::Won)
            .count();
        println!("won {wins} of 100");
        assert!(wins >= 80, "won {wins} of 100");
        let losses = (0..50)
            .filter(|_| finish(|_| MIDDLE).status() == Status::Lost)
            .count();
        assert!(losses >= 45, "lost {losses} of 50");
    }

    #[test]
    fn hitting_the_puck_sends_it_away() {
        let mut g = Hockey::new();
        g.target = MIDDLE;
        for _ in 0..60 {
            g.update(&Input::default(), DT);
            if g.vel.x > 0.0 {
                break;
            }
        }
        assert!(g.vel.x > 300.0);
    }

    #[test]
    fn the_puck_only_leaves_through_the_goals() {
        let mut g = Hockey::new();
        for (y, scores) in [(MIDDLE.y, true), (TOP + 60.0, false)] {
            g.puck = vec2(RIGHT - 60.0, y);
            g.vel = vec2(900.0, 0.0);
            // Out of the way
            g.cpu.pos = vec2(MIDDLE.x + MALLET, BOTTOM - MALLET);
            let before = g.goals;
            (0..12).for_each(|_| g.update(&Input::default(), DT));
            assert_eq!(g.goals > before, scores);
            g.pause = 0.0;
        }
    }

    #[test]
    fn a_stuck_puck_returns_to_the_middle() {
        let mut g = Hockey::new();
        g.puck = vec2(LEFT + PUCK, TOP + PUCK);
        for _ in 0..(STALL_TIME / DT) as u32 + 5 {
            g.update(&Input::default(), DT);
        }
        assert!((g.puck.x - MIDDLE.x).abs() < 60.0);
    }
}
