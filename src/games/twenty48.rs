use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const N: usize = 4;
const TILE: f32 = 116.0;
const GAP: f32 = 12.0;
const SIZE: f32 = N as f32 * (TILE + GAP) + GAP;
const LEFT: f32 = (ui::WIDTH - SIZE) / 2.0;
const BOARD_TOP: f32 = ui::TOP + (ui::HEIGHT - ui::TOP - SIZE) / 2.0;
const POP_TIME: f32 = 0.12;

type Board = [[u32; N]; N];

#[derive(Clone, Copy, Debug)]
enum Dir {
    Left,
    Right,
    Up,
    Down,
}

pub struct Twenty48 {
    board: Board,
    /// The newest tile and how long it has been growing into place.
    newest: (usize, usize),
    pop: f32,
    score: u32,
    status: Status,
}

impl Default for Twenty48 {
    fn default() -> Self {
        Self::new()
    }
}

/// Slides a row towards index 0. Returns the new row and the points earned.
fn slide(row: [u32; N]) -> ([u32; N], u32) {
    let mut out = [0; N];
    let mut len = 0;
    let mut points = 0;
    let mut can_merge = false;
    for value in row.into_iter().filter(|&v| v != 0) {
        if can_merge && out[len - 1] == value {
            out[len - 1] *= 2;
            points += out[len - 1];
            // A merged tile can't merge again in the same move.
            can_merge = false;
        } else {
            out[len] = value;
            len += 1;
            can_merge = true;
        }
    }
    (out, points)
}

fn shift(board: &Board, dir: Dir) -> (Board, u32) {
    // The cell at step `i` along line `line`, counted from the edge moved to.
    let cell = |line: usize, i: usize| match dir {
        Dir::Left => (line, i),
        Dir::Right => (line, N - 1 - i),
        Dir::Up => (i, line),
        Dir::Down => (N - 1 - i, line),
    };
    let mut out = [[0; N]; N];
    let mut points = 0;
    for line in 0..N {
        let row = std::array::from_fn(|i| {
            let (y, x) = cell(line, i);
            board[y][x]
        });
        let (row, gained) = slide(row);
        points += gained;
        for (i, value) in row.into_iter().enumerate() {
            let (y, x) = cell(line, i);
            out[y][x] = value;
        }
    }
    (out, points)
}

fn can_move(board: &Board) -> bool {
    [Dir::Left, Dir::Right, Dir::Up, Dir::Down]
        .into_iter()
        .any(|dir| shift(board, dir).0 != *board)
}

fn tile_color(value: u32) -> Color {
    match value {
        2 => Color::new(0.24, 0.29, 0.42, 1.0),
        4 => Color::new(0.25, 0.38, 0.58, 1.0),
        8 => Color::new(0.20, 0.52, 0.68, 1.0),
        16 => Color::new(0.16, 0.60, 0.58, 1.0),
        32 => Color::new(0.26, 0.64, 0.40, 1.0),
        64 => Color::new(0.58, 0.64, 0.24, 1.0),
        128 => Color::new(0.80, 0.60, 0.20, 1.0),
        256 => Color::new(0.87, 0.47, 0.20, 1.0),
        512 => Color::new(0.86, 0.33, 0.28, 1.0),
        1024 => Color::new(0.80, 0.28, 0.50, 1.0),
        _ => Color::new(0.58, 0.34, 0.86, 1.0),
    }
}

impl Twenty48 {
    pub fn new() -> Self {
        let mut game = Self {
            board: [[0; N]; N],
            newest: (0, 0),
            pop: 0.0,
            score: 0,
            status: Status::Playing,
        };
        game.add_tile();
        game.add_tile();
        game
    }

    /// Puts a 2, or sometimes a 4, on a random empty cell.
    fn add_tile(&mut self) {
        let empty: Vec<(usize, usize)> = (0..N)
            .flat_map(|y| (0..N).map(move |x| (y, x)))
            .filter(|&(y, x)| self.board[y][x] == 0)
            .collect();
        if empty.is_empty() {
            return;
        }
        let (y, x) = empty[gen_range(0, empty.len())];
        self.board[y][x] = if gen_range(0, 10) == 0 { 4 } else { 2 };
        self.newest = (y, x);
        self.pop = 0.0;
    }

