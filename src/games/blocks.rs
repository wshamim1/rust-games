use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const COLS: i32 = 10;
const ROWS: i32 = 20;
const TILE: f32 = 26.0;
const LEFT: f32 = (ui::WIDTH - COLS as f32 * TILE) / 2.0;
const BOARD_TOP: f32 = ui::TOP + 20.0;

/// How long a piece can rest before it locks.
const LOCK_DELAY: f32 = 0.5;
/// Moves that can restart the lock delay, so a piece can't be stalled forever.
const MAX_LOCK_RESETS: u32 = 15;
/// Delay before a held key repeats, then the time between repeats.
const REPEAT_DELAY: f32 = 0.17;
const REPEAT_EVERY: f32 = 0.04;
const SOFT_DROP: f32 = 0.04;

const LINE_POINTS: [u32; 5] = [0, 100, 300, 500, 800];

type Cells = [(i32, i32); 4];

struct Shape {
    /// Width of the square box the piece rotates in.
    size: i32,
    cells: Cells,
    color: Color,
}

const SHAPES: [Shape; 7] = [
    // I
    Shape {
        size: 4,
        cells: [(0, 1), (1, 1), (2, 1), (3, 1)],
        color: Color::new(0.30, 0.82, 0.92, 1.0),
    },
    // O
    Shape {
        size: 2,
        cells: [(0, 0), (1, 0), (0, 1), (1, 1)],
        color: Color::new(0.97, 0.80, 0.30, 1.0),
    },
    // T
    Shape {
        size: 3,
        cells: [(1, 0), (0, 1), (1, 1), (2, 1)],
        color: Color::new(0.68, 0.45, 0.93, 1.0),
    },
    // S
    Shape {
        size: 3,
        cells: [(1, 0), (2, 0), (0, 1), (1, 1)],
        color: Color::new(0.40, 0.83, 0.45, 1.0),
    },
    // Z
    Shape {
        size: 3,
        cells: [(0, 0), (1, 0), (1, 1), (2, 1)],
        color: Color::new(0.93, 0.33, 0.38, 1.0),
    },
    // J
    Shape {
        size: 3,
        cells: [(0, 0), (0, 1), (1, 1), (2, 1)],
        color: Color::new(0.33, 0.50, 0.95, 1.0),
    },
    // L
    Shape {
        size: 3,
        cells: [(2, 0), (0, 1), (1, 1), (2, 1)],
        color: Color::new(0.97, 0.58, 0.26, 1.0),
    },
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    kind: usize,
    x: i32,
    y: i32,
    cells: Cells,
}

impl Piece {
    fn new(kind: usize) -> Self {
        let shape = &SHAPES[kind];
        Self {
            kind,
            x: (COLS - shape.size) / 2,
            y: 0,
            cells: shape.cells,
        }
    }

    fn moved(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }

    fn rotated(self) -> Self {
        let size = SHAPES[self.kind].size;
        Self {
            cells: self.cells.map(|(x, y)| (size - 1 - y, x)),
            ..self
        }
    }

    fn blocks(&self) -> Cells {
        self.cells.map(|(x, y)| (self.x + x, self.y + y))
    }
}

pub struct Blocks {
    /// The shape index that fills each cell, if any.
    board: [[Option<usize>; COLS as usize]; ROWS as usize],
    piece: Piece,
    next: usize,
    bag: Vec<usize>,
    fall_timer: f32,
    lock_timer: f32,
    lock_resets: u32,
    repeat_timer: f32,
    lines: u32,
    score: u32,
    status: Status,
}

impl Default for Blocks {
    fn default() -> Self {
        Self::new()
    }
}

/// Deals each of the seven shapes once, in random order, before repeating.
fn draw_from(bag: &mut Vec<usize>) -> usize {
    if bag.is_empty() {
        bag.extend(0..SHAPES.len());
    }
    bag.swap_remove(gen_range(0, bag.len()))
}

impl Blocks {
    pub fn new() -> Self {
        let mut bag = Vec::new();
        let first = draw_from(&mut bag);
        let next = draw_from(&mut bag);
        Self {
            board: [[None; COLS as usize]; ROWS as usize],
            piece: Piece::new(first),
            next,
            bag,
            fall_timer: 0.0,
            lock_timer: 0.0,
            lock_resets: 0,
            repeat_timer: 0.0,
            lines: 0,
            score: 0,
            status: Status::Playing,
        }
    }

    fn level(&self) -> u32 {
        self.lines / 10 + 1
    }

