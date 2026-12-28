use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, HandStyle, Input, Status, ui};

const COLS: usize = 7;
const ROWS: usize = 6;
const TILE: f32 = 78.0;
const LEFT: f32 = (ui::WIDTH - COLS as f32 * TILE) / 2.0;
const BOARD_TOP: f32 = ui::HEIGHT - 14.0 - ROWS as f32 * TILE;

/// How many moves ahead the computer looks.
const DEPTH: u32 = 5;
const WIN_VALUE: i32 = 100_000;
const THINK_TIME: f32 = 0.5;
/// How long the finished board stays visible before the result appears.
const END_DELAY: f32 = 1.6;
const FALL_SPEED: f32 = 1500.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Disc {
    Player,
    Cpu,
}

impl Disc {
    fn other(self) -> Disc {
        match self {
            Disc::Player => Disc::Cpu,
            Disc::Cpu => Disc::Player,
        }
    }

    fn color(self) -> Color {
        match self {
            Disc::Player => ui::ACCENT,
            Disc::Cpu => Color::new(0.94, 0.35, 0.40, 1.0),
        }
    }
}

type Line = [(usize, usize); 4];

/// Row 0 is the top.
#[derive(Clone, Copy)]
struct Board([[Option<Disc>; COLS]; ROWS]);

/// Every straight run of four cells, as (row, column).
fn lines() -> impl Iterator<Item = Line> {
    (0..ROWS as i32)
        .flat_map(|r| (0..COLS as i32).map(move |c| (r, c)))
        .flat_map(|(r, c)| [(0, 1), (1, 0), (1, 1), (1, -1)].map(|(dr, dc)| (r, c, dr, dc)))
        .filter(|&(r, c, dr, dc)| {
            r + 3 * dr < ROWS as i32 && (0..COLS as i32).contains(&(c + 3 * dc))
        })
        .map(|(r, c, dr, dc)| {
            [0, 1, 2, 3].map(|i| ((r + i * dr) as usize, (c + i * dc) as usize))
        })
}

impl Board {
    fn new() -> Self {
        Self([[None; COLS]; ROWS])
    }

    /// Drops a disc and returns the row it lands on, or `None` if full.
    fn drop(&mut self, col: usize, disc: Disc) -> Option<usize> {
        let row = (0..ROWS).rev().find(|&r| self.0[r][col].is_none())?;
        self.0[row][col] = Some(disc);
        Some(row)
    }

    fn is_full(&self) -> bool {
        self.0[0].iter().all(Option::is_some)
    }

    fn winning_line(&self) -> Option<(Disc, Line)> {
        lines().find_map(|line| {
            let first = self.0[line[0].0][line[0].1]?;
            line.iter()
                .all(|&(r, c)| self.0[r][c] == Some(first))
                .then_some((first, line))
        })
    }

    /// Rough value of the position for `me`: open twos and threes count.
    fn evaluate(&self, me: Disc) -> i32 {
        let value = |count: usize| [0, 1, 4, 16, 0][count];
        lines()
            .map(|line| {
                let count = |disc| {
                    line.iter()
                        .filter(|&&(r, c)| self.0[r][c] == Some(disc))
                        .count()
                };
                match (count(me), count(me.other())) {
                    (mine, 0) => value(mine),
                    (0, theirs) => -value(theirs),
                    _ => 0,
                }
            })
            .sum()
    }

    /// Best value `me` can force when moving next (negamax with pruning).
    fn search(&self, me: Disc, depth: u32, mut alpha: i32, beta: i32) -> i32 {
        if self.winning_line().is_some() {
            // The other side just won. Sooner losses are worse.
            return -(WIN_VALUE + depth as i32);
        }
        if self.is_full() {
            return 0;
        }
        if depth == 0 {
            return self.evaluate(me);
        }
        // Middle columns first: they are usually best, so pruning works better.
        for col in [3, 2, 4, 1, 5, 0, 6] {
            let mut next = *self;
            if next.drop(col, me).is_some() {
                let value = -next.search(me.other(), depth - 1, -beta, -alpha);
                alpha = alpha.max(value);
                if alpha >= beta {
                    break;
                }
            }
        }
        alpha
    }