    fn play(&mut self, dir: Dir) {
        let (board, points) = shift(&self.board, dir);
        if board == self.board {
            return;
        }
        self.board = board;
        self.score += points;
        self.add_tile();
        if !can_move(&self.board) {
            self.status = Status::Lost;
        }
    }

    fn largest(&self) -> u32 {
        self.board.iter().flatten().copied().max().unwrap_or(0)
    }
}

impl Game for Twenty48 {
    fn update(&mut self, input: &Input, dt: f32) {
        self.pop = (self.pop + dt).min(POP_TIME);
        let dir = if input.left_pressed {
            Dir::Left
        } else if input.right_pressed {
            Dir::Right
        } else if input.up_pressed {
            Dir::Up
        } else if input.down_pressed {
            Dir::Down
        } else {
            return;
        };
        self.play(dir);
    }

    fn draw(&self) {
        draw_rectangle(LEFT, BOARD_TOP, SIZE, SIZE, ui::PANEL);
        for (y, row) in self.board.iter().enumerate() {
            for (x, &value) in row.iter().enumerate() {
                let px = LEFT + GAP + x as f32 * (TILE + GAP);
                let py = BOARD_TOP + GAP + y as f32 * (TILE + GAP);
                draw_rectangle(px, py, TILE, TILE, ui::BACKGROUND);
                if value == 0 {
                    continue;
                }
                let grow = if (y, x) == self.newest {
                    0.4 + 0.6 * self.pop / POP_TIME
                } else {
                    1.0
                };
                let size = TILE * grow;
                let inset = (TILE - size) / 2.0;
                draw_rectangle(px + inset, py + inset, size, size, tile_color(value));
                let label = value.to_string();
                let font = if label.len() <= 3 { 52.0 } else { 40.0 } * grow;
                let baseline = py + TILE / 2.0 + font * 0.3;
                ui::text_centered(&label, px + TILE / 2.0, baseline, font, ui::TEXT);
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
        let largest = self.largest();
        if largest >= 2048 {
            format!("Largest {largest} - you made it!")
        } else {
            format!("Largest {largest}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_slide_and_merge_once() {
        assert_eq!(slide([0, 2, 0, 2]), ([4, 0, 0, 0], 4));
        assert_eq!(slide([2, 2, 2, 2]), ([4, 4, 0, 0], 8));
        assert_eq!(slide([4, 2, 2, 0]), ([4, 4, 0, 0], 4));
        assert_eq!(slide([2, 2, 2, 0]), ([4, 2, 0, 0], 4));
        assert_eq!(slide([2, 4, 2, 4]), ([2, 4, 2, 4], 0));
    }

    #[test]
    fn each_direction_moves_to_its_edge() {
        let mut board = [[0; N]; N];
        board[1][2] = 2;
        assert_eq!(shift(&board, Dir::Left).0[1][0], 2);
        assert_eq!(shift(&board, Dir::Right).0[1][3], 2);
        assert_eq!(shift(&board, Dir::Up).0[0][2], 2);
        assert_eq!(shift(&board, Dir::Down).0[3][2], 2);
    }

    #[test]
    fn a_move_that_changes_nothing_adds_no_tile() {
        let mut g = Twenty48::new();
        g.board = [[0; N]; N];
        g.board[0][0] = 2;
        g.play(Dir::Left);
        assert_eq!(g.board.iter().flatten().filter(|&&v| v > 0).count(), 1);
        g.play(Dir::Right);
        assert_eq!(g.board.iter().flatten().filter(|&&v| v > 0).count(), 2);
    }

    #[test]
    fn full_board_without_pairs_is_stuck() {
        let mut board = [[2, 4, 2, 4], [4, 2, 4, 2], [2, 4, 2, 4], [4, 2, 4, 2]];
        assert!(!can_move(&board));
        board[3][3] = 4;
        assert!(can_move(&board));
    }
}
