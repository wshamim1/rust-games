use macroquad::{prelude::*, rand::gen_range};

use crate::{Game, HandStyle, Input, Status, ui};

const N: usize = 8;
const TILE: f32 = 64.0;
const SIZE: f32 = N as f32 * TILE;
const LEFT: f32 = (ui::WIDTH - SIZE) / 2.0;
const BOARD_TOP: f32 = ui::TOP + (ui::HEIGHT - ui::TOP - SIZE) / 2.0;

const THINK_TIME: f32 = 0.5;
const END_DELAY: f32 = 1.5;
/// Time a piece takes for each step of a move.
const STEP_TIME: f32 = 0.22;

/// Moves the computer looks ahead.
const DEPTH: u32 = 6;
const WIN_VALUE: i32 = 100_000;
/// Moves by both sides without a capture or a new king before it's a draw.
const DRAW_MOVES: u32 = 80;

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

    /// Row direction that men move in. The player is at the bottom.
    fn forward(self) -> isize {
        match self {
            Side::Player => -1,
            Side::Cpu => 1,
        }
    }

    fn last_row(self) -> usize {
        match self {
            Side::Player => 0,
            Side::Cpu => N - 1,
        }
    }

    fn color(self) -> Color {
        match self {
            Side::Player => Color::new(0.93, 0.89, 0.80, 1.0),
            Side::Cpu => Color::new(0.80, 0.22, 0.22, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    side: Side,
    king: bool,
}

/// Row and column.
type Square = (usize, usize);

/// Squares a piece visits, starting where it stands. Every step of a capture
/// jumps over an enemy.
type Path = Vec<Square>;

fn offset((r, c): Square, dr: isize, dc: isize) -> Option<Square> {
    let r = r.checked_add_signed(dr).filter(|&r| r < N)?;
    let c = c.checked_add_signed(dc).filter(|&c| c < N)?;
    Some((r, c))
}

fn between(a: Square, b: Square) -> Square {
    ((a.0 + b.0) / 2, (a.1 + b.1) / 2)
}

fn is_jump(path: &[Square]) -> bool {
    path[0].0.abs_diff(path[1].0) == 2
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Board([[Option<Piece>; N]; N]);

impl Board {
    fn new() -> Self {
        Self(std::array::from_fn(|r| {
            std::array::from_fn(|c| {
                let side = match r {
                    0..=2 => Side::Cpu,
                    5..=7 => Side::Player,
                    _ => return None,
                };
                ((r + c) % 2 == 1).then_some(Piece { side, king: false })
            })
        }))
    }

    fn get(&self, (r, c): Square) -> Option<Piece> {
        self.0[r][c]
    }

    fn pieces(&self, side: Side) -> impl Iterator<Item = (Square, Piece)> {
        (0..N)
            .flat_map(|r| (0..N).map(move |c| (r, c)))
            .filter_map(move |s| Some((s, self.get(s).filter(|p| p.side == side)?)))
    }

    /// Adds every way to continue jumping from the end of `path`.
    fn add_jumps(&self, piece: Piece, path: &mut Path, out: &mut Vec<Path>) {
        let from = path[path.len() - 1];
        let mut any = false;
        for dr in [-1, 1] {
            if !piece.king && dr != piece.side.forward() {
                continue;
            }
            for dc in [-1, 1] {
                let (Some(over), Some(to)) = (offset(from, dr, dc), offset(from, 2 * dr, 2 * dc))
                else {
                    continue;
                };
                let enemy = self.get(over).is_some_and(|p| p.side != piece.side);
                // The square the piece started from is free again.
                let free = self.get(to).is_none() || to == path[0];
                let again = path.windows(2).any(|s| between(s[0], s[1]) == over);
                if !enemy || !free || again {
                    continue;
                }
                any = true;
                path.push(to);
                if !piece.king && to.0 == piece.side.last_row() {
                    // Becoming a king ends the move.
                    out.push(path.clone());
                } else {
                    self.add_jumps(piece, path, out);
                }
                path.pop();
            }
        }
        if !any && path.len() > 1 {
            out.push(path.clone());
        }
    }

    /// Every legal move. If anything can be captured, only captures are.
    fn moves(&self, side: Side) -> Vec<Path> {
        let mut out = Vec::new();
        for (from, piece) in self.pieces(side) {
            self.add_jumps(piece, &mut vec![from], &mut out);
        }
        if !out.is_empty() {
            return out;
        }
        for (from, piece) in self.pieces(side) {
            for dr in [-1, 1] {
                if !piece.king && dr != side.forward() {
                    continue;
                }
                for dc in [-1, 1] {
                    if let Some(to) = offset(from, dr, dc)
                        && self.get(to).is_none()
                    {
                        out.push(vec![from, to]);
                    }
                }
            }
        }
        out
    }

    fn play(&self, path: &[Square]) -> Self {
        let mut next = *self;
        let (from, to) = (path[0], path[path.len() - 1]);
        let piece = next.0[from.0][from.1].take();
        if is_jump(path) {
            for step in path.windows(2) {
                let (r, c) = between(step[0], step[1]);
                next.0[r][c] = None;
            }
        }
        next.0[to.0][to.1] = piece.map(|p| Piece {
            king: p.king || to.0 == p.side.last_row(),
            ..p
        });
        next
    }

    /// Rough value for `me`: pieces, kings, advancing and holding the middle.
    fn evaluate(&self, me: Side) -> i32 {
        let value = |side: Side| -> i32 {
            self.pieces(side)
                .map(|((r, c), p)| {
                    let middle = if (2..6).contains(&c) && (2..6).contains(&r) { 4 } else { 0 };
                    let advanced = (r.abs_diff(side.other().last_row())) as i32;
                    let home = if advanced == 0 { 6 } else { 0 };
                    middle + if p.king { 160 } else { 100 + 2 * advanced + home }
                })
                .sum()
        };
        value(me) - value(me.other())
    }

    /// Best value `me` can force when moving next (negamax with pruning).
    fn search(&self, me: Side, depth: u32, mut alpha: i32, beta: i32) -> i32 {
        let moves = self.moves(me);
        if moves.is_empty() {
            // Sooner losses are worse.
            return -(WIN_VALUE + depth as i32);
        }
        // Never stop in the middle of an exchange.
        if depth == 0 && !is_jump(&moves[0]) {
            return self.evaluate(me);
        }
        for path in moves {
            let next = self.play(&path);
            let value = -next.search(me.other(), depth.saturating_sub(1), -beta, -alpha);
            alpha = alpha.max(value);
            if alpha >= beta {
                break;
            }
        }
        alpha
    }

    fn best_move(&self, me: Side) -> Option<Path> {
        let limit = 2 * WIN_VALUE;
        let mut best = Vec::new();
        let mut best_value = -limit;
        for path in self.moves(me) {
            // One below the best, so equally good moves get their exact value.
            let bound = -(best_value - 1);
            let value = -self.play(&path).search(me.other(), DEPTH - 1, -limit, bound);
            if value > best_value {
                best_value = value;
                best.clear();
            }
            if value == best_value {
                best.push(path);
            }
        }
        // Vary between equally good moves so games differ.
        (!best.is_empty()).then(|| best.swap_remove(gen_range(0, best.len())))
    }
}

/// A move being shown.
struct Slide {
    path: Path,
    piece: Piece,
    /// The board before the move.
    before: Board,
    time: f32,
}

pub struct Checkers {
    board: Board,
    turn: Side,
    /// Legal moves of the side to move.
    moves: Vec<Path>,
    /// The part of a move the player has chosen so far.
    chosen: Path,
    cursor: Square,
    slide: Option<Slide>,
    last: Path,
    /// Seconds until the computer moves, or until the result is shown.
    timer: f32,
    /// Moves since the last capture or new king.
    quiet: u32,
    result: Option<Status>,
}

impl Default for Checkers {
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

impl Checkers {
    pub fn new() -> Self {
        let board = Board::new();
        Self {
            board,
            turn: Side::Player,
            moves: board.moves(Side::Player),
            chosen: Vec::new(),
            cursor: (5, 2),
            slide: None,
            last: Vec::new(),
            timer: 0.0,
            quiet: 0,
            result: None,
        }
    }

    fn play(&mut self, path: Path) {
        let Some(piece) = self.board.get(path[0]) else {
            return;
        };
        let before = self.board;
        self.board = before.play(&path);
        let crowned = !piece.king && self.board.get(path[path.len() - 1]).is_some_and(|p| p.king);
        self.quiet = if is_jump(&path) || crowned { 0 } else { self.quiet + 1 };
        let travel = STEP_TIME * (path.len() - 1) as f32;
        self.slide = Some(Slide {
            path: path.clone(),
            piece,
            before,
            time: 0.0,
        });
        self.last = path;
        self.chosen.clear();
        let mover = self.turn;
        self.turn = mover.other();
        self.moves = self.board.moves(self.turn);
        self.result = if self.moves.is_empty() {
            Some(match mover {
                Side::Player => Status::Won,
                Side::Cpu => Status::Lost,
            })
        } else if self.quiet >= DRAW_MOVES {
            Some(Status::Draw)
        } else {
            None
        };
        self.timer = travel + if self.result.is_some() { END_DELAY } else { THINK_TIME };
    }

    /// Squares that continue what the player has chosen.
    fn next_squares(&self) -> Vec<Square> {
        let len = self.chosen.len();
        self.moves
            .iter()
            .filter(|m| m.len() > len && m.starts_with(&self.chosen))
            .map(|m| m[len])
            .collect()
    }

    fn choose(&mut self, square: Square) {
        if !self.next_squares().contains(&square) {
            // Pick another piece, unless a capture has begun.
            if self.chosen.len() <= 1 {
                self.chosen.clear();
                if self.next_squares().contains(&square) {
                    self.chosen.push(square);
                }
            }
            return;
        }
        self.chosen.push(square);
        // Captures go on until no more are possible.
        if self.chosen.len() > 1 && self.moves.contains(&self.chosen) {
            self.play(self.chosen.clone());
        }
    }
}

fn draw_piece(pos: Vec2, piece: Piece, lifted: bool) {
    let color = piece.side.color();
    let dark = Color::new(color.r * 0.62, color.g * 0.62, color.b * 0.62, 1.0);
    let y = pos.y - if lifted { 5.0 } else { 0.0 };
    draw_circle(pos.x + 1.0, pos.y + 5.0, 25.0, Color::new(0.0, 0.0, 0.0, 0.35));
    draw_circle(pos.x, y + 3.0, 25.0, dark);
    draw_circle(pos.x, y, 25.0, color);
    draw_circle_lines(pos.x, y, 18.0, 2.0, dark);
    if piece.king {
        let gold = Color::new(0.93, 0.68, 0.15, 1.0);
        draw_rectangle(pos.x - 12.0, y + 3.0, 24.0, 7.0, gold);
        for dx in [-8.0, 0.0, 8.0] {
            draw_triangle(
                vec2(pos.x + dx - 5.0, y + 4.0),
                vec2(pos.x + dx + 5.0, y + 4.0),
                vec2(pos.x + dx, y - 11.0),
                gold,
            );
        }
    }
}

impl Game for Checkers {
    fn update(&mut self, input: &Input, dt: f32) {
        if let Some(slide) = &mut self.slide {
            slide.time += dt;
            if slide.time >= STEP_TIME * (slide.path.len() - 1) as f32 {
                self.slide = None;
            }
        }
        self.timer = (self.timer - dt).max(0.0);
        if self.result.is_some() {
            return;
        }
        for (pressed, dr, dc) in [
            (input.left_pressed, 0, -1),
            (input.right_pressed, 0, 1),
            (input.up_pressed, -1, 0),
            (input.down_pressed, 1, 0),
        ] {
            if pressed && let Some(next) = offset(self.cursor, dr, dc) {
                self.cursor = next;
            }
        }
        match self.turn {
            Side::Player => {
                let mut pick = input.fire_pressed;
                if input.click
                    && let Some(square) = square_at(input.mouse)
                {
                    self.cursor = square;
                    pick = true;
                }
                if pick && self.slide.is_none() {
                    self.choose(self.cursor);
                }
            }
            Side::Cpu => {
                if self.timer == 0.0
                    && let Some(path) = self.board.best_move(Side::Cpu)
                {
                    self.play(path);
                }
            }
        }
    }

    fn draw(&self) {
        let frame = Color::new(0.30, 0.19, 0.12, 1.0);
        draw_rectangle(LEFT - 8.0, BOARD_TOP - 8.0, SIZE + 16.0, SIZE + 16.0, frame);
        let players_turn =
            self.turn == Side::Player && self.result.is_none() && self.slide.is_none();
        let next = if players_turn { self.next_squares() } else { Vec::new() };
        // While a move is shown, captured pieces stay until jumped over.
        let board = self.slide.as_ref().map_or(self.board, |s| s.before);
        for r in 0..N {
            for c in 0..N {
                let (x, y) = (LEFT + c as f32 * TILE, BOARD_TOP + r as f32 * TILE);
                let color = if (r + c) % 2 == 1 {
                    Color::new(0.42, 0.29, 0.20, 1.0)
                } else {
                    Color::new(0.85, 0.74, 0.56, 1.0)
                };
                draw_rectangle(x, y, TILE, TILE, color);
                if self.last.contains(&(r, c)) {
                    draw_rectangle(x, y, TILE, TILE, Color::new(1.0, 0.8, 0.3, 0.22));
                }
                if next.contains(&(r, c)) {
                    let mark = Color::new(0.45, 0.95, 0.50, 0.9);
                    if self.chosen.is_empty() {
                        // A piece that can move
                        draw_circle(x + TILE / 2.0, y + TILE / 2.0, 29.0, mark);
                    } else {
                        draw_circle(x + TILE / 2.0, y + TILE / 2.0, 10.0, mark);
                    }
                }
            }
        }
        let done = self.slide.as_ref().map_or(0, |s| (s.time / STEP_TIME) as usize);
        for side in [Side::Player, Side::Cpu] {
            for (square, piece) in board.pieces(side) {
                if let Some(s) = &self.slide {
                    let taken = is_jump(&s.path)
                        && (s.path.windows(2).take(done)).any(|p| between(p[0], p[1]) == square);
                    if square == s.path[0] || taken {
                        continue;
                    }
                }
                // Show a chosen piece where it has jumped to so far.
                if players_turn && self.chosen.first() == Some(&square) {
                    draw_piece(center(self.chosen[self.chosen.len() - 1]), piece, true);
                } else {
                    draw_piece(center(square), piece, false);
                }
            }
        }
        if let Some(s) = &self.slide {
            let i = done.min(s.path.len() - 2);
            let t = (s.time / STEP_TIME - i as f32).clamp(0.0, 1.0);
            let pos = center(s.path[i]).lerp(center(s.path[i + 1]), t);
            draw_piece(pos, s.piece, true);
        }
        if players_turn {
            let c = center(self.cursor) - TILE / 2.0;
            draw_rectangle_lines(c.x, c.y, TILE, TILE, 6.0, ui::ACCENT);
        }

        for (side, label, cx) in [
            (Side::Player, "You", LEFT / 2.0 - 4.0),
            (Side::Cpu, "Computer", ui::WIDTH - LEFT / 2.0 + 4.0),
        ] {
            let active = self.result.is_none() && self.turn == side;
            let color = if active { ui::ACCENT } else { ui::MUTED };
            draw_piece(vec2(cx, 260.0), Piece { side, king: false }, false);
            ui::text_centered(label, cx, 312.0, 22.0, color);
            let count = board.pieces(side).count().to_string();
            ui::text_centered(&count, cx, 356.0, 44.0, ui::TEXT);
        }
    }

    /// Only wins score, and pieces left score more.
    fn score(&self) -> u32 {
        match self.result {
            Some(Status::Won) => 100 + 20 * self.board.pieces(Side::Player).count() as u32,
            _ => 0,
        }
    }

    fn status(&self) -> Status {
        match self.result {
            Some(result) if self.timer == 0.0 => result,
            _ => Status::Playing,
        }
    }

    fn info(&self) -> String {
        match (self.result, self.turn) {
            (Some(Status::Draw), _) => "No progress, a draw",
            (Some(_), _) => "No moves left",
            (None, Side::Cpu) => "Computer is thinking",
            (None, Side::Player) if is_jump(&self.moves[0]) => "You must capture",
            (None, Side::Player) => "Your turn",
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

    const DT: f32 = 1.0 / 60.0;

    fn board(pieces: &[(Square, Side, bool)]) -> Board {
        let mut b = Board([[None; N]; N]);
        for &((r, c), side, king) in pieces {
            b.0[r][c] = Some(Piece { side, king });
        }
        b
    }

    fn game(b: Board) -> Checkers {
        Checkers {
            board: b,
            moves: b.moves(Side::Player),
            ..Checkers::new()
        }
    }

    /// Number of ways the next `depth` moves can go.
    fn count_games(board: &Board, side: Side, depth: u32) -> usize {
        if depth == 0 {
            return 1;
        }
        board
            .moves(side)
            .iter()
            .map(|m| count_games(&board.play(m), side.other(), depth - 1))
            .sum()
    }

    #[test]
    fn move_counts_match_known_values() {
        let counts: Vec<_> = (1..=7)
            .map(|d| count_games(&Board::new(), Side::Player, d))
            .collect();
        assert_eq!(counts, [7, 49, 302, 1469, 7361, 36768, 179740]);
    }

    #[test]
    fn captures_are_forced_and_go_all_the_way() {
        use Side::*;
        let b = board(&[
            ((7, 0), Player, false),
            ((6, 1), Cpu, false),
            ((4, 3), Cpu, false),
            ((7, 6), Player, false),
        ]);
        assert_eq!(b.moves(Player), [vec![(7, 0), (5, 2), (3, 4)]]);
        let mut g = game(b);
        // The other piece may not move, and stopping halfway isn't possible.
        g.choose((7, 6));
        assert!(g.chosen.is_empty());
        g.choose((7, 0));
        g.choose((5, 2));
        assert_eq!(g.turn, Player);
        g.choose((3, 4));
        assert_eq!(g.board.pieces(Cpu).count(), 0);
        assert_eq!(g.score(), 100 + 40);
        for _ in 0..180 {
            g.update(&Input::default(), DT);
        }
        assert_eq!(g.status(), Status::Won);
    }

    #[test]
    fn becoming_a_king_ends_the_move_and_kings_go_back() {
        use Side::*;
        let b = board(&[
            ((2, 1), Player, false),
            ((1, 2), Cpu, false),
            ((1, 4), Cpu, false),
        ]);
        let moves = b.moves(Player);
        assert_eq!(moves, [vec![(2, 1), (0, 3)]]);
        let next = b.play(&moves[0]);
        assert!(next.get((0, 3)).unwrap().king);
        assert_eq!(next.moves(Player), [vec![(0, 3), (2, 5)]]);
    }

    #[test]
    fn a_king_can_jump_in_a_circle_but_not_twice_over_a_piece() {
        use Side::*;
        let b = board(&[
            ((7, 2), Player, true),
            ((6, 1), Cpu, false),
            ((6, 3), Cpu, false),
            ((4, 1), Cpu, false),
            ((4, 3), Cpu, false),
        ]);
        let moves = b.moves(Player);
        assert!(moves.iter().all(|m| m.len() == 5 && m[4] == (7, 2)));
        let next = b.play(&moves[0]);
        assert_eq!(next.pieces(Cpu).count(), 0);
        assert!(next.get((7, 2)).is_some());
    }

    #[test]
    fn computer_beats_random_play() {
        let mut wins = 0;
        for _ in 0..6 {
            let mut g = Checkers::new();
            while g.result.is_none() {
                let path = match g.turn {
                    Side::Player => g.moves[gen_range(0, g.moves.len())].clone(),
                    Side::Cpu => g.board.best_move(Side::Cpu).unwrap(),
                };
                g.play(path);
            }
            wins += (g.result == Some(Status::Lost)) as u32;
        }
        assert!(wins >= 5, "won {wins} of 6");
    }

    #[test]
    fn games_without_progress_are_drawn() {
        use Side::*;
        let mut g = game(board(&[((7, 0), Player, true), ((0, 7), Cpu, true)]));
        g.quiet = DRAW_MOVES - 1;
        g.play(vec![(7, 0), (6, 1)]);
        assert_eq!(g.result, Some(Status::Draw));
        assert_eq!(g.score(), 0);
    }
}