    fn best_move(&self, me: Disc) -> Option<usize> {
        let mut best = Vec::new();
        let mut best_value = i32::MIN;
        for col in 0..COLS {
            let mut next = *self;
            if next.drop(col, me).is_none() {
                continue;
            }
            let limit = 2 * WIN_VALUE;
            let value = -next.search(me.other(), DEPTH - 1, -limit, limit);
            if value > best_value {
                best_value = value;
                best.clear();
            }
            if value == best_value {
                best.push(col);
            }
        }
        // Vary between equally good moves so games differ.
        (!best.is_empty()).then(|| best[gen_range(0, best.len())])
    }
}

pub struct ConnectFour {
    board: Board,
    cursor: usize,
    turn: Disc,
    /// Seconds until the computer moves, or until the result is shown.
    timer: f32,
    /// The disc in motion: its cell and distance left to fall.
    falling: Option<(usize, usize, f32)>,
    winner: Option<(Disc, Line)>,
    finished: bool,
    moves: u32,
}

impl Default for ConnectFour {
    fn default() -> Self {
        Self::new()
    }
}

fn column_at(point: Vec2) -> Option<usize> {
    let col = ((point.x - LEFT) / TILE).floor();
    let inside = (0.0..COLS as f32).contains(&col) && point.y >= ui::TOP;
    inside.then_some(col as usize)
}

impl ConnectFour {
    pub fn new() -> Self {
        Self {
            board: Board::new(),
            cursor: COLS / 2,
            turn: Disc::Player,
            timer: 0.0,
            falling: None,
            winner: None,
            finished: false,
            moves: 0,
        }
    }

    fn play(&mut self, col: usize) {
        let Some(row) = self.board.drop(col, self.turn) else {
            return;
        };
        self.moves += 1;
        self.falling = Some((row, col, (row + 1) as f32 * TILE));
        self.winner = self.board.winning_line();
        self.finished = self.winner.is_some() || self.board.is_full();
        self.timer = if self.finished { END_DELAY } else { THINK_TIME };
        self.turn = self.turn.other();
    }
}

impl Game for ConnectFour {
    fn update(&mut self, input: &Input, dt: f32) {
        if let Some((_, _, left)) = &mut self.falling {
            *left -= FALL_SPEED * dt;
            if *left <= 0.0 {
                self.falling = None;
            }
        }
        self.timer = (self.timer - dt).max(0.0);
        if self.finished {
            return;
        }

        if input.left_pressed {
            self.cursor = self.cursor.saturating_sub(1);
        }
        if input.right_pressed {
            self.cursor = (self.cursor + 1).min(COLS - 1);
        }
        match self.turn {
            Disc::Player => {
                let mut drop = input.fire_pressed || input.down_pressed;
                if input.click
                    && let Some(col) = column_at(input.mouse)
                {
                    self.cursor = col;
                    drop = true;
                }
                if drop {
                    self.play(self.cursor);
                }
            }
            Disc::Cpu => {
                if self.timer == 0.0
                    && let Some(col) = self.board.best_move(Disc::Cpu)
                {
                    self.play(col);
                }
            }
        }
    }

