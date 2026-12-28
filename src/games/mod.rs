pub mod asteroids;
pub mod basketball;
pub mod blocks;
pub mod bowling;
pub mod breakout;
pub mod connect4;
pub mod crates;
pub mod crossing;
pub mod flappy;
pub mod invaders;
pub mod lander;
pub mod minesweeper;
pub mod missiles;
pub mod muncher;
pub mod pong;
pub mod reversi;
pub mod snake;
pub mod twenty48;

use crate::Game;

/// A menu entry. Add a game here to make it playable.
pub struct Entry {
    pub name: &'static str,
    pub tagline: &'static str,
    pub controls: &'static str,
    pub start: fn() -> Box<dyn Game>,
}

pub const ALL: [Entry; 18] = [
    Entry {
        name: "Snake",
        tagline: "Eat, grow, don't bite",
        controls: "Arrows or WASD to turn",
        start: || Box::new(snake::Snake::new()),
    },
    Entry {
        name: "Breakout",
        tagline: "Clear every brick",
        controls: "Left / Right to move, Space to launch",
        start: || Box::new(breakout::Breakout::new()),
    },
    Entry {
        name: "Blocks",
        tagline: "Stack pieces, clear lines",
        controls: "Left / Right move, Up rotate, Down soft drop, Space hard drop",
        start: || Box::new(blocks::Blocks::new()),
    },
    Entry {
        name: "Asteroids",
        tagline: "Blast the space rocks",
        controls: "Left / Right turn, Up thrust, Space fire",
        start: || Box::new(asteroids::Asteroids::new()),
    },
    Entry {
        name: "Invaders",
        tagline: "Stop the alien landing",
        controls: "Left / Right to move, Space to fire",
        start: || Box::new(invaders::Invaders::new()),
    },
    Entry {
        name: "Pong",
        tagline: "First to seven wins",
        controls: "Up / Down to move",
        start: || Box::new(pong::Pong::new()),
    },
    Entry {
        name: "2048",
        tagline: "Merge tiles to reach 2048",
        controls: "Arrows or WASD to slide all tiles",
        start: || Box::new(twenty48::Twenty48::new()),
    },
    Entry {
        name: "Minesweeper",
        tagline: "Clear the minefield",
        controls: "Click or Space to dig, right-click or F to flag",
        start: || Box::new(minesweeper::Minesweeper::new()),
    },
    Entry {
        name: "Muncher",
        tagline: "Eat dots, dodge ghosts",
        controls: "Arrows or WASD to turn; big dots let you eat ghosts",
        start: || Box::new(muncher::Muncher::new()),
    },
    Entry {
        name: "Crossing",
        tagline: "Cross the road and river",
        controls: "Arrows or WASD to hop; ride the logs to all five homes",
        start: || Box::new(crossing::Crossing::new()),
    },
    Entry {
        name: "Flappy",
        tagline: "Fly through the gaps",
        controls: "Space, Up or click to flap",
        start: || Box::new(flappy::Flappy::new()),
    },
    Entry {
        name: "Connect Four",
        tagline: "Outsmart the computer",
        controls: "Left / Right to choose, Space or click to drop",
        start: || Box::new(connect4::ConnectFour::new()),
    },
    Entry {
        name: "Crates",
        tagline: "Push crates onto targets",
        controls: "Arrows or WASD to push, Space to undo, F to restart the level",
        start: || Box::new(crates::Crates::new()),
    },
    Entry {
        name: "Lander",
        tagline: "Touch down gently",
        controls: "Left / Right to tilt, Up for thrust; land slow and upright",
        start: || Box::new(lander::Lander::new()),
    },
    Entry {
        name: "Missiles",
        tagline: "Defend the six cities",
        controls: "Mouse or Arrows to aim, click or Space to fire",
        start: || Box::new(missiles::Missiles::new()),
    },
    Entry {
        name: "Reversi",
        tagline: "Trap and flip discs",
        controls: "Arrows to choose, Space or click to place a disc",
        start: || Box::new(reversi::Reversi::new()),
    },
    Entry {
        name: "Bowling",
        tagline: "Throw with your hand",
        controls: "Flick the mouse up, press Space, or press C and swing your hand",
        start: || Box::new(bowling::Bowling::new()),
    },
    Entry {
        name: "Basketball",
        tagline: "Beat the buzzer",
        controls: "Flick the mouse up, hold and release Space, or C and swing your hand",
        start: || Box::new(basketball::Basketball::new()),
    },
];
