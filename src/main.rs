use macroquad::prelude::*;
use rust_games::{
    Game, Hand, HandStyle, Input, Status, games, hand::HandCamera, handpad::HandPad, menu,
    scores::HighScores, ui,
};

/// Longest step passed to a game, so a stalled window can't cause a huge jump.
const MAX_DT: f32 = 0.05;

/// Time before a pinch can restart a finished game, so that one made while
/// playing doesn't.
const RESTART_DELAY: f32 = 1.0;

/// Hand control: the camera in use, if any, and what it does.
#[derive(Default)]
struct HandControl {
    camera: Option<(usize, HandCamera)>,
    pad: HandPad,
}

impl HandControl {
    /// Goes to the next camera, or turns it off after the last one.
    fn switch(&mut self) {
        let next = self.camera.take().map_or(0, |(i, _)| i + 1);
        if next < HandCamera::count() {
            self.camera = Some((next, HandCamera::start(next)));
        }
    }

    fn hand(&self) -> Hand {
        self.camera.as_ref().map_or(Hand::Off, |(_, c)| c.hand())
    }

    fn number(&self) -> Option<usize> {
        self.camera.as_ref().map(|(i, _)| *i)
    }
}

struct Session {
    entry: &'static games::Entry,
    game: Box<dyn Game>,
    paused: bool,
    new_best: bool,
    /// Time since the game ended.
    over: f32,
}

impl Session {
    fn new(entry: &'static games::Entry) -> Self {
        Self {
            entry,
            game: (entry.start)(),
            paused: false,
            new_best: false,
            over: 0.0,
        }
    }

    fn update(&mut self, input: &Input, pinch: bool, dt: f32, scores: &mut HighScores) {
        if self.game.status() != Status::Playing {
            self.over += dt;
            if is_key_pressed(KeyCode::Enter) || (pinch && self.over > RESTART_DELAY) {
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
        self.game.update(input, dt);
        if self.game.status() != Status::Playing {
            self.new_best = scores.record(self.entry.name, self.game.score());
        }
    }

    fn draw(&self, scores: &HighScores, by_hand: bool) {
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
        let hint = if by_hand {
            "Pinch or Enter to play again   Esc for menu"
        } else {
            "Enter to play again   Esc for menu"
        };
        ui::overlay(title, hint);
    }
}

/// Handles menu keys. Returns the game to start, if one was picked.
fn update_menu(selected: &mut usize, input: &Input) -> Option<&'static games::Entry> {
    *selected = menu::step(*selected, input);
    if is_key_pressed(KeyCode::Tab) || (input.click && menu::on_page_button(input.mouse)) {
        *selected = menu::next_page(*selected);
        return None;
    }
    let pointed = menu::card_at(input.mouse, *selected);
    if let (Hand::Seen { .. }, Some(i)) = (input.hand, pointed) {
        *selected = i;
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
    let clicked = pointed.filter(|_| input.click);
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
    let mut control = HandControl::default();

    loop {
        let dt = get_frame_time().min(MAX_DT);
        let mut input = Input::read();
        let on_button = session.is_none() && input.click && menu::on_hand_button(input.mouse);
        if is_key_pressed(KeyCode::C) || on_button {
            control.switch();
        }
        let style = match &session {
            Some(s) => s.game.hand_style(),
            None => HandStyle::Pointer,
        };
        control.pad.apply(control.hand(), style, &mut input, dt);

        let escape = is_key_pressed(KeyCode::Escape);
        if let Some(s) = &mut session {
            if escape {
                scores.record(s.entry.name, s.game.score());
                session = None;
            } else {
                s.update(&input, control.pad.pinch_started(), dt, &mut scores);
            }
        } else if escape {
            return;
        } else {
            session = update_menu(&mut selected, &input).map(Session::new);
        }

        ui::begin_frame();
        match &session {
            Some(s) => s.draw(&scores, control.camera.is_some()),
            None => menu::draw(selected, &scores, control.number(), input.hand),
        }
        control.pad.draw(style);
        ui::end_frame();
        next_frame().await;
    }
}
