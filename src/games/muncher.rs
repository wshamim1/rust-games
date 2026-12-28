use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, Input, Status, ui};

const COLS: i32 = 19;
const ROWS: i32 = 21;
const TILE: f32 = 26.0;
const LEFT: f32 = (ui::WIDTH - COLS as f32 * TILE) / 2.0;
const MAZE_TOP: f32 = ui::TOP + (ui::HEIGHT - ui::TOP - ROWS as f32 * TILE) / 2.0;

/// `#` wall, `.` dot, `o` power dot, `-` door only ghosts can use.
/// The open row in the middle wraps around.
const MAZE: [&[u8; COLS as usize]; ROWS as usize] = [
    b"###################",
    b"#........#........#",
    b"#o##.###.#.###.##o#",
    b"#.................#",
    b"#.##.#.#####.#.##.#",
    b"#....#...#...#....#",
    b"####.### # ###.####",
    b"   #.#       #.#   ",
    b"####.# ##-## #.####",
    b"    .  #   #  .    ",
    b"####.# ##### #.####",
    b"   #.#       #.#   ",
    b"####.# ##### #.####",
    b"#........#........#",
    b"#.##.###.#.###.##.#",
    b"#o.#...........#.o#",
    b"##.#.#.#####.#.#.##",
    b"#....#...#...#....#",
    b"#.######.#.######.#",
    b"#.................#",
    b"###################",
];

type Cell = (i32, i32);
const STILL: Cell = (0, 0);
const DIRS: [Cell; 4] = [(0, -1), (-1, 0), (0, 1), (1, 0)];

const START: Cell = (9, 15);
const HOUSE: Cell = (9, 9);
/// The cell just outside the ghosts' door.
const EXIT: Cell = (9, 7);

const FRIGHT_TIME: f32 = 6.5;
/// Ghosts alternate between heading for their corners and chasing.
const SCATTER_TIME: f32 = 6.0;
const CHASE_TIME: f32 = 18.0;
const READY_TIME: f32 = 1.5;

/// Something moving between two neighboring cells.
#[derive(Clone, Copy)]
struct Mover {
    cell: Cell,
    dir: Cell,
    /// How far it is from `cell` to the next one, from 0 to 1.
    progress: f32,
}

impl Mover {
    fn new(cell: Cell) -> Self {
        Self { cell, dir: STILL, progress: 0.0 }
    }

    fn pos(&self) -> Vec2 {
        vec2(
            self.cell.0 as f32 + self.dir.0 as f32 * self.progress,
            self.cell.1 as f32 + self.dir.1 as f32 * self.progress,
        )
    }

    fn reverse(&mut self) {
        self.cell = step(self.cell, self.dir);
        self.dir = (-self.dir.0, -self.dir.1);
        self.progress = 1.0 - self.progress;
    }
}

struct Ghost {
    mover: Mover,
    /// Seconds before it leaves the house.
    wait: f32,
    frightened: bool,
}

pub struct Muncher {
    player: Mover,
    want: Cell,
    ghosts: [Ghost; 4],
    /// What is left to eat: `.`, `o` or a space.
    dots: [[u8; COLS as usize]; ROWS as usize],
    fright: f32,
    /// Ghosts eaten during the current power dot.
    streak: u32,
    ready: f32,
    clock: f32,
    lives: u32,
    level: u32,
    score: u32,
}

impl Default for Muncher {
    fn default() -> Self {
        Self::new()
    }
}

fn step(cell: Cell, dir: Cell) -> Cell {
    ((cell.0 + dir.0).rem_euclid(COLS), cell.1 + dir.1)
}

fn tile(cell: Cell) -> u8 {
    MAZE[cell.1 as usize][cell.0 as usize]
}

fn in_house(cell: Cell) -> bool {
    tile(cell) == b'-' || (cell.1 == HOUSE.1 && (cell.0 - HOUSE.0).abs() <= 1)
}

fn ghosts() -> [Ghost; 4] {
    [(EXIT, 0.0), ((9, 9), 2.0), ((8, 9), 5.0), ((10, 9), 8.0)].map(|(cell, wait)| Ghost {
        mover: Mover::new(cell),
        wait,
        frightened: false,
    })
}

