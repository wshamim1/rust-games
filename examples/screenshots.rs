//! Plays each game with random input for a few seconds and saves a picture of
//! it to `screenshots/`. Run with `cargo run --example screenshots`.

use macroquad::prelude::*;
use rust_games::{Hand, Input, Status, games, menu, scores::HighScores, ui};

const DT: f32 = 1.0 / 60.0;

fn random_input(time: f32) -> Input {
    let chance = |percent: i32| rand::gen_range(0, 100) < percent;
    Input {
        left: chance(40),
        right: chance(40),
        up: chance(30),
        down: chance(30),
        fire: chance(50),
        left_pressed: chance(4),
        right_pressed: chance(4),
        up_pressed: chance(4),
        down_pressed: chance(4),
        fire_pressed: chance(3),
        flag_pressed: chance(1),
        // Sweep the mouse around for games that follow it.
        mouse: vec2(
            400.0 + 300.0 * (time * 5.0).sin(),
            320.0 + 160.0 * (time * 6.7).sin(),
        ),
        ..Default::default()
    }
}

fn window() -> Conf {
    Conf {
        window_title: "Screenshots".to_owned(),
        window_width: 800,
        window_height: 600,
        sample_count: 4,
        ..Default::default()
    }
}

/// Draws a scene and saves it as a PNG.
async fn save(name: &str, draw: impl Fn()) {
    // The first frames can be blank while the window opens.
    for _ in 0..5 {
        next_frame().await;
        ui::begin_frame();
        draw();
        ui::end_frame();
    }
    let path = format!("screenshots/{}.png", name.to_lowercase().replace(' ', "-"));
    get_screen_data().export_png(&path);
    println!("saved {path}");
}

#[macroquad::main(window)]
async fn main() {
    rand::srand(7);
    std::fs::create_dir_all("screenshots").expect("create screenshots folder");
    // An empty path means no saved scores, so yours stay out of the picture.
    let scores = HighScores::load("");
    save("menu", || menu::draw(0, &scores, None, Hand::Off)).await;
    for entry in &games::ALL {
        let mut game = (entry.start)();
        // Start over if the random player loses.
        for frame in 0..60 * 8 {
            game.update(&random_input(frame as f32 * DT), DT);
            if game.status() != Status::Playing {
                game = (entry.start)();
            }
        }
        save(entry.name, || {
            game.draw();
            ui::top_bar(entry.name, &game.info(), game.score(), game.score());
        })
        .await;
    }
}