    fn draw(&self) {
        let center = |row: usize, col: usize| {
            vec2(
                LEFT + (col as f32 + 0.5) * TILE,
                BOARD_TOP + (row as f32 + 0.5) * TILE,
            )
        };
        let frame = Color::new(0.16, 0.27, 0.55, 1.0);
        let (w, h) = (COLS as f32 * TILE, ROWS as f32 * TILE);
        draw_rectangle(LEFT - 8.0, BOARD_TOP - 8.0, w + 16.0, h + 16.0, frame);
        for row in 0..ROWS {
            for col in 0..COLS {
                let c = center(row, col);
                draw_circle(c.x, c.y, 31.0, ui::BACKGROUND);
                let moving = self.falling.is_some_and(|(r, c, _)| (r, c) == (row, col));
                if let Some(disc) = self.board.0[row][col].filter(|_| !moving) {
                    draw_circle(c.x, c.y, 31.0, disc.color());
                }
            }
        }
        if let Some((row, col, left)) = self.falling
            && let Some(disc) = self.board.0[row][col]
        {
            let c = center(row, col);
            draw_circle(c.x, c.y - left, 31.0, disc.color());
        }
        if self.falling.is_none()
            && let Some((_, line)) = self.winner
        {
            for (row, col) in line {
                let c = center(row, col);
                draw_circle_lines(c.x, c.y, 31.0, 6.0, WHITE);
            }
        }
        if self.turn == Disc::Player && !self.finished {
            let x = center(0, self.cursor).x;
            let y = BOARD_TOP - 44.0;
            draw_circle(x, y, 20.0, Disc::Player.color());
            draw_triangle(
                vec2(x - 8.0, y + 24.0),
                vec2(x + 8.0, y + 24.0),
                vec2(x, y + 32.0),
                Disc::Player.color(),
            );
        }
    }

    /// Only wins score, and quicker wins score more.
    fn score(&self) -> u32 {
        match self.winner {
            Some((Disc::Player, _)) => 100 + 10 * ((ROWS * COLS) as u32 - self.moves),
            _ => 0,
        }
    }

    fn status(&self) -> Status {
        if !self.finished || self.timer > 0.0 {
            return Status::Playing;
        }
        match self.winner {
            Some((Disc::Player, _)) => Status::Won,
            Some((Disc::Cpu, _)) => Status::Lost,
            None => Status::Draw,
        }
    }

    fn info(&self) -> String {
        match (self.winner, self.finished, self.turn) {
            (Some((Disc::Player, _)), _, _) => "Four in a row!",
            (Some((Disc::Cpu, _)), _, _) => "The computer wins",
            (None, true, _) => "Board full",
            (None, false, Disc::Player) => "Your turn",
            (None, false, Disc::Cpu) => "Computer is thinking",
        }
        .to_string()
    }

    fn hand_style(&self) -> HandStyle {
        HandStyle::Pointer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(moves: &[(usize, Disc)]) -> Board {
        let mut b = Board::new();
        for &(col, disc) in moves {
            b.drop(col, disc).unwrap();
        }
        b
    }

    #[test]
    fn there_are_69_lines_and_each_one_wins() {
        assert_eq!(lines().count(), 69);
        for line in lines() {
            let mut b = Board::new();
            for (r, c) in line {
                b.0[r][c] = Some(Disc::Player);
            }
            assert_eq!(b.winning_line().map(|w| w.0), Some(Disc::Player));
        }
    }

    #[test]
    fn computer_takes_a_win_and_blocks_a_threat() {
        use Disc::*;
        let win = board(&[(0, Cpu), (0, Cpu), (0, Cpu), (6, Player), (6, Player), (6, Player)]);
        assert_eq!(win.best_move(Cpu), Some(0));
        let block = board(&[(6, Player), (6, Player), (6, Player), (0, Cpu), (1, Cpu)]);
        assert_eq!(block.best_move(Cpu), Some(6));
    }

    #[test]
    fn full_columns_are_refused() {
        let mut g = ConnectFour::new();
        for _ in 0..ROWS {
            g.play(2);
        }
        assert_eq!(g.moves, 6);
        let turn = g.turn;
        g.play(2);
        assert_eq!((g.moves, g.turn), (6, turn));
    }

    #[test]
    fn winning_scores_after_the_board_is_shown() {
        let mut g = ConnectFour::new();
        for col in [0, 1, 0, 1, 0, 1, 0] {
            g.play(col);
        }
        assert_eq!(g.score(), 100 + 350);
        assert_eq!(g.status(), Status::Playing);
        g.update(&Input::default(), END_DELAY + 0.1);
        assert_eq!(g.status(), Status::Won);
    }
}