    fn fall_time(&self) -> f32 {
        (0.8 * 0.82f32.powi(self.level() as i32 - 1)).max(0.03)
    }

    /// Cells above the board are allowed so pieces can rotate at the top.
    fn fits(&self, piece: &Piece) -> bool {
        piece.blocks().iter().all(|&(x, y)| {
            (0..COLS).contains(&x)
                && y < ROWS
                && (y < 0 || self.board[y as usize][x as usize].is_none())
        })
    }

    fn try_place(&mut self, piece: Piece) -> bool {
        if !self.fits(&piece) {
            return false;
        }
        self.piece = piece;
        if self.lock_resets < MAX_LOCK_RESETS && self.lock_timer > 0.0 {
            self.lock_resets += 1;
            self.lock_timer = 0.0;
        }
        true
    }

    /// Rotates clockwise, nudging the piece if a wall or block is in the way.
    fn rotate(&mut self) {
        let turned = self.piece.rotated();
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (-2, 0), (2, 0)] {
            if self.try_place(turned.moved(dx, dy)) {
                return;
            }
        }
    }

    fn landing(&self) -> Piece {
        let mut piece = self.piece;
        while self.fits(&piece.moved(0, 1)) {
            piece.y += 1;
        }
        piece
    }

    fn hard_drop(&mut self) {
        let landing = self.landing();
        self.score += 2 * (landing.y - self.piece.y) as u32;
        self.piece = landing;
        self.lock();
    }

    fn lock(&mut self) {
        for (x, y) in self.piece.blocks() {
            if y < 0 {
                self.status = Status::Lost;
                return;
            }
            self.board[y as usize][x as usize] = Some(self.piece.kind);
        }
        self.clear_lines();

        self.piece = Piece::new(self.next);
        self.next = draw_from(&mut self.bag);
        self.fall_timer = 0.0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        if !self.fits(&self.piece) {
            self.status = Status::Lost;
        }
    }

    fn clear_lines(&mut self) {
        let points_level = self.level();
        let mut kept = [[None; COLS as usize]; ROWS as usize];
        let mut target = ROWS as usize;
        for row in self.board.iter().rev() {
            if row.iter().any(Option::is_none) {
                target -= 1;
                kept[target] = *row;
            }
        }
        // Rows that weren't copied are the ones that were full.
        let cleared = target;
        self.board = kept;
        self.lines += cleared as u32;
        self.score += LINE_POINTS[cleared] * points_level;
    }

    fn move_sideways(&mut self, input: &Input, dt: f32) {
        if input.left_pressed || input.right_pressed {
            let dx = if input.left_pressed { -1 } else { 1 };
            self.try_place(self.piece.moved(dx, 0));
            self.repeat_timer = -REPEAT_DELAY;
        } else if input.left != input.right {
            let dx = if input.left { -1 } else { 1 };
            self.repeat_timer += dt;
            while self.repeat_timer >= REPEAT_EVERY {
                self.repeat_timer -= REPEAT_EVERY;
                self.try_place(self.piece.moved(dx, 0));
            }
        }
    }
}

fn draw_tile(x: f32, y: f32, color: Color) {
    let size = TILE - 2.0;
    draw_rectangle(x + 1.0, y + 1.0, size, size, color);
    draw_rectangle(x + 1.0, y + 1.0, size, 4.0, Color::new(1.0, 1.0, 1.0, 0.25));
}

fn cell_pos(x: i32, y: i32) -> (f32, f32) {
    (LEFT + x as f32 * TILE, BOARD_TOP + y as f32 * TILE)
}

impl Game for Blocks {
    fn update(&mut self, input: &Input, dt: f32) {
        if input.up_pressed {
            self.rotate();
        }
        self.move_sideways(input, dt);
        if input.fire_pressed {
            self.hard_drop();
            return;
        }

        if !self.fits(&self.piece.moved(0, 1)) {
            self.fall_timer = 0.0;
            self.lock_timer += dt;
            if self.lock_timer >= LOCK_DELAY {
                self.lock();
            }
            return;
        }

        let normal = self.fall_time();
        let step = if input.down {
            normal.min(SOFT_DROP)
        } else {
            normal
        };
        // Releasing soft drop must not leave the timer ahead of itself.
        self.fall_timer = (self.fall_timer + dt).min(step + dt);
        while self.fall_timer >= step && self.fits(&self.piece.moved(0, 1)) {
            self.fall_timer -= step;
            self.piece.y += 1;
            if input.down {
                self.score += 1;
            }
        }
    }

