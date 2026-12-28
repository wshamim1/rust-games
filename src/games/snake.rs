use std::collections::VecDeque;

use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const COLS: i32 = 40;
const ROWS: i32 = 28;
const TILE: f32 = 20.0;
const START_STEP: f32 = 0.13;
const MIN_STEP: f32 = 0.055;

type Cell = (i32, i32);

pub struct Snake {
    /// Head first.
    body: VecDeque<Cell>,
    dir: Cell,
    /// Turns waiting to be applied, one per step, so quick turns aren't lost.
    turns: VecDeque<Cell>,
    food: Cell,
    timer: f32,
    score: u32,
    status: Status,
}

impl Default for Snake {
    fn default() -> Self {
        Self::new()
    }
}

impl Snake {
    pub fn new() -> Self {
        let (x, y) = (COLS / 2, ROWS / 2);
        let mut game = Self {
            body: (0..4).map(|i| (x - i, y)).collect(),
            dir: (1, 0),
            turns: VecDeque::new(),
            food: (0, 0),
            timer: 0.0,
            score: 0,
            status: Status::Playing,
        };
        game.place_food();
        game
    }

    /// Puts food on a random free cell, or wins the game if there is none.
    fn place_food(&mut self) {
        let free: Vec<Cell> = (0..ROWS)
            .flat_map(|y| (0..COLS).map(move |x| (x, y)))
            .filter(|c| !self.body.contains(c))
            .collect();
        if free.is_empty() {
            self.status = Status::Won;
        } else {
            self.food = free[gen_range(0, free.len())];
        }
    }

    fn turn(&mut self, dir: Cell) {
        let last = self.turns.back().copied().unwrap_or(self.dir);
        let same_axis = (last.0 == 0) == (dir.0 == 0);
        if !same_axis && self.turns.len() < 2 {
            self.turns.push_back(dir);
        }
    }

    fn step_time(&self) -> f32 {
        (START_STEP - self.score as f32 / 10.0 * 0.002).max(MIN_STEP)
    }

    fn step(&mut self) {
        if let Some(dir) = self.turns.pop_front() {
            self.dir = dir;
        }
        let (x, y) = self.body[0];
        let head = (x + self.dir.0, y + self.dir.1);
        let eating = head == self.food;
        // The tail moves out of the way unless the snake is growing.
        if !eating {
            self.body.pop_back();
        }
        let outside = head.0 < 0 || head.0 >= COLS || head.1 < 0 || head.1 >= ROWS;
        if outside || self.body.contains(&head) {
            self.status = Status::Lost;
            return;
        }
        self.body.push_front(head);
        if eating {
            self.score += 10;
            self.place_food();
        }
    }
}

impl Game for Snake {
    fn update(&mut self, input: &Input, dt: f32) {
        for (pressed, dir) in [
            (input.left_pressed, (-1, 0)),
            (input.right_pressed, (1, 0)),
            (input.up_pressed, (0, -1)),
            (input.down_pressed, (0, 1)),
        ] {
            if pressed {
                self.turn(dir);
            }
        }
        self.timer += dt;
        while self.status == Status::Playing && self.timer >= self.step_time() {
            self.timer -= self.step_time();
            self.step();
        }
    }

    fn draw(&self) {
        for y in 0..ROWS {
            for x in 0..COLS {
                if (x + y) % 2 == 0 {
                    let (px, py) = (x as f32 * TILE, ui::TOP + y as f32 * TILE);
                    draw_rectangle(px, py, TILE, TILE, Color::new(0.07, 0.085, 0.13, 1.0));
                }
            }
        }

        let center = |(x, y): Cell| {
            vec2(
                (x as f32 + 0.5) * TILE,
                ui::TOP + (y as f32 + 0.5) * TILE,
            )
        };

        let food = center(self.food);
        draw_circle(food.x, food.y, 7.5, Color::new(0.95, 0.30, 0.33, 1.0));
        draw_circle(food.x - 2.5, food.y - 2.5, 2.0, Color::new(1.0, 0.8, 0.8, 1.0));

        // Joined circles and bars give the body a smooth, rounded look.
        let len = self.body.len() as f32;
        for (i, &cell) in self.body.iter().enumerate().rev() {
            let fade = 1.0 - 0.5 * i as f32 / len;
            let color = Color::new(0.25 * fade, 0.88 * fade, 0.50 * fade, 1.0);
            let c = center(cell);
            draw_circle(c.x, c.y, 8.0, color);
            if let Some(&next) = self.body.get(i + 1) {
                let n = center(next);
                draw_line(c.x, c.y, n.x, n.y, 16.0, color);
            }
        }

        let head = center(self.body[0]);
        let forward = vec2(self.dir.0 as f32, self.dir.1 as f32);
        for side in [-1.0, 1.0] {
            let eye = head + forward * 3.0 + forward.perp() * 3.5 * side;
            draw_circle(eye.x, eye.y, 2.0, ui::BACKGROUND);
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        format!("Length {}", self.body.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eating_grows_and_scores() {
        let mut g = Snake::new();
        g.food = (g.body[0].0 + 1, g.body[0].1);
        g.step();
        assert_eq!((g.body.len(), g.score), (5, 10));
        assert!(!g.body.contains(&g.food));
    }

    #[test]
    fn hitting_a_wall_loses() {
        let mut g = Snake::new();
        g.food = (0, 0);
        for _ in 0..COLS {
            if g.status == Status::Playing {
                g.step();
            }
        }
        assert_eq!(g.status, Status::Lost);
    }

    #[test]
    fn cannot_reverse_but_keeps_quick_turns() {
        let mut g = Snake::new();
        g.turn((-1, 0));
        assert!(g.turns.is_empty());
        g.turn((0, -1));
        g.turn((-1, 0));
        assert_eq!(g.turns, [(0, -1), (-1, 0)]);
    }

    #[test]
    fn can_follow_its_own_tail_but_not_bite_itself() {
        let square = [(5, 5), (5, 6), (6, 6), (6, 5)];
        let mut g = Snake::new();
        g.food = (0, 0);
        g.body = square.into();
        g.step();
        assert_eq!(g.status, Status::Playing);

        g.body = square.into();
        g.body.push_back((7, 5));
        g.step();
        assert_eq!(g.status, Status::Lost);
    }
}
