use macroquad::prelude::*;
use rust_games::{Game, Input, Status, games, menu, scores::HighScores, ui};

/// Longest step passed to a game, so a stalled window can't cause a huge jump.
const MAX_DT: f32 = 0.05;

struct Session {
    entry: &'static games::Entry,
    game: Box<dyn Game>,
    paused: bool,
    new_best: bool,
}

impl Session {
    fn new(entry: &'static games::Entry) -> Self {
        Self {
            entry,
            game: (entry.start)(),
            paused: false,
            new_best: false,
        }
    }

    fn update(&mut self, scores: &mut HighScores) {
        if self.game.status() != Status::Playing {
            if is_key_pressed(KeyCode::Enter) {
                *self = Self::new(self.entry);
            }
            return;
        }
        if is_key_pressed(KeyCode::P) {
            self.paused = !self.paused;
        }
        if self.paused {
            return;
        }
        self.game
            .update(&Input::read(), get_frame_time().min(MAX_DT));
        if self.game.status() != Status::Playing {
            self.new_best = scores.record(self.entry.name, self.game.score());
        }
    }

    fn draw(&self, scores: &HighScores) {
        self.game.draw();
        let score = self.game.score();
        let best = scores.get(self.entry.name).max(score);
        ui::top_bar(self.entry.name, &self.game.info(), score, best);

        let title = match self.game.status() {
            Status::Playing if self.paused => {
                ui::overlay("Paused", "P to resume   Esc for menu");
                return;
            }
            Status::Playing => return,
            Status::Lost if self.new_best => "New best score!",
            Status::Lost => "Game over",
            Status::Won => "You win!",
            Status::Draw => "It's a draw",
        };
        ui::overlay(title, "Enter to play again   Esc for menu");
    }
}

/// Handles menu keys. Returns the game to start, if one was picked.
fn update_menu(selected: &mut usize) -> Option<&'static games::Entry> {
    let count = games::ALL.len();
    let input = Input::read();
    for (pressed, step) in [
        (input.left_pressed, count - 1),
        (input.right_pressed, 1),
        (input.up_pressed, count - menu::COLUMNS),
        (input.down_pressed, menu::COLUMNS),
    ] {
        if pressed {
            *selected = (*selected + step) % count;
        }
    }
    // A game can be started directly with its number or a click.
    let numbers = [
        KeyCode::Key1,
        KeyCode::Key2,
        KeyCode::Key3,
        KeyCode::Key4,
        KeyCode::Key5,
        KeyCode::Key6,
        KeyCode::Key7,
        KeyCode::Key8,
        KeyCode::Key9,
    ];
    let clicked = input.click.then(|| menu::card_at(input.mouse)).flatten();
    let direct = numbers
        .iter()
        .position(|&k| is_key_pressed(k))
        .or(clicked);
    if let Some(i) = direct {
        *selected = i;
    }
    let start = direct.is_some() || input.fire_pressed || is_key_pressed(KeyCode::Enter);
    start.then(|| &games::ALL[*selected])
}

fn window() -> Conf {
    Conf {
        window_title: "Rust Arcade".to_owned(),
        window_width: 960,
        window_height: 720,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    }
}

#[macroquad::main(window)]
async fn main() {
    rand::srand(macroquad::miniquad::date::now().to_bits());
    let mut scores = HighScores::load("highscores.txt");
    let mut selected = 0;
    let mut session: Option<Session> = None;

    loop {
        let escape = is_key_pressed(KeyCode::Escape);
        if let Some(s) = &mut session {
            if escape {
                scores.record(s.entry.name, s.game.score());
                session = None;
            } else {
                s.update(&mut scores);
            }
        } else if escape {
            return;
        } else {
            session = update_menu(&mut selected).map(Session::new);
        }

        ui::begin_frame();
        match &session {
            Some(s) => s.draw(&scores),
            None => menu::draw(selected, &scores),
        }
        ui::end_frame();
        next_frame().await;
    }
}
