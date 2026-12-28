use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, HandStyle, Input, Status, ui};

const N: usize = 8;
const TILE: f32 = 64.0;
const SIZE: f32 = N as f32 * TILE;
const LEFT: f32 = (ui::WIDTH - SIZE) / 2.0;
const BOARD_TOP: f32 = ui::TOP + (ui::HEIGHT - ui::TOP - SIZE) / 2.0;

const THINK_TIME: f32 = 0.6;
/// How long the final board is shown before the result.
const END_DELAY: f32 = 1.8;

/// Moves the computer looks ahead.
const DEPTH: u32 = 4;
/// With this few empty squares it plays out the rest of the game instead.
const ENDGAME: usize = 8;
const WIN_VALUE: i32 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Player,
    Cpu,
}

impl Side {
    fn other(self) -> Self {
        match self {
            Side::Player => Side::Cpu,
            Side::Cpu => Side::Player,
        }
    }

    fn color(self) -> Color {
        match self {
            Side::Player => Color::new(0.95, 0.96, 0.98, 1.0),
            Side::Cpu => Color::new(0.08, 0.09, 0.13, 1.0),
        }
    }
}

/// Row and column.
type Square = (usize, usize);

fn squares() -> impl Iterator<Item = Square> {
    (0..N).flat_map(|r| (0..N).map(move |c| (r, c)))
}

/// How good a square is to hold. Corners can never be flipped, and the squares
/// beside them tend to give the corner away.
fn weight((r, c): Square) -> i32 {
    const WEIGHTS: [[i32; 4]; 4] = [
        [100, -20, 10, 5],
        [-20, -40, -2, -2],
        [10, -2, 1, 1],
        [5, -2, 1, 0],
    ];
    WEIGHTS[r.min(N - 1 - r)][c.min(N - 1 - c)]
}

#[derive(Clone, Copy)]
struct Board([[Option<Side>; N]; N]);

impl Board {
    fn new() -> Self {
        let mut board = Self([[None; N]; N]);
        board.0[3][3] = Some(Side::Cpu);
        board.0[4][4] = Some(Side::Cpu);
        board.0[3][4] = Some(Side::Player);
        board.0[4][3] = Some(Side::Player);
        board
    }

    fn get(&self, r: isize, c: isize) -> Option<Side> {
        let row = self.0.get(usize::try_from(r).ok()?)?;
        *row.get(usize::try_from(c).ok()?)?
    }

    /// Calls `flip` for each disc that `side` would turn over at `(r, c)`.
    fn captures(&self, (r, c): Square, side: Side, mut flip: impl FnMut(Square)) {
        if self.0[r][c].is_some() {
            return;
        }
        for dr in -1..=1 {
            for dc in -1..=1 {
                let at = |i: isize| (r as isize + dr * i, c as isize + dc * i);
                let disc = |i| {
                    let (r, c) = at(i);
                    self.get(r, c)
                };
                let mut len = 1;
                while disc(len) == Some(side.other()) {
                    len += 1;
                }
                if disc(len) == Some(side) {
                    for i in 1..len {
                        let (r, c) = at(i);
                        flip((r as usize, c as usize));
                    }
                }
            }
        }
    }

    fn is_legal(&self, square: Square, side: Side) -> bool {
        let mut any = false;
        self.captures(square, side, |_| any = true);
        any
    }

    fn moves(&self, side: Side) -> impl Iterator<Item = Square> {
        squares().filter(move |&s| self.is_legal(s, side))
    }

    fn can_move(&self, side: Side) -> bool {
        self.moves(side).next().is_some()
    }

    /// The board after `side` plays on a legal `square`.
    fn play(&self, square: Square, side: Side) -> Self {
        let mut next = *self;
        next.0[square.0][square.1] = Some(side);
        self.captures(square, side, |(r, c)| next.0[r][c] = Some(side));
        next
    }

    fn count(&self, side: Side) -> usize {
        self.0.iter().flatten().filter(|&&d| d == Some(side)).count()
    }

    fn empty(&self) -> usize {
        self.0.iter().flatten().filter(|d| d.is_none()).count()
    }

    fn lead(&self, me: Side) -> i32 {
        self.count(me) as i32 - self.count(me.other()) as i32
    }

    /// Rough value for `me`: good squares held and choice of moves.
    fn evaluate(&self, me: Side) -> i32 {
        let position: i32 = squares()
            .map(|(r, c)| match self.0[r][c] {
                Some(side) if side == me => weight((r, c)),
                Some(_) => -weight((r, c)),
                None => 0,
            })
            .sum();
        let choice = self.moves(me).count() as i32 - self.moves(me.other()).count() as i32;
        position + 5 * choice
    }