fn full_dots() -> [[u8; COLS as usize]; ROWS as usize] {
    MAZE.map(|row| row.map(|c| if c == b'.' || c == b'o' { c } else { b' ' }))
}

impl Muncher {
    pub fn new() -> Self {
        Self {
            player: Mover::new(START),
            want: STILL,
            ghosts: ghosts(),
            dots: full_dots(),
            fright: 0.0,
            streak: 0,
            ready: READY_TIME,
            clock: 0.0,
            lives: 3,
            level: 1,
            score: 0,
        }
    }

    /// Puts everyone back in place, keeping the dots.
    fn reset_positions(&mut self) {
        self.player = Mover::new(START);
        self.want = STILL;
        self.ghosts = ghosts();
        self.fright = 0.0;
        self.ready = READY_TIME;
        self.clock = 0.0;
    }

    fn move_player(&mut self, dt: f32) {
        let open = |cell, dir| dir != STILL && !matches!(tile(step(cell, dir)), b'#' | b'-');
        let speed = (6.6 + 0.2 * self.level as f32).min(8.5);

        if self.player.dir == STILL {
            if !open(self.player.cell, self.want) {
                return;
            }
            self.player.dir = self.want;
        } else if self.want == (-self.player.dir.0, -self.player.dir.1) {
            self.player.reverse();
        }
        self.player.progress += speed * dt;
        while self.player.progress >= 1.0 {
            self.player.progress -= 1.0;
            self.player.cell = step(self.player.cell, self.player.dir);
            self.eat();
            if open(self.player.cell, self.want) {
                self.player.dir = self.want;
            } else if !open(self.player.cell, self.player.dir) {
                self.player.dir = STILL;
                self.player.progress = 0.0;
            }
        }
    }

    fn eat(&mut self) {
        let (x, y) = self.player.cell;
        let dot = std::mem::replace(&mut self.dots[y as usize][x as usize], b' ');
        match dot {
            b'.' => self.score += 10,
            b'o' => {
                self.score += 50;
                self.streak = 0;
                self.fright = (FRIGHT_TIME - 0.5 * self.level as f32).max(2.0);
                for ghost in &mut self.ghosts {
                    ghost.frightened = true;
                }
            }
            _ => {}
        }
    }

    /// Where a ghost is heading. Each has its own habits.
    fn target(&self, i: usize) -> Cell {
        const CORNERS: [Cell; 4] = [(17, 1), (1, 1), (17, 19), (1, 19)];
        let ghost = self.ghosts[i].mover.cell;
        if in_house(ghost) {
            return EXIT;
        }
        if self.clock % (SCATTER_TIME + CHASE_TIME) < SCATTER_TIME {
            return CORNERS[i];
        }
        let (cell, dir) = (self.player.cell, self.player.dir);
        match i {
            // Follows the player.
            0 => cell,
            // Tries to cut the player off.
            1 => (cell.0 + 4 * dir.0, cell.1 + 4 * dir.1),
            // Wanders.
            2 => (gen_range(0, COLS), gen_range(0, ROWS)),
            // Chases, but backs off when close.
            _ if distance2(ghost, cell) > 36 => cell,
            _ => CORNERS[i],
        }
    }

    fn choose_dir(&self, i: usize) -> Cell {
        let Mover { cell, dir, .. } = self.ghosts[i].mover;
        let leaving = in_house(cell);
        let back = (-dir.0, -dir.1);
        let options: Vec<Cell> = DIRS
            .into_iter()
            .filter(|&d| match tile(step(cell, d)) {
                b'#' => false,
                b'-' => leaving,
                _ => true,
            })
            .collect();
        // Ghosts only turn back at dead ends.
        let forward: Vec<Cell> = options.iter().copied().filter(|&d| d != back).collect();
        let options = if forward.is_empty() { options } else { forward };
        if self.ghosts[i].frightened && !leaving {
            return options[gen_range(0, options.len())];
        }
        let target = self.target(i);
        options
            .into_iter()
            .min_by_key(|&d| distance2(step(cell, d), target))
            .unwrap_or(STILL)
    }

