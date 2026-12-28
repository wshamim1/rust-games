use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, HandStyle, Input, Status, ui};

const N: usize = 8;
const KINDS: u8 = 6;
const TILE: f32 = 64.0;
const SIZE: f32 = N as f32 * TILE;
const LEFT: f32 = (ui::WIDTH - SIZE) / 2.0;
const BOARD_TOP: f32 = ui::TOP + (ui::HEIGHT - ui::TOP - SIZE) / 2.0;

const MOVES: u32 = 30;
const GEM_POINTS: u32 = 10;
const SWAP_TIME: f32 = 0.18;
const CLEAR_TIME: f32 = 0.25;
/// In squares per second, per second.
const FALL_SPEEDUP: f32 = 45.0;
/// How long the player can think before a move is shown.
const HINT_TIME: f32 = 8.0;

const COLORS: [Color; KINDS as usize] = [
    Color::new(0.94, 0.30, 0.34, 1.0),
    Color::new(0.30, 0.66, 0.98, 1.0),
    Color::new(0.38, 0.82, 0.45, 1.0),
    Color::new(0.99, 0.80, 0.28, 1.0),
    Color::new(0.74, 0.46, 0.96, 1.0),
    Color::new(0.98, 0.56, 0.24, 1.0),
];

/// Row and column.
type Square = (usize, usize);

/// A gem's kind in each square, or `None` where one was just cleared.
type Board = [[Option<u8>; N]; N];

fn squares() -> impl Iterator<Item = Square> {
    (0..N).flat_map(|r| (0..N).map(move |c| (r, c)))
}

/// Lines of three or more equal gems.
fn find_runs(board: &Board) -> Vec<Vec<Square>> {
    let mut runs = Vec::new();
    for down in [false, true] {
        for line in 0..N {
            let square = |i: usize| if down { (i, line) } else { (line, i) };
            let gem = |i: usize| {
                let (r, c) = square(i);
                board[r][c]
            };
            let mut start = 0;
            for i in 1..=N {
                if i < N && gem(i) == gem(start) {
                    continue;
                }
                if i - start >= 3 && gem(start).is_some() {
                    runs.push((start..i).map(square).collect());
                }
                start = i;
            }
        }
    }
    runs
}

fn swapped(board: &Board, a: Square, b: Square) -> Board {
    let mut next = *board;
    next[a.0][a.1] = board[b.0][b.1];
    next[b.0][b.1] = board[a.0][a.1];
    next
}

fn are_neighbors(a: Square, b: Square) -> bool {
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1) == 1
}

/// A swap that makes a line, if there is one.
fn find_move(board: &Board) -> Option<(Square, Square)> {
    squares()
        .flat_map(|(r, c)| [((r, c), (r, c + 1)), ((r, c), (r + 1, c))])
        .filter(|&(_, (r, c))| r < N && c < N)
        .find(|&(a, b)| !find_runs(&swapped(board, a, b)).is_empty())
}