    /// Best value `me` can force when moving next (negamax with pruning).
    fn search(&self, me: Side, depth: u32, mut alpha: i32, beta: i32) -> i32 {
        if depth == 0 {
            return self.evaluate(me);
        }
        let mut moved = false;
        for square in self.moves(me) {
            moved = true;
            let next = self.play(square, me);
            alpha = alpha.max(-next.search(me.other(), depth - 1, -beta, -alpha));
            if alpha >= beta {
                break;
            }
        }
        if moved {
            alpha
        } else if self.can_move(me.other()) {
            // A pass doesn't use up depth, as it adds no choices.
            -self.search(me.other(), depth, -beta, -alpha)
        } else {
            let lead = self.lead(me);
            WIN_VALUE * lead.signum() + lead
        }
    }

    fn best_move(&self, me: Side) -> Option<Square> {
        let depth = if self.empty() <= ENDGAME {
            ENDGAME as u32
        } else {
            DEPTH
        };
        let limit = 2 * WIN_VALUE;
        let mut best = Vec::new();
        let mut best_value = -limit;
        for square in self.moves(me) {
            let next = self.play(square, me);
            // One below the best, so equally good moves get their exact value.
            let bound = -(best_value - 1);
            let value = -next.search(me.other(), depth - 1, -limit, bound);
            if value > best_value {
                best_value = value;
                best.clear();
            }
            if value == best_value {
                best.push(square);
            }
        }
        // Vary between equally good moves so games differ.
        (!best.is_empty()).then(|| best[gen_range(0, best.len())])
    }
}

pub struct Reversi {
    board: Board,
    cursor: Square,
    turn: Side,
    /// The other side had no move, so `turn` plays again.
    passed: bool,
    last: Option<Square>,
    /// Seconds until the computer moves, or until the result is shown.
    timer: f32,
    finished: bool,
}

impl Default for Reversi {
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

impl Reversi {
    pub fn new() -> Self {
        Self {
            board: Board::new(),
            cursor: (2, 3),
            turn: Side::Player,
            passed: false,
            last: None,
            timer: 0.0,
            finished: false,
        }
    }

    fn play(&mut self, square: Square) {
        if !self.board.is_legal(square, self.turn) {
            return;
        }
        self.board = self.board.play(square, self.turn);
        self.last = Some(square);
        let other = self.turn.other();
        self.passed = !self.board.can_move(other);
        if !self.passed {
            self.turn = other;
        } else if !self.board.can_move(self.turn) {
            self.finished = true;
        }
        self.timer = if self.finished { END_DELAY } else { THINK_TIME };
    }
}

impl Game for Reversi {
    fn update(&mut self, input: &Input, dt: f32) {
        self.timer = (self.timer - dt).max(0.0);
        if self.finished {
            return;
        }
        let (r, c) = &mut self.cursor;
        if input.left_pressed {
            *c = c.saturating_sub(1);
        }
        if input.right_pressed {
            *c = (*c + 1).min(N - 1);
        }
        if input.up_pressed {
            *r = r.saturating_sub(1);
        }
        if input.down_pressed {
            *r = (*r + 1).min(N - 1);
        }
        match self.turn {
            Side::Player => {
                let mut place = input.fire_pressed;
                if input.click
                    && let Some(square) = square_at(input.mouse)
                {
                    self.cursor = square;
                    place = true;
                }
                if place {
                    self.play(self.cursor);
                }
            }
            Side::Cpu => {
                if self.timer == 0.0
                    && let Some(square) = self.board.best_move(Side::Cpu)
                {
                    self.play(square);
                }
            }
        }
    }

    fn draw(&self) {
        let edge = Color::new(0.10, 0.30, 0.22, 1.0);
        draw_rectangle(LEFT - 8.0, BOARD_TOP - 8.0, SIZE + 16.0, SIZE + 16.0, edge);
        let players_turn = self.turn == Side::Player && !self.finished;
        for (r, c) in squares() {
            let (x, y) = (LEFT + c as f32 * TILE, BOARD_TOP + r as f32 * TILE);
            let (cx, cy) = (x + TILE / 2.0, y + TILE / 2.0);
            let felt = Color::new(0.17, 0.48, 0.35, 1.0);
            draw_rectangle(x + 1.0, y + 1.0, TILE - 2.0, TILE - 2.0, felt);
            if let Some(side) = self.board.0[r][c] {
                draw_circle(cx + 1.5, cy + 2.5, 26.0, Color::new(0.0, 0.0, 0.0, 0.3));
                draw_circle(cx, cy, 26.0, side.color());
                if self.last == Some((r, c)) {
                    draw_circle(cx, cy, 5.0, ui::ACCENT);
                }
            } else if players_turn && self.board.is_legal((r, c), Side::Player) {
                draw_circle(cx, cy, 7.0, Color::new(1.0, 1.0, 1.0, 0.35));
            }
        }
        if players_turn {
            let (r, c) = self.cursor;
            let (x, y) = (LEFT + c as f32 * TILE, BOARD_TOP + r as f32 * TILE);
            draw_rectangle_lines(x, y, TILE, TILE, 6.0, ui::ACCENT);
        }

        for (side, label, cx) in [
            (Side::Player, "You", LEFT / 2.0 - 4.0),
            (Side::Cpu, "Computer", ui::WIDTH - LEFT / 2.0 + 4.0),
        ] {
            let active = !self.finished && self.turn == side;
            let color = if active { ui::ACCENT } else { ui::MUTED };
            draw_circle(cx, 260.0, 26.0, if active { ui::ACCENT } else { ui::LINE });
            draw_circle(cx, 260.0, 23.0, side.color());
            ui::text_centered(label, cx, 312.0, 22.0, color);
            let count = self.board.count(side).to_string();
            ui::text_centered(&count, cx, 356.0, 44.0, ui::TEXT);
        }
    }