    fn draw(&self) {
        let (w, h) = (COLS as f32 * TILE, ROWS as f32 * TILE);
        draw_rectangle(LEFT, BOARD_TOP, w, h, Color::new(0.07, 0.085, 0.13, 1.0));
        for x in 1..COLS {
            let px = LEFT + x as f32 * TILE;
            draw_line(px, BOARD_TOP, px, BOARD_TOP + h, 1.0, ui::PANEL);
        }
        for y in 1..ROWS {
            let py = BOARD_TOP + y as f32 * TILE;
            draw_line(LEFT, py, LEFT + w, py, 1.0, ui::PANEL);
        }
        draw_rectangle_lines(LEFT - 2.0, BOARD_TOP - 2.0, w + 4.0, h + 4.0, 4.0, ui::LINE);

        for (y, row) in self.board.iter().enumerate() {
            for (x, cell) in row.iter().enumerate() {
                if let Some(kind) = cell {
                    let (px, py) = cell_pos(x as i32, y as i32);
                    draw_tile(px, py, SHAPES[*kind].color);
                }
            }
        }

        if self.status == Status::Playing {
            let color = SHAPES[self.piece.kind].color;
            let ghost = Color { a: 0.22, ..color };
            for (x, y) in self.landing().blocks().into_iter().filter(|c| c.1 >= 0) {
                let (px, py) = cell_pos(x, y);
                draw_rectangle(px + 1.0, py + 1.0, TILE - 2.0, TILE - 2.0, ghost);
            }
            for (x, y) in self.piece.blocks().into_iter().filter(|c| c.1 >= 0) {
                let (px, py) = cell_pos(x, y);
                draw_tile(px, py, color);
            }
        }

        let side = LEFT + w + 36.0;
        ui::text("NEXT", side, BOARD_TOP + 18.0, 22.0, ui::MUTED);
        for (x, y) in SHAPES[self.next].cells {
            draw_tile(
                side + x as f32 * TILE,
                BOARD_TOP + 36.0 + y as f32 * TILE,
                SHAPES[self.next].color,
            );
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        format!("Level {}   Lines {}", self.level(), self.lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn with_piece(kind: usize) -> Blocks {
        let mut g = Blocks::new();
        g.piece = Piece::new(kind);
        g
    }

    #[test]
    fn four_rotations_return_to_the_start() {
        for kind in 0..SHAPES.len() {
            let p = Piece::new(kind);
            let mut cells = p.rotated().rotated().rotated().rotated().cells;
            let mut original = p.cells;
            cells.sort();
            original.sort();
            assert_eq!(cells, original);
        }
    }

    #[test]
    fn bag_deals_every_shape_once() {
        let mut bag = Vec::new();
        let mut dealt: Vec<usize> = (0..7).map(|_| draw_from(&mut bag)).collect();
        dealt.sort();
        assert_eq!(dealt, [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn full_rows_clear_and_rows_above_fall() {
        let mut g = Blocks::new();
        g.board[19] = [Some(0); 10];
        g.board[17] = [Some(0); 10];
        g.board[18][3] = Some(5);
        g.board[16][7] = Some(6);
        g.clear_lines();
        assert_eq!((g.lines, g.score), (2, 300));
        assert_eq!(g.board[19][3], Some(5));
        assert_eq!(g.board[18][7], Some(6));
        assert_eq!(g.board.iter().flatten().flatten().count(), 2);
    }

    #[test]
    fn hard_drop_lands_on_the_floor() {
        let mut g = with_piece(1);
        g.hard_drop();
        assert_eq!(g.board[19].iter().flatten().count(), 2);
        assert_eq!(g.score, 36);
    }

    #[test]
    fn rotating_against_a_wall_kicks_the_piece_in() {
        let mut g = with_piece(0);
        g.piece = g.piece.rotated();
        while g.fits(&g.piece.moved(-1, 0)) {
            g.piece.x -= 1;
        }
        let before = g.piece;
        g.rotate();
        assert_ne!(g.piece, before);
        assert!(g.fits(&g.piece));
    }

    #[test]
    fn spinning_cannot_stall_a_piece_forever() {
        let mut g = with_piece(2);
        g.piece = g.landing();
        let spin = Input { up_pressed: true, ..Default::default() };
        for _ in 0..60 * 20 {
            g.update(&spin, DT);
        }
        assert!(g.board.iter().flatten().any(Option::is_some));
    }

    #[test]
    fn stacking_to_the_top_loses() {
        let mut g = Blocks::new();
        for _ in 0..30 {
            if g.status == Status::Playing {
                g.hard_drop();
            }
        }
        assert_eq!(g.status, Status::Lost);
    }
}
