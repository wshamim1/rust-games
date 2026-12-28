use macroquad::{color::hsl_to_rgb, prelude::*};

use crate::{Game, Input, Status, ui};

const HEIGHT: f32 = 30.0;
const START_WIDTH: f32 = 260.0;
/// Screen position of the moving block.
const MOVING_Y: f32 = 230.0;
/// How far the block swings to each side of the middle.
const REACH: f32 = 300.0;
const START_SPEED: f32 = 260.0;
const MAX_SPEED: f32 = 620.0;
const GRAVITY: f32 = 1400.0;

/// Drops this close count as perfect and lose nothing.
const PERFECT: f32 = 6.0;
/// Perfect drops in a row after which each one widens the tower again.
const GROW_STREAK: u32 = 3;
const GROW: f32 = 16.0;

/// Time to watch the last block fall.
const END_DELAY: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    /// Left side.
    x: f32,
    w: f32,
}

/// A cut-off piece.
struct Scrap {
    block: Block,
    y: f32,
    vel: f32,
    /// Its place in the tower, for its color.
    floor: usize,
}

pub struct Tower {
    /// From the ground up.
    blocks: Vec<Block>,
    moving: Block,
    dir: f32,
    scraps: Vec<Scrap>,
    streak: u32,
    /// How far the view still has to move up.
    scroll: f32,
    /// Time since the last perfect drop.
    glow: f32,
    /// Counts down after a miss.
    ending: Option<f32>,
}

impl Default for Tower {
    fn default() -> Self {
        Self::new()
    }
}

fn color_of(floor: usize) -> Color {
    let [r, g, b] = {
        let c = hsl_to_rgb((0.55 + floor as f32 * 0.025) % 1.0, 0.62, 0.58);
        [c.r, c.g, c.b]
    };
    Color::new(r, g, b, 1.0)
}

impl Tower {
    pub fn new() -> Self {
        let base = Block {
            x: (ui::WIDTH - START_WIDTH) / 2.0,
            w: START_WIDTH,
        };
        let mut game = Self {
            blocks: vec![base],
            moving: base,
            dir: 1.0,
            scraps: Vec::new(),
            streak: 0,
            scroll: 0.0,
            glow: 1.0,
            ending: None,
        };
        game.next_block();
        game
    }

    fn top(&self) -> Block {
        self.blocks[self.blocks.len() - 1]
    }

    fn floors(&self) -> u32 {
        self.blocks.len() as u32 - 1
    }

    fn speed(&self) -> f32 {
        (START_SPEED + 9.0 * self.floors() as f32).min(MAX_SPEED)
    }

    /// Sends in a block as wide as the top, from alternating sides.
    fn next_block(&mut self) {
        let w = self.top().w;
        self.dir = if self.blocks.len() % 2 == 1 { 1.0 } else { -1.0 };
        let middle = ui::WIDTH / 2.0 - self.dir * REACH;
        self.moving = Block {
            x: middle - w / 2.0,
            w,
        };
    }

    fn drop_block(&mut self) {
        let (top, new) = (self.top(), self.moving);
        let floor = self.blocks.len();
        let mut scrap = |block: Block| {
            self.scraps.push(Scrap {
                block,
                y: MOVING_Y,
                vel: 0.0,
                floor,
            });
        };
        let left = new.x.max(top.x);
        let right = (new.x + new.w).min(top.x + top.w);
        if right <= left {
            scrap(new);
            self.ending = Some(END_DELAY);
            return;
        }
        if (new.x - top.x).abs() <= PERFECT {
            self.streak += 1;
            self.glow = 0.0;
            let mut block = top;
            if self.streak >= GROW_STREAK {
                let w = (top.w + GROW).min(START_WIDTH);
                block = Block {
                    x: top.x - (w - top.w) / 2.0,
                    w,
                };
            }
            self.blocks.push(block);
        } else {
            self.streak = 0;
            if new.x < top.x {
                scrap(Block {
                    x: new.x,
                    w: left - new.x,
                });
            } else {
                scrap(Block {
                    x: right,
                    w: new.x + new.w - right,
                });
            }
            self.blocks.push(Block {
                x: left,
                w: right - left,
            });
        }
        self.scroll += HEIGHT;
        self.next_block();
    }
}

fn draw_block(block: Block, y: f32, color: Color) {
    let shade = |k: f32| Color::new(color.r * k, color.g * k, color.b * k, 1.0);
    draw_rectangle(block.x, y, block.w, HEIGHT, color);
    draw_rectangle(block.x, y, block.w, 5.0, shade(1.2));
    draw_rectangle(block.x, y + HEIGHT - 5.0, block.w, 5.0, shade(0.75));
}

impl Game for Tower {
    fn update(&mut self, input: &Input, dt: f32) {
        self.glow += dt;
        self.scroll -= self.scroll * (12.0 * dt).min(1.0);
        for s in &mut self.scraps {
            s.vel += GRAVITY * dt;
            s.y += s.vel * dt;
        }
        self.scraps.retain(|s| s.y < ui::HEIGHT);
        if let Some(time) = &mut self.ending {
            *time -= dt;
            return;
        }

        self.moving.x += self.dir * self.speed() * dt;
        let off = self.moving.x + self.moving.w / 2.0 - ui::WIDTH / 2.0;
        if off.abs() > REACH {
            self.dir = -off.signum();
        }
        if input.fire_pressed || input.down_pressed || input.click {
            self.drop_block();
        }
    }

