use macroquad::prelude::*;

use crate::{Game, Input, Status, ui};

const TILE: f32 = 58.0;
/// How long a solved level stays on screen.
const SOLVED_TIME: f32 = 0.9;
const LEVEL_POINTS: u32 = 100;

struct Level {
    /// Fewest moves that solve the level.
    par: u32,
    /// `#` wall, `$` crate, `.` target, `@` player, `+` player on a target.
    map: &'static [&'static str],
}

const LEVELS: [Level; 9] = [
    Level {
        par: 3,
        map: &[
            "#######",
            "#     #",
            "#.$@$.#",
            "#     #",
            "#######",
        ],
    },
    Level {
        par: 43,
        map: &[
            "#######",
            "# #@ .#",
            "# #   #",
            "#  $  #",
            "#  $. #",
            "#######",
        ],
    },
    Level {
        par: 48,
        map: &[
            "########",
            "# . .  #",
            "# $   @#",
            "## $####",
            "#    ###",
            "########",
        ],
    },
    Level {
        par: 35,
        map: &[
            "########",
            "#  #  .#",
            "#   $ ##",
            "#  $   #",
            "##$#.  #",
            "#@ # #.#",
            "########",
        ],
    },
    Level {
        par: 62,
        map: &[
            "########",
            "##@ # .#",
            "# #   .#",
            "# # #  #",
            "#  $ $ #",
            "#     ##",
            "########",
        ],
    },
    Level {
        par: 38,
        map: &[
            "#########",
            "##### @##",
            "#####$$ #",
            "#### .  #",
            "###   $ #",
            "# #.$  ##",
            "# . . ###",
            "#########",
        ],
    },
    Level {
        par: 47,
        map: &[
            "#########",
            "#   #  .#",
            "## ## .##",
            "#   $ $@#",
            "#    $ ##",
            "##  ## ##",
            "######. #",
            "#########",
        ],
    },
    Level {
        par: 55,
        map: &[
            "#########",
            "##   @ .#",
            "#.# $   #",
            "#       #",
            "# $$##  #",
            "###  .  #",
            "#########",
        ],
    },
    Level {
        par: 35,
        map: &[
            "##########",
            "##  . ####",
            "#  # $.###",
            "# ## $ ###",
            "# #+$ $ ##",
            "#   #.   #",
            "#  ##### #",
            "##########",
        ],
    },
];

type Cell = (usize, usize);

/// Everything that changes when the player moves.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    player: Cell,
    crates: Vec<Cell>,
}

impl State {
    fn new(level: &Level) -> Self {
        let mut state = Self {
            player: (0, 0),
            crates: Vec::new(),
        };
        for (y, row) in level.map.iter().enumerate() {
            for (x, tile) in row.bytes().enumerate() {
                match tile {
                    b'@' | b'+' => state.player = (x, y),
                    b'$' => state.crates.push((x, y)),
                    _ => {}
                }
            }
        }
        state
    }

    /// The state after a step, or `None` if a wall or crate is in the way.
    fn step(&self, level: &Level, (dx, dy): (isize, isize)) -> Option<Self> {
        // Levels are walled in, so a neighbor of a floor cell always exists.
        let ahead = |(x, y): Cell| (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
        let to = ahead(self.player);
        if tile(level, to) == b'#' {
            return None;
        }
        let mut next = self.clone();
        next.player = to;
        if let Some(i) = self.crates.iter().position(|&c| c == to) {
            let beyond = ahead(to);
            if tile(level, beyond) == b'#' || self.crates.contains(&beyond) {
                return None;
            }
            next.crates[i] = beyond;
        }
        Some(next)
    }

    fn on_target(&self, level: &Level) -> usize {
        self.crates
            .iter()
            .filter(|&&c| is_target(level, c))
            .count()
    }

    fn is_solved(&self, level: &Level) -> bool {
        self.on_target(level) == self.crates.len()
    }
}

fn tile(level: &Level, (x, y): Cell) -> u8 {
    level.map[y].as_bytes()[x]
}

fn is_target(level: &Level, cell: Cell) -> bool {
    matches!(tile(level, cell), b'.' | b'+')
}

pub struct Crates {
    level: usize,
    state: State,
    /// Earlier states of this level, for undo. One per move made.
    history: Vec<State>,
    facing: (isize, isize),
    /// Time left showing a solved level.
    solved: f32,
    score: u32,
    status: Status,
}

impl Default for Crates {
    fn default() -> Self {
        Self::new()
    }
}

impl Crates {
    pub fn new() -> Self {
        Self {
            level: 0,
            state: State::new(&LEVELS[0]),
            history: Vec::new(),
            facing: (0, 1),
            solved: 0.0,
            score: 0,
            status: Status::Playing,
        }
    }