/// A full board without lines, but with at least one move.
fn deal() -> Board {
    loop {
        let mut board = [[None; N]; N];
        for (r, c) in squares() {
            // Leave out kinds that would finish a line.
            let line = |a: Option<u8>, b: Option<u8>| a.filter(|_| a == b);
            let left = (c >= 2).then(|| line(board[r][c - 1], board[r][c - 2]));
            let above = (r >= 2).then(|| line(board[r - 1][c], board[r - 2][c]));
            let banned = [left.flatten(), above.flatten()];
            let allowed: Vec<u8> = (0..KINDS).filter(|&k| !banned.contains(&Some(k))).collect();
            board[r][c] = Some(allowed[gen_range(0, allowed.len())]);
        }
        if find_move(&board).is_some() {
            return board;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Idle,
    /// Two gems change places. `back` when they made no line and return.
    Swapping {
        a: Square,
        b: Square,
        time: f32,
        back: bool,
    },
    Clearing {
        time: f32,
    },
    Falling {
        speed: f32,
    },
}

struct Note {
    text: String,
    pos: Vec2,
    age: f32,
}

pub struct MatchThree {
    board: Board,
    /// Gems being cleared.
    clearing: [[bool; N]; N],
    /// How many squares each gem still has to fall.
    height: [[f32; N]; N],
    phase: Phase,
    cursor: Square,
    selected: Option<Square>,
    /// Where the mouse went down, until it has moved a gem.
    drag: Option<Vec2>,
    /// Lines cleared one after another by the same move.
    chain: u32,
    moves: u32,
    idle: f32,
    hint: Option<(Square, Square)>,
    notes: Vec<Note>,
    score: u32,
    status: Status,
}

impl Default for MatchThree {
    fn default() -> Self {
        Self::new()
    }
}

fn square_at(point: Vec2) -> Option<Square> {
    let c = ((point.x - LEFT) / TILE).floor();
    let r = ((point.y - BOARD_TOP) / TILE).floor();
    let inside = (0.0..N as f32).contains(&c) && (0.0..N as f32).contains(&r);
    inside.then_some((r as usize, c as usize))
}

fn center((r, c): Square) -> Vec2 {
    vec2(
        LEFT + (c as f32 + 0.5) * TILE,
        BOARD_TOP + (r as f32 + 0.5) * TILE,
    )
}

/// The square one step from `(r, c)`, if it is on the board.
fn step((r, c): Square, (dr, dc): (isize, isize)) -> Option<Square> {
    let r = r.checked_add_signed(dr).filter(|&r| r < N)?;
    let c = c.checked_add_signed(dc).filter(|&c| c < N)?;
    Some((r, c))
}

impl MatchThree {
    pub fn new() -> Self {
        let mut game = Self {
            board: deal(),
            clearing: [[false; N]; N],
            height: [[0.0; N]; N],
            phase: Phase::Idle,
            cursor: (N / 2, N / 2),
            selected: None,
            drag: None,
            chain: 0,
            moves: MOVES,
            idle: 0.0,
            hint: None,
            notes: Vec::new(),
            score: 0,
            status: Status::Playing,
        };
        game.drop_in();
        game
    }

    /// Lets the whole board fall in from above.
    fn drop_in(&mut self) {
        for (r, c) in squares() {
            self.height[r][c] = N as f32 + (N - r) as f32 * 0.3;
        }
        self.phase = Phase::Falling { speed: 0.0 };
    }

    fn note(&mut self, text: impl Into<String>, pos: Vec2) {
        self.notes.push(Note {
            text: text.into(),
            pos,
            age: 0.0,
        });
    }

    fn swap(&mut self, a: Square, b: Square) {
        self.selected = None;
        self.drag = None;
        self.cursor = b;
        self.board = swapped(&self.board, a, b);
        self.phase = Phase::Swapping {
            a,
            b,
            time: 0.0,
            back: false,
        };
    }

    fn select(&mut self, square: Square) {
        self.cursor = square;
        match self.selected {
            Some(old) if old == square => self.selected = None,
            Some(old) if are_neighbors(old, square) => self.swap(old, square),
            _ => self.selected = Some(square),
        }
    }

    fn choose(&mut self, input: &Input) {
        for (pressed, dir) in [
            (input.left_pressed, (0, -1)),
            (input.right_pressed, (0, 1)),
            (input.up_pressed, (-1, 0)),
            (input.down_pressed, (1, 0)),
        ] {
            let Some(next) = step(self.cursor, dir).filter(|_| pressed) else {
                continue;
            };
            if self.selected == Some(self.cursor) {
                self.swap(self.cursor, next);
                return;
            }
            self.cursor = next;
        }
        if input.fire_pressed {
            self.select(self.cursor);
            return;
        }
        if input.click
            && let Some(square) = square_at(input.mouse)
        {
            self.drag = Some(input.mouse);
            self.select(square);
            return;
        }

        // Dragging a gem swaps it with the neighbor on that side.
        if !input.mouse_down {
            self.drag = None;
        }
        let Some(from) = self.drag else {
            return;
        };
        let moved = input.mouse - from;
        if moved.abs().max_element() < TILE * 0.5 {
            return;
        }
        let dir = if moved.x.abs() > moved.y.abs() {
            (0, moved.x.signum() as isize)
        } else {
            (moved.y.signum() as isize, 0)
        };
        self.drag = None;
        if let Some(square) = square_at(from)
            && let Some(next) = step(square, dir)
        {
            self.swap(square, next);
        }
    }

    /// Starts clearing the lines on the board. Returns whether there are any.
    fn clear_lines(&mut self) -> bool {
        let runs = find_runs(&self.board);
        if runs.is_empty() {
            return false;
        }
        self.chain += 1;
        let mut middle = Vec2::ZERO;
        let mut points = 0;
        for run in &runs {
            // Longer lines are worth more per gem.
            let length = run.len() as u32;
            points += GEM_POINTS * length * (length - 2);
            middle += center(run[run.len() / 2]) / runs.len() as f32;
            for &(r, c) in run {
                self.clearing[r][c] = true;
            }
        }
        points *= self.chain;
        self.score += points;
        let text = match self.chain {
            1 => format!("+{points}"),
            n => format!("Chain x{n} +{points}"),
        };
        self.note(text, middle);
        if runs.iter().any(|run| run.len() >= 5) {
            self.moves += 1;
            self.note("Extra move!", middle + vec2(0.0, 34.0));
        }
        self.phase = Phase::Clearing { time: 0.0 };
        true
    }

    /// Removes cleared gems; those above and new ones fall into their place.
    fn collapse(&mut self) {
        for c in 0..N {
            let kept: Vec<(usize, Option<u8>)> = (0..N)
                .rev()
                .filter(|&r| !self.clearing[r][c])
                .map(|r| (r, self.board[r][c]))
                .collect();
            let new = (N - kept.len()) as f32;
            for (i, r) in (0..N).rev().enumerate() {
                let (gem, height) = match kept.get(i) {
                    Some(&(from, gem)) => (gem, (r - from) as f32),
                    None => (Some(gen_range(0, KINDS as i32) as u8), new),
                };
                self.board[r][c] = gem;
                self.height[r][c] = height;
            }
        }
        self.clearing = [[false; N]; N];
        self.phase = Phase::Falling { speed: 0.0 };
    }

    /// Everything has landed and no lines are left.
    fn settle(&mut self) {
        self.phase = Phase::Idle;
        self.chain = 0;
        self.idle = 0.0;
        self.hint = None;
        if self.moves == 0 {
            // There is no opponent, so the end is like any other high score.
            self.status = Status::Lost;
        } else if find_move(&self.board).is_none() {
            self.board = deal();
            self.drop_in();
            let middle = vec2(ui::WIDTH / 2.0, ui::HEIGHT / 2.0);
            self.note("No moves left, new gems", middle);
        }
    }

    fn animate(&mut self, dt: f32) {
        match &mut self.phase {
            Phase::Idle => {}
            Phase::Swapping { a, b, time, back } => {
                *time += dt;
                if *time < SWAP_TIME {
                    return;
                }
                let (a, b, back) = (*a, *b, *back);
                if back {
                    self.phase = Phase::Idle;
                } else if self.clear_lines() {
                    self.moves -= 1;
                } else {
                    // Not a move: put them back, free of charge.
                    self.board = swapped(&self.board, a, b);
                    self.cursor = a;
                    self.phase = Phase::Swapping {
                        a,
                        b,
                        time: 0.0,
                        back: true,
                    };
                }
            }
            Phase::Clearing { time } => {
                *time += dt;
                if *time >= CLEAR_TIME {
                    self.collapse();
                }
            }
            Phase::Falling { speed } => {
                *speed += FALL_SPEEDUP * dt;
                let fall = *speed * dt;
                let mut landed = true;
                for height in self.height.iter_mut().flatten() {
                    *height = (*height - fall).max(0.0);
                    landed &= *height == 0.0;
                }
                if landed && !self.clear_lines() {
                    self.settle();
                }
            }
        }
    }
}

fn draw_gem(kind: u8, pos: Vec2, size: f32) {
    let color = COLORS[kind as usize];
    let dark = Color::new(color.r * 0.6, color.g * 0.6, color.b * 0.6, 1.0);
    let Vec2 { x, y } = pos;
    // Each kind has its own shape, so color isn't needed to tell them apart.
    let shape = |r: f32, color: Color| match kind {
        0 => draw_circle(x, y, r * 0.92, color),
        1 => draw_poly(x, y, 4, r * 1.12, 45.0, color),
        2 => draw_poly(x, y, 6, r, 30.0, color),
        3 => draw_poly(x, y, 3, r * 1.2, -90.0, color),
        4 => draw_poly(x, y, 4, r * 1.08, 0.0, color),
        _ => {
            for turn in [90.0, -90.0] {
                draw_poly(x, y, 3, r * 1.12, turn, color);
            }
        }
    };
    shape(size, dark);
    shape(size * 0.84, color);
    let shine = Color::new(1.0, 1.0, 1.0, 0.35);
    draw_circle(x - size * 0.2, y - size * 0.22, size * 0.17, shine);
}

impl Game for MatchThree {
    fn update(&mut self, input: &Input, dt: f32) {
        for note in &mut self.notes {
            note.age += dt;
        }
        self.notes.retain(|n| n.age < 1.2);
        if self.phase == Phase::Idle {
            self.idle += dt;
            if self.idle > HINT_TIME && self.hint.is_none() {
                self.hint = find_move(&self.board);
            }
            self.choose(input);
        } else {
            self.animate(dt);
        }
    }

    fn draw(&self) {
        draw_rectangle(LEFT - 6.0, BOARD_TOP - 6.0, SIZE + 12.0, SIZE + 12.0, ui::LINE);
        for (r, c) in squares() {
            let (x, y) = (LEFT + c as f32 * TILE, BOARD_TOP + r as f32 * TILE);
            let shade = if (r + c) % 2 == 0 { 0.0 } else { 0.025 };
            let color = Color::new(0.09 + shade, 0.10 + shade, 0.16 + shade, 1.0);
            draw_rectangle(x, y, TILE, TILE, color);
        }
        for (r, c) in squares() {
            let Some(kind) = self.board[r][c] else {
                continue;
            };
            let mut pos = center((r, c)) - vec2(0.0, self.height[r][c] * TILE);
            let mut size = 25.0;
            match self.phase {
                Phase::Swapping { a, b, time, .. } if (r, c) == a || (r, c) == b => {
                    let other = center(if (r, c) == a { b } else { a });
                    pos = other.lerp(pos, (time / SWAP_TIME).clamp(0.0, 1.0));
                }
                Phase::Clearing { time } if self.clearing[r][c] => {
                    let t = (time / CLEAR_TIME).clamp(0.0, 1.0);
                    // Swell a little, then vanish.
                    size *= if t < 0.3 { 1.0 + t * 0.7 } else { (1.0 - t) / 0.7 * 1.2 };
                }
                Phase::Idle if self.selected == Some((r, c)) => size *= 1.15,
                Phase::Idle => {
                    if let Some((a, b)) = self.hint
                        && ((r, c) == a || (r, c) == b)
                    {
                        size *= 1.0 + 0.12 * (self.idle * 6.0).sin();
                    }
                }
                _ => {}
            }
            if pos.y > BOARD_TOP {
                draw_gem(kind, pos, size);
            }
        }
        let (r, c) = self.cursor;
        let (x, y) = (LEFT + c as f32 * TILE, BOARD_TOP + r as f32 * TILE);
        let color = if self.selected.is_some() { WHITE } else { ui::ACCENT };
        draw_rectangle_lines(x, y, TILE, TILE, 6.0, color);

        let cx = LEFT / 2.0 - 3.0;
        ui::text_centered("Moves", cx, 250.0, 24.0, ui::MUTED);
        let color = if self.moves <= 5 { COLORS[0] } else { ui::TEXT };
        ui::text_centered(&self.moves.to_string(), cx, 300.0, 56.0, color);
        for n in &self.notes {
            let half = ui::text_width(&n.text, 34.0) / 2.0;
            let x = n.pos.x.clamp(half + 8.0, ui::WIDTH - half - 8.0);
            let y = n.pos.y + 10.0 - 36.0 * n.age;
            let dark = Color::new(0.0, 0.0, 0.0, 0.8);
            for (dx, dy) in [(2.0, 2.0), (-2.0, 2.0), (2.0, -2.0), (-2.0, -2.0)] {
                ui::text_centered(&n.text, x + dx, y + dy, 34.0, dark);
            }
            ui::text_centered(&n.text, x, y, 34.0, WHITE);
        }
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn status(&self) -> Status {
        self.status
    }

    fn info(&self) -> String {
        match self.chain {
            0 | 1 => format!("Moves {}", self.moves),
            n => format!("Chain x{n}"),
        }
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Pointer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A board without any lines or moves, to put gems on.
    fn dull() -> Board {
        std::array::from_fn(|r| std::array::from_fn(|c| Some(((c + 2 * r) % 6) as u8)))
    }

    fn with(mut board: Board, gems: &[(Square, u8)]) -> Board {
        for &((r, c), kind) in gems {
            board[r][c] = Some(kind);
        }
        board
    }

    fn settle(g: &mut MatchThree) {
        for _ in 0..60 * 60 {
            if g.phase == Phase::Idle {
                return;
            }
            g.update(&Input::default(), DT);
        }
        panic!("never settled");
    }

    fn ready(board: Board) -> MatchThree {
        let mut g = MatchThree::new();
        settle(&mut g);
        g.board = board;
        g
    }

    #[test]
    fn new_boards_have_moves_but_no_lines() {
        for _ in 0..200 {
            let board = deal();
            assert!(find_runs(&board).is_empty());
            assert!(find_move(&board).is_some());
        }
    }

    #[test]
    fn lines_are_found_in_both_directions() {
        assert!(find_runs(&dull()).is_empty());
        assert!(find_move(&dull()).is_none());
        let row = with(dull(), &[((7, 4), 0), ((7, 5), 0), ((7, 6), 0), ((7, 7), 0)]);
        assert!(find_runs(&row).contains(&vec![(7, 4), (7, 5), (7, 6), (7, 7)]));
        let column = with(dull(), &[((0, 0), 5), ((1, 0), 5), ((2, 0), 5)]);
        assert_eq!(find_runs(&column), [[(0, 0), (1, 0), (2, 0)]]);
    }

    /// One swap of (0, 2) and (1, 2) makes a line of three in the top row.
    fn one_move() -> Board {
        let board = with(dull(), &[((0, 0), 5), ((0, 1), 5), ((1, 2), 5)]);
        assert!(find_runs(&board).is_empty());
        board
    }

    #[test]
    fn a_good_swap_costs_a_move_and_scores() {
        let mut g = ready(one_move());
        g.swap((0, 2), (1, 2));
        settle(&mut g);
        assert_eq!(g.moves, MOVES - 1);
        assert!(g.score >= 30);
        assert!(g.board.iter().flatten().all(Option::is_some));
        assert!(find_runs(&g.board).is_empty());
    }

    #[test]
    fn a_useless_swap_is_undone_for_free() {
        let mut g = ready(one_move());
        g.swap((5, 5), (5, 6));
        settle(&mut g);
        assert_eq!((g.moves, g.score), (MOVES, 0));
        assert_eq!(g.board, one_move());
    }

    #[test]
    fn gems_fall_straight_down() {
        let mut g = ready(dull());
        for r in 5..8 {
            g.clearing[r][3] = true;
        }
        let before = g.board;
        g.collapse();
        for r in 0..5 {
            assert_eq!(g.board[r + 3][3], before[r][3]);
            assert_eq!(g.height[r + 3][3], 3.0);
        }
        assert_eq!(g.board[7][2], before[7][2]);
        assert_eq!(g.height[7][2], 0.0);
    }

    #[test]
    fn keys_clicks_and_drags_all_swap() {
        let swapping = |g: &MatchThree| matches!(g.phase, Phase::Swapping { .. });
        let mouse = |square, click, mouse_down| Input {
            mouse: center(square),
            click,
            mouse_down,
            ..Default::default()
        };

        let mut g = ready(one_move());
        g.cursor = (0, 2);
        let space = Input {
            fire_pressed: true,
            ..Default::default()
        };
        let down = Input {
            down_pressed: true,
            ..Default::default()
        };
        g.update(&space, DT);
        g.update(&down, DT);
        assert!(swapping(&g));

        let mut g = ready(one_move());
        g.update(&mouse((0, 2), true, true), DT);
        g.update(&mouse((0, 2), false, false), DT);
        assert!(!swapping(&g));
        g.update(&mouse((1, 2), true, true), DT);
        assert!(swapping(&g));

        let mut g = ready(one_move());
        g.update(&mouse((0, 2), true, true), DT);
        g.update(&mouse((1, 2), false, true), DT);
        assert!(swapping(&g));
    }

    #[test]
    fn a_board_without_moves_is_replaced() {
        let mut g = ready(dull());
        g.settle();
        settle(&mut g);
        assert!(find_move(&g.board).is_some());
        assert_eq!(g.moves, MOVES);
    }

    #[test]
    fn the_game_ends_when_the_moves_run_out() {
        let mut g = MatchThree::new();
        let mut swaps = 0;
        while g.status == Status::Playing {
            settle(&mut g);
            if g.status == Status::Playing {
                let (a, b) = find_move(&g.board).unwrap();
                g.swap(a, b);
                swaps += 1;
                assert!(swaps < 200);
            }
        }
        assert!(swaps >= MOVES && g.score >= 30 * MOVES);
        println!("{swaps} swaps, score {}", g.score);
    }
}