    fn draw(&self) {
        // The sky darkens as the tower rises.
        let night = (self.floors() as f32 / 60.0).min(1.0);
        let mix = |day: f32, dark: f32| day + (dark - day) * night;
        for i in 0..14 {
            let t = i as f32 / 13.0;
            let color = Color::new(
                mix(0.16 + 0.24 * t, 0.03 + 0.05 * t),
                mix(0.30 + 0.28 * t, 0.03 + 0.06 * t),
                mix(0.50 + 0.22 * t, 0.09 + 0.12 * t),
                1.0,
            );
            draw_rectangle(0.0, ui::TOP + i as f32 * 40.0, ui::WIDTH, 40.0, color);
        }
        for i in 0..50 {
            let (x, y) = ((i * 197 % 800) as f32, ui::TOP + (i * 113 % 500) as f32);
            draw_rectangle(x, y, 2.0, 2.0, Color::new(1.0, 1.0, 1.0, night * 0.8));
        }

        let y_of = |floor: usize| {
            let below = (self.blocks.len() - floor) as f32;
            MOVING_Y + below * HEIGHT - self.scroll
        };
        let ground = y_of(0) + HEIGHT;
        if ground < ui::HEIGHT {
            let grass = Color::new(0.22, 0.42, 0.27, 1.0);
            draw_rectangle(0.0, ground, ui::WIDTH, ui::HEIGHT - ground, grass);
        }
        for (floor, &block) in self.blocks.iter().enumerate().rev() {
            let y = y_of(floor);
            if y > ui::HEIGHT {
                break;
            }
            draw_block(block, y, color_of(floor));
        }
        if self.glow < 0.5 {
            let grow = self.glow * 40.0;
            let (b, y) = (self.top(), y_of(self.blocks.len() - 1));
            draw_rectangle_lines(
                b.x - grow,
                y - grow,
                b.w + 2.0 * grow,
                HEIGHT + 2.0 * grow,
                5.0,
                Color::new(1.0, 1.0, 1.0, 1.0 - self.glow * 2.0),
            );
        }
        for s in &self.scraps {
            draw_block(s.block, s.y, color_of(s.floor));
        }
        if self.ending.is_none() {
            draw_block(self.moving, MOVING_Y, color_of(self.blocks.len()));
        }

        let cx = ui::WIDTH / 2.0;
        ui::text_centered(&self.floors().to_string(), cx, 130.0, 76.0, WHITE);
        if self.floors() == 0 && self.ending.is_none() {
            let hint = "Space, click or pinch to drop";
            ui::text_centered(hint, cx, 170.0, 24.0, ui::TEXT);
        } else if self.streak >= 1 && self.glow < 1.0 {
            let text = match self.streak {
                1 => "Perfect!".to_string(),
                n => format!("Perfect x{n}"),
            };
            ui::text_centered(&text, cx, 170.0, 30.0, ui::ACCENT);
        }
    }

    fn score(&self) -> u32 {
        self.floors()
    }

    fn status(&self) -> Status {
        if self.ending.is_some_and(|t| t <= 0.0) {
            Status::Lost
        } else {
            Status::Playing
        }
    }

    fn info(&self) -> String {
        format!("Floors {}", self.floors())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Drops the block `off` to the right of the top one.
    fn drop_at(g: &mut Tower, off: f32) {
        g.moving.x = g.top().x + off;
        g.drop_block();
    }

    #[test]
    fn overhang_is_cut_off_on_either_side() {
        let mut g = Tower::new();
        let base = g.top();
        drop_at(&mut g, 40.0);
        assert_eq!(g.top(), Block { x: base.x + 40.0, w: base.w - 40.0 });
        assert_eq!(g.scraps[0].block, Block { x: base.x + base.w, w: 40.0 });
        let second = g.top();
        drop_at(&mut g, -30.0);
        assert_eq!(g.top(), Block { x: second.x, w: second.w - 30.0 });
        assert_eq!(g.scraps[1].block, Block { x: second.x - 30.0, w: 30.0 });
        assert_eq!(g.score(), 2);
    }

    #[test]
    fn perfect_drops_keep_the_width_and_then_win_some_back() {
        let mut g = Tower::new();
        drop_at(&mut g, 60.0);
        let w = g.top().w;
        drop_at(&mut g, 4.0);
        drop_at(&mut g, -4.0);
        assert_eq!(g.top().w, w);
        drop_at(&mut g, 0.0);
        assert_eq!(g.top().w, w + GROW);
        for _ in 0..20 {
            drop_at(&mut g, 0.0);
        }
        assert_eq!(g.top().w, START_WIDTH);
    }

    #[test]
    fn missing_ends_the_game_after_the_block_falls() {
        let mut g = Tower::new();
        drop_at(&mut g, START_WIDTH + 1.0);
        assert_eq!((g.status(), g.score()), (Status::Playing, 0));
        for _ in 0..80 {
            g.update(&Input::default(), DT);
        }
        assert_eq!(g.status(), Status::Lost);
    }

    #[test]
    fn a_player_with_normal_reactions_builds_a_fair_tower() {
        let mut g = Tower::new();
        let mut waited = 0.0;
        while g.status() == Status::Playing && g.floors() < 100 {
            waited += DT;
            assert!(waited < 20.0, "no chance to drop");
            // Presses up to two frames early or late.
            let late = ((g.floors() * 7) % 5) as f32 - 2.0;
            let off = g.moving.x - g.top().x + g.dir * g.speed() * DT * late;
            let fire_pressed = off.abs() < g.speed() * DT * 0.6;
            let before = g.floors();
            let input = Input {
                fire_pressed,
                ..Default::default()
            };
            g.update(&input, DT);
            if g.floors() > before {
                waited = 0.0;
            }
        }
        println!("floors: {}", g.floors());
        assert!((15..100).contains(&g.floors()));
    }
}