    fn move_ghosts(&mut self, dt: f32) {
        let base = (5.6 + 0.35 * self.level as f32).min(8.3);
        for i in 0..self.ghosts.len() {
            if self.ghosts[i].wait > 0.0 {
                self.ghosts[i].wait -= dt;
                continue;
            }
            if self.ghosts[i].mover.dir == STILL {
                self.ghosts[i].mover.dir = self.choose_dir(i);
            }
            let slow = if self.ghosts[i].frightened { 0.6 } else { 1.0 };
            self.ghosts[i].mover.progress += base * slow * dt;
            while self.ghosts[i].mover.progress >= 1.0 {
                let mover = &mut self.ghosts[i].mover;
                mover.progress -= 1.0;
                mover.cell = step(mover.cell, mover.dir);
                self.ghosts[i].mover.dir = self.choose_dir(i);
            }
        }
    }

    fn meet_ghosts(&mut self) {
        let player = self.player.pos();
        for ghost in &mut self.ghosts {
            if ghost.mover.pos().distance(player) > 0.65 {
                continue;
            }
            if ghost.frightened {
                self.score += 200 << self.streak.min(3);
                self.streak += 1;
                *ghost = Ghost {
                    mover: Mover::new(HOUSE),
                    wait: 2.0,
                    frightened: false,
                };
            } else {
                self.lives -= 1;
                if self.lives > 0 {
                    self.reset_positions();
                }
                return;
            }
        }
    }
}

fn distance2(a: Cell, b: Cell) -> i32 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}

fn to_screen(pos: Vec2) -> Vec2 {
    vec2(LEFT, MAZE_TOP) + (pos + 0.5) * TILE
}

impl Game for Muncher {
    fn update(&mut self, input: &Input, dt: f32) {
        for (pressed, dir) in [
            (input.left_pressed, (-1, 0)),
            (input.right_pressed, (1, 0)),
            (input.up_pressed, (0, -1)),
            (input.down_pressed, (0, 1)),
        ] {
            if pressed {
                self.want = dir;
            }
        }
        if self.ready > 0.0 {
            self.ready -= dt;
            return;
        }
        self.clock += dt;
        if self.fright > 0.0 {
            self.fright -= dt;
            if self.fright <= 0.0 {
                for ghost in &mut self.ghosts {
                    ghost.frightened = false;
                }
            }
        }
        // Checked after each move so they can't swap places unnoticed.
        self.move_player(dt);
        self.meet_ghosts();
        if self.lives == 0 || self.ready > 0.0 {
            return;
        }
        self.move_ghosts(dt);
        self.meet_ghosts();
        if self.dots.iter().flatten().all(|&d| d == b' ') {
            self.level += 1;
            self.dots = full_dots();
            self.reset_positions();
        }
    }