    /// Only wins score, and bigger wins score more.
    fn score(&self) -> u32 {
        let lead = self.board.lead(Side::Player);
        if self.finished && lead > 0 {
            100 + 10 * lead as u32
        } else {
            0
        }
    }

    fn status(&self) -> Status {
        if !self.finished || self.timer > 0.0 {
            return Status::Playing;
        }
        match self.board.lead(Side::Player) {
            1.. => Status::Won,
            0 => Status::Draw,
            _ => Status::Lost,
        }
    }

    fn info(&self) -> String {
        match (self.finished, self.turn, self.passed) {
            (true, _, _) => "No moves left",
            (false, Side::Player, false) => "Your turn",
            (false, Side::Player, true) => "Computer can't move, go again",
            (false, Side::Cpu, false) => "Computer is thinking",
            (false, Side::Cpu, true) => "You can't move, computer goes again",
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

    /// Number of ways the next `depth` moves can go.
    fn count_games(board: &Board, side: Side, depth: u32) -> usize {
        if depth == 0 {
            return 1;
        }
        board
            .moves(side)
            .map(|s| count_games(&board.play(s, side), side.other(), depth - 1))
            .sum()
    }

    #[test]
    fn move_counts_match_known_values() {
        let counts: Vec<_> = (1..=6)
            .map(|d| count_games(&Board::new(), Side::Player, d))
            .collect();
        assert_eq!(counts, [4, 12, 56, 244, 1396, 8200]);
    }

    #[test]
    fn computer_takes_a_corner() {
        let mut b = Board::new();
        b.0[0][1] = Some(Side::Player);
        b.0[0][2] = Some(Side::Cpu);
        assert_eq!(b.best_move(Side::Cpu), Some((0, 0)));
    }

    #[test]
    fn illegal_moves_are_ignored() {
        let mut g = Reversi::new();
        g.play((0, 0));
        g.play((3, 3));
        assert_eq!((g.turn, g.board.empty()), (Side::Player, 60));
    }

    #[test]
    fn a_side_without_moves_is_skipped() {
        let mut g = Reversi::new();
        g.board = Board([[None; N]; N]);
        // The player takes the top disc. The computer has no reply, while the
        // player can still take the bottom one.
        g.board.0[0][0] = Some(Side::Player);
        g.board.0[0][1] = Some(Side::Cpu);
        g.board.0[7][0] = Some(Side::Player);
        g.board.0[7][1] = Some(Side::Cpu);
        g.play((0, 2));
        assert!(g.passed && !g.finished);
        assert_eq!(g.turn, Side::Player);
        g.play((7, 2));
        assert!(g.finished);
        assert_eq!(g.score(), 100 + 60);
        assert_eq!(g.status(), Status::Playing);
        g.update(&Input::default(), END_DELAY + 0.1);
        assert_eq!(g.status(), Status::Won);
    }

    #[test]
    fn computer_usually_beats_random_play() {
        let mut wins = 0;
        for _ in 0..10 {
            let mut g = Reversi::new();
            while !g.finished {
                let square = match g.turn {
                    Side::Player => {
                        let moves: Vec<_> = g.board.moves(Side::Player).collect();
                        moves[gen_range(0, moves.len())]
                    }
                    Side::Cpu => g.board.best_move(Side::Cpu).unwrap(),
                };
                g.play(square);
            }
            wins += (g.board.lead(Side::Cpu) > 0) as u32;
        }
        assert!(wins >= 8, "won {wins} of 10");
    }

    #[test]
    fn clicks_map_to_squares() {
        assert_eq!(square_at(vec2(LEFT + 1.0, BOARD_TOP + 1.0)), Some((0, 0)));
        let point = vec2(LEFT + TILE * 7.5, BOARD_TOP + TILE * 2.5);
        assert_eq!(square_at(point), Some((2, 7)));
        assert_eq!(square_at(vec2(LEFT - 1.0, 300.0)), None);
    }
}