    fn walk(&mut self, dir: (isize, isize)) {
        let level = &LEVELS[self.level];
        self.facing = dir;
        let Some(next) = self.state.step(level, dir) else {
            return;
        };
        self.history.push(std::mem::replace(&mut self.state, next));
        if self.state.is_solved(level) {
            // Up to double points for matching the shortest solution.
            let extra = self.history.len() as u32 - level.par;
            self.score += LEVEL_POINTS + LEVEL_POINTS.saturating_sub(extra);
            self.solved = SOLVED_TIME;
        }
    }

    fn next_level(&mut self) {
        if self.level + 1 == LEVELS.len() {
            self.status = Status::Won;
            return;
        }
        self.level += 1;
        self.state = State::new(&LEVELS[self.level]);
        self.history.clear();
        self.facing = (0, 1);
    }
}

fn draw_crate(x: f32, y: f32, done: bool) {
    let (body, edge) = if done {
        (Color::new(0.36, 0.72, 0.42, 1.0), Color::new(0.23, 0.50, 0.29, 1.0))
    } else {
        (Color::new(0.80, 0.56, 0.30, 1.0), Color::new(0.55, 0.36, 0.17, 1.0))
    };
    let (x, y, size) = (x + 5.0, y + 5.0, TILE - 10.0);
    draw_rectangle(x, y, size, size, body);
    draw_line(x, y, x + size, y + size, 5.0, edge);
    draw_line(x + size, y, x, y + size, 5.0, edge);
    draw_rectangle_lines(x, y, size, size, 10.0, edge);
}

impl Game for Crates {
    fn update(&mut self, input: &Input, dt: f32) {
        if self.solved > 0.0 {
            self.solved -= dt;
            if self.solved <= 0.0 {
                self.next_level();
            }
            return;
        }
        if input.flag_pressed {
            self.state = State::new(&LEVELS[self.level]);
            self.history.clear();
        } else if input.fire_pressed {
            if let Some(previous) = self.history.pop() {
                self.state = previous;
            }
        } else if input.left_pressed {
            self.walk((-1, 0));
        } else if input.right_pressed {
            self.walk((1, 0));
        } else if input.up_pressed {
            self.walk((0, -1));
        } else if input.down_pressed {
            self.walk((0, 1));
        }
    }

