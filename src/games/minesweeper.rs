use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, HandStyle, Input, Status, ui};

const COLS: usize = 16;
const ROWS: usize = 14;
const MINES: usize = 32;
const TILE: f32 = 36.0;
const LEFT: f32 = (ui::WIDTH - COLS as f32 * TILE) / 2.0;
const BOARD_TOP: f32 = ui::TOP + (ui::HEIGHT - ui::TOP - ROWS as f32 * TILE) / 2.0;
/// Points for a win, minus one for each second taken.
const WIN_BONUS: u32 = 1000;

const RED: Color = Color::new(0.94, 0.33, 0.37, 1.0);
const NUMBER_COLORS: [Color; 8] = [
    Color::new(0.40, 0.68, 1.00, 1.0),
    Color::new(0.42, 0.84, 0.50, 1.0),
    Color::new(0.97, 0.45, 0.45, 1.0),
    Color::new(0.74, 0.58, 1.00, 1.0),
    Color::new(0.98, 0.66, 0.32, 1.0),
    Color::new(0.35, 0.84, 0.86, 1.0),
    Color::new(0.95, 0.60, 0.80, 1.0),
    Color::new(0.80, 0.82, 0.88, 1.0),
];

#[derive(Clone, Copy, Default)]
struct Cell {
    mine: bool,
    open: bool,
    flag: bool,
}

pub struct Minesweeper {
    cells: [[Cell; COLS]; ROWS],
    /// Mines are laid after the first dig, so that dig is always safe.
    laid: bool,
    cursor: (usize, usize),
    time: f32,
    opened: u32,
    bonus: u32,
    status: Status,
}

impl Default for Minesweeper {
    fn default() -> Self {
        Self::new()
    }
}

fn neighbors(x: usize, y: usize) -> impl Iterator<Item = (usize, usize)> {
    let xs = x.saturating_sub(1)..=(x + 1).min(COLS - 1);
    let ys = y.saturating_sub(1)..=(y + 1).min(ROWS - 1);
    ys.flat_map(move |ny| xs.clone().map(move |nx| (nx, ny)))
        .filter(move |&c| c != (x, y))
}

fn cell_at(point: Vec2) -> Option<(usize, usize)> {
    let x = ((point.x - LEFT) / TILE).floor();
    let y = ((point.y - BOARD_TOP) / TILE).floor();
    let inside = (0.0..COLS as f32).contains(&x) && (0.0..ROWS as f32).contains(&y);
    inside.then_some((x as usize, y as usize))
}

impl Minesweeper {
    pub fn new() -> Self {
        Self {
            cells: [[Cell::default(); COLS]; ROWS],
            laid: false,
            cursor: (COLS / 2, ROWS / 2),
            time: 0.0,
            opened: 0,
            bonus: 0,
            status: Status::Playing,
        }
    }

    /// Lays the mines away from the first dig and the cells around it.
    fn lay_mines(&mut self, x: usize, y: usize) {
        self.laid = true;
        let mut spots: Vec<(usize, usize)> = (0..ROWS)
            .flat_map(|cy| (0..COLS).map(move |cx| (cx, cy)))
            .filter(|&(cx, cy)| cx.abs_diff(x) > 1 || cy.abs_diff(y) > 1)
            .collect();
        for _ in 0..MINES {
            let (cx, cy) = spots.swap_remove(gen_range(0, spots.len()));
            self.cells[cy][cx].mine = true;
        }
    }

    fn mines_near(&self, x: usize, y: usize) -> usize {
        neighbors(x, y)
            .filter(|&(nx, ny)| self.cells[ny][nx].mine)
            .count()
    }

    fn dig(&mut self, x: usize, y: usize) {
        if self.cells[y][x].flag || self.cells[y][x].open {
            return;
        }
        if !self.laid {
            self.lay_mines(x, y);
        }
        if self.cells[y][x].mine {
            self.cells[y][x].open = true;
            self.status = Status::Lost;
            return;
        }
        // Open outwards from cells that have no mines around them.
        let mut queue = vec![(x, y)];
        while let Some((x, y)) = queue.pop() {
            let cell = &mut self.cells[y][x];
            if cell.open || cell.flag {
                continue;
            }
            cell.open = true;
            self.opened += 1;
            if self.mines_near(x, y) == 0 {
                queue.extend(neighbors(x, y));
            }
        }
        if self.opened as usize == COLS * ROWS - MINES {
            self.status = Status::Won;
            self.bonus = WIN_BONUS.saturating_sub(self.time as u32);
        }
    }

    fn toggle_flag(&mut self, x: usize, y: usize) {
        let cell = &mut self.cells[y][x];
        if !cell.open {
            cell.flag = !cell.flag;
        }
    }

    fn flags(&self) -> usize {
        self.cells.iter().flatten().filter(|c| c.flag).count()
    }
}