    fn draw(&self) {
        let wall = Color::new(0.25, 0.36, 0.80, 1.0);
        let is_wall = |x: i32, y: i32| {
            (0..COLS).contains(&x) && (0..ROWS).contains(&y) && tile((x, y)) == b'#'
        };
        for y in 0..ROWS {
            for x in 0..COLS {
                let c = to_screen(vec2(x as f32, y as f32));
                if is_wall(x, y) {
                    // Walls are drawn as joined, rounded lines.
                    draw_circle(c.x, c.y, 5.0, wall);
                    if is_wall(x + 1, y) {
                        draw_rectangle(c.x, c.y - 5.0, TILE, 10.0, wall);
                    }
                    if is_wall(x, y + 1) {
                        draw_rectangle(c.x - 5.0, c.y, 10.0, TILE, wall);
                    }
                } else if tile((x, y)) == b'-' {
                    draw_rectangle(c.x - TILE / 2.0, c.y - 2.0, TILE, 4.0, ui::MUTED);
                }
                match self.dots[y as usize][x as usize] {
                    b'.' => draw_circle(c.x, c.y, 2.5, ui::TEXT),
                    b'o' => draw_circle(c.x, c.y, 7.0, ui::TEXT),
                    _ => {}
                }
            }
        }

        if self.lives > 0 {
            let c = to_screen(self.player.pos());
            draw_circle(c.x, c.y, 11.0, ui::ACCENT);
            let dir = match self.player.dir {
                STILL if self.want != STILL => self.want,
                STILL => (-1, 0),
                dir => dir,
            };
            let forward = vec2(dir.0 as f32, dir.1 as f32);
            // The mouth opens and closes while moving.
            let open = 2.0 + 7.0 * (1.0 - (2.0 * self.player.progress - 1.0).abs());
            let lips = c + forward * 12.0;
            let side = forward.perp() * open;
            draw_triangle(c - forward * 2.0, lips + side, lips - side, ui::BACKGROUND);
        }

        const COLORS: [Color; 4] = [
            Color::new(0.95, 0.30, 0.33, 1.0),
            Color::new(0.97, 0.60, 0.80, 1.0),
            Color::new(0.35, 0.85, 0.90, 1.0),
            Color::new(0.97, 0.62, 0.28, 1.0),
        ];
        for (ghost, color) in self.ghosts.iter().zip(COLORS) {
            let c = to_screen(ghost.mover.pos());
            // Flashes when the power dot is about to wear off.
            let flash = self.fright < 2.0 && (self.fright * 6.0) as i32 % 2 == 0;
            let color = match ghost.frightened {
                true if flash => ui::TEXT,
                true => Color::new(0.30, 0.40, 0.95, 1.0),
                false => color,
            };
            draw_circle(c.x, c.y - 1.0, 10.5, color);
            draw_rectangle(c.x - 10.5, c.y - 1.0, 21.0, 9.0, color);
            for dx in [-7.0, 0.0, 7.0] {
                draw_circle(c.x + dx, c.y + 8.0, 3.5, color);
            }
            let look = vec2(ghost.mover.dir.0 as f32, ghost.mover.dir.1 as f32) * 1.5;
            for dx in [-4.0, 4.0] {
                draw_circle(c.x + dx, c.y - 2.0, 3.2, WHITE);
                draw_circle(c.x + dx + look.x, c.y - 2.0 + look.y, 1.7, BLACK);
            }
        }
        if self.ready > 0.0 {
            let c = to_screen(vec2(9.0, 11.0));
            ui::text_centered("READY!", c.x, c.y + 7.0, 26.0, ui::ACCENT);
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

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn every_dot_can_be_reached() {
        let mut dots = full_dots();
        let mut seen = vec![START];
        let mut i = 0;
        while i < seen.len() {
            let cell = seen[i];
            dots[cell.1 as usize][cell.0 as usize] = b' ';
            for dir in DIRS {
                let next = step(cell, dir);
                if !matches!(tile(next), b'#' | b'-') && !seen.contains(&next) {
                    seen.push(next);
                }
            }
            i += 1;
        }
        assert!(dots.iter().flatten().all(|&d| d == b' '));
    }

    #[test]
    fn ghosts_leave_the_house_and_stay_out_of_walls() {
        let mut g = Muncher::new();
        for frame in 0..60 * 60 {
            g.move_ghosts(DT);
            g.clock += DT;
            for ghost in &g.ghosts {
                assert_ne!(tile(ghost.mover.cell), b'#');
                if frame > 60 * 12 {
                    assert!(!in_house(ghost.mover.cell));
                }
            }
        }
    }

    #[test]
    fn random_play_never_enters_walls_and_ends() {
        let mut g = Muncher::new();
        for _ in 0..60 * 600 {
            if g.status() != Status::Playing {
                break;
            }
            g.want = DIRS[gen_range(0, 4)];
            g.update(&Input::default(), DT);
            assert!(!matches!(tile(g.player.cell), b'#' | b'-'));
        }
        assert_eq!(g.status(), Status::Lost);
        assert!(g.score > 0);
    }

    #[test]
    fn power_dot_lets_the_player_eat_ghosts() {
        let mut g = Muncher::new();
        g.player.cell = (1, 2);
        g.eat();
        g.ghosts[0].mover = g.player;
        g.meet_ghosts();
        assert_eq!((g.score, g.lives), (250, 3));
        assert_eq!(g.ghosts[0].mover.cell, HOUSE);
        g.ghosts[0].mover = g.player;
        g.meet_ghosts();
        assert_eq!(g.lives, 2);
    }

    #[test]
    fn clearing_the_maze_starts_the_next_level() {
        let mut g = Muncher::new();
        g.ready = 0.0;
        g.dots = [[b' '; COLS as usize]; ROWS as usize];
        g.update(&Input::default(), DT);
        assert_eq!(g.level, 2);
        assert!(g.dots == full_dots());
    }
}