    fn draw(&self) {
        let level = &LEVELS[self.level];
        let (cols, rows) = (level.map[0].len(), level.map.len());
        let left = (ui::WIDTH - cols as f32 * TILE) / 2.0;
        let top = ui::TOP + (ui::HEIGHT - ui::TOP - rows as f32 * TILE) / 2.0;
        let corner = |(x, y): Cell| (left + x as f32 * TILE, top + y as f32 * TILE);

        for y in 0..rows {
            for x in 0..cols {
                let (px, py) = corner((x, y));
                if tile(level, (x, y)) == b'#' {
                    draw_rectangle(px, py, TILE, TILE, ui::LINE);
                    let face = Color::new(0.27, 0.32, 0.47, 1.0);
                    draw_rectangle(px + 2.0, py + 2.0, TILE - 4.0, TILE - 10.0, face);
                } else {
                    draw_rectangle(px, py, TILE, TILE, ui::PANEL);
                }
                if is_target(level, (x, y)) {
                    let (cx, cy) = (px + TILE / 2.0, py + TILE / 2.0);
                    draw_circle(cx, cy, 11.0, ui::ACCENT);
                    draw_circle(cx, cy, 6.0, ui::PANEL);
                }
            }
        }
        for &c in &self.state.crates {
            let (px, py) = corner(c);
            draw_crate(px, py, is_target(level, c));
        }

        let (px, py) = corner(self.state.player);
        let (cx, cy) = (px + TILE / 2.0, py + TILE / 2.0);
        draw_circle(cx, cy, 20.0, Color::new(0.35, 0.70, 0.98, 1.0));
        let (dx, dy) = (self.facing.0 as f32, self.facing.1 as f32);
        for side in [-1.0, 1.0] {
            let ex = cx + dx * 9.0 + dy * side * 7.0;
            let ey = cy + dy * 9.0 + dx * side * 7.0;
            draw_circle(ex, ey, 5.0, WHITE);
            draw_circle(ex + dx * 1.5, ey + dy * 1.5, 2.5, BLACK);
        }
        if self.solved > 0.0 {
            let y = top - 12.0;
            ui::text_centered("Solved!", ui::WIDTH / 2.0, y, 32.0, ui::ACCENT);
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        let par = LEVELS[self.level].par;
        let moves = self.history.len();
        format!("Level {}/{}   Moves {moves}   Par {par}", self.level + 1, LEVELS.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    const DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

    /// Finds a shortest solution by trying every state in order of distance.
    fn solve(level: &Level) -> Option<Vec<(isize, isize)>> {
        // The order of the crates doesn't matter, so sort it for `seen`.
        let key = |s: &State| {
            let mut s = s.clone();
            s.crates.sort();
            s
        };
        let start = State::new(level);
        let mut seen = HashSet::from([key(&start)]);
        // Each entry is a state, the entry it came from, and the step taken.
        let mut found = vec![(start, 0, (0, 0))];
        let mut queue = VecDeque::from([0]);
        while let Some(i) = queue.pop_front() {
            if found[i].0.is_solved(level) {
                let (mut path, mut at) = (Vec::new(), i);
                while at != 0 {
                    path.push(found[at].2);
                    at = found[at].1;
                }
                path.reverse();
                return Some(path);
            }
            for dir in DIRS {
                if let Some(next) = found[i].0.step(level, dir)
                    && seen.insert(key(&next))
                {
                    queue.push_back(found.len());
                    found.push((next, i, dir));
                }
            }
        }
        None
    }

    #[test]
    fn every_level_is_walled_in_and_has_a_target_per_crate() {
        for level in &LEVELS {
            let (w, h) = (level.map[0].len(), level.map.len());
            for (y, row) in level.map.iter().enumerate() {
                assert_eq!(row.len(), w);
                for (x, t) in row.bytes().enumerate() {
                    let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                    assert!(!edge || t == b'#');
                }
            }
            let count = |tiles: &[u8]| {
                let all = level.map.iter().flat_map(|r| r.bytes());
                all.filter(|t| tiles.contains(t)).count()
            };
            assert_eq!(count(b"$"), count(b".+"));
            assert_eq!(count(b"@+"), 1);
        }
    }

    #[test]
    fn best_play_matches_par_on_every_level_and_wins() {
        let mut g = Crates::new();
        for (i, level) in LEVELS.iter().enumerate() {
            let path = solve(level).expect("level can be solved");
            assert_eq!(path.len() as u32, level.par, "par of level {}", i + 1);
            for dir in path {
                g.walk(dir);
            }
            assert_eq!(g.score, (i as u32 + 1) * 2 * LEVEL_POINTS);
            g.update(&Input::default(), SOLVED_TIME + 0.1);
        }
        assert_eq!(g.status, Status::Won);
    }

    #[test]
    fn crates_stop_at_walls_and_undo_restores_them() {
        let mut g = Crates::new();
        g.walk((-1, 0));
        let pushed = g.state.clone();
        assert!(pushed.crates.contains(&(1, 2)));
        // The crate is against the wall now.
        g.walk((-1, 0));
        assert_eq!(g.state, pushed);
        assert_eq!(g.history.len(), 1);

        let undo = Input {
            fire_pressed: true,
            ..Default::default()
        };
        g.update(&undo, 0.0);
        g.update(&undo, 0.0);
        assert_eq!(g.state, State::new(&LEVELS[0]));
    }
}