fn draw_mine(cx: f32, cy: f32) {
    for (dx, dy) in [(10.0, 0.0), (0.0, 10.0), (7.0, 7.0), (7.0, -7.0)] {
        draw_line(cx - dx, cy - dy, cx + dx, cy + dy, 2.5, ui::TEXT);
    }
    draw_circle(cx, cy, 7.0, ui::TEXT);
}

fn draw_flag(cx: f32, cy: f32) {
    draw_line(cx - 4.0, cy - 10.0, cx - 4.0, cy + 10.0, 2.5, ui::TEXT);
    draw_triangle(
        vec2(cx - 3.0, cy - 10.0),
        vec2(cx - 3.0, cy + 2.0),
        vec2(cx + 9.0, cy - 4.0),
        RED,
    );
}

impl Game for Minesweeper {
    fn update(&mut self, input: &Input, dt: f32) {
        if self.laid {
            self.time += dt;
        }
        let (x, y) = &mut self.cursor;
        if input.left_pressed {
            *x = x.saturating_sub(1);
        }
        if input.right_pressed {
            *x = (*x + 1).min(COLS - 1);
        }
        if input.up_pressed {
            *y = y.saturating_sub(1);
        }
        if input.down_pressed {
            *y = (*y + 1).min(ROWS - 1);
        }

        let mut dig = input.fire_pressed;
        let mut flag = input.flag_pressed;
        if (input.click || input.right_click)
            && let Some(cell) = cell_at(input.mouse)
        {
            self.cursor = cell;
            dig |= input.click;
            flag |= input.right_click;
        }
        let (x, y) = self.cursor;
        if flag {
            self.toggle_flag(x, y);
        } else if dig {
            self.dig(x, y);
        }
    }

    fn draw(&self) {
        for (y, row) in self.cells.iter().enumerate() {
            for (x, cell) in row.iter().enumerate() {
                let px = LEFT + x as f32 * TILE;
                let py = BOARD_TOP + y as f32 * TILE;
                let (cx, cy) = (px + TILE / 2.0, py + TILE / 2.0);
                let color = match cell {
                    Cell { open: true, mine: true, .. } => RED,
                    Cell { open: true, .. } => ui::PANEL,
                    _ => Color::new(0.27, 0.32, 0.47, 1.0),
                };
                draw_rectangle(px + 1.0, py + 1.0, TILE - 2.0, TILE - 2.0, color);
                if cell.mine && self.status != Status::Playing {
                    draw_mine(cx, cy);
                } else if cell.flag {
                    draw_flag(cx, cy);
                } else if cell.open {
                    let near = self.mines_near(x, y);
                    if near > 0 {
                        let color = NUMBER_COLORS[near - 1];
                        ui::text_centered(&near.to_string(), cx, cy + 9.0, 28.0, color);
                    }
                }
            }
        }
        let px = LEFT + self.cursor.0 as f32 * TILE;
        let py = BOARD_TOP + self.cursor.1 as f32 * TILE;
        draw_rectangle_lines(px, py, TILE, TILE, 5.0, ui::ACCENT);
    }

    fn score(&self) -> u32 {
        self.opened + self.bonus
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        let left = MINES as i32 - self.flags() as i32;
        format!("Mines {left}   Time {}", self.time as u32)
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Pointer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_dig_is_always_safe_and_opens_an_area() {
        for _ in 0..200 {
            let mut g = Minesweeper::new();
            g.dig(0, 0);
            assert_ne!(g.status, Status::Lost);
            assert!(g.opened >= 4);
            let mines = g.cells.iter().flatten().filter(|c| c.mine).count();
            assert_eq!(mines, MINES);
        }
    }

    #[test]
    fn digging_a_mine_loses_but_a_flag_protects_it() {
        let mut g = Minesweeper::new();
        g.laid = true;
        g.cells[3][3].mine = true;
        g.toggle_flag(3, 3);
        g.dig(3, 3);
        assert_eq!(g.status, Status::Playing);
        g.toggle_flag(3, 3);
        g.dig(3, 3);
        assert_eq!(g.status, Status::Lost);
    }

    #[test]
    fn opening_every_safe_cell_wins() {
        let mut g = Minesweeper::new();
        g.dig(5, 5);
        for y in 0..ROWS {
            for x in 0..COLS {
                if !g.cells[y][x].mine {
                    g.dig(x, y);
                }
            }
        }
        assert_eq!(g.status, Status::Won);
        assert_eq!(g.score() as usize, COLS * ROWS - MINES + 1000);
    }

    #[test]
    fn clicks_map_to_cells() {
        assert_eq!(cell_at(vec2(LEFT + 1.0, BOARD_TOP + 1.0)), Some((0, 0)));
        let far = vec2(LEFT + TILE * 15.5, BOARD_TOP + TILE * 13.5);
        assert_eq!(cell_at(far), Some((15, 13)));
        assert_eq!(cell_at(vec2(LEFT - 1.0, 300.0)), None);
    }
}
