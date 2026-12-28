//! A small arcade of classic games. Each game implements [`Game`]; the binary
//! provides the menu, pausing, high scores and the main loop.

pub mod games;
pub mod hand;
pub mod handpad;
pub mod input;
pub mod menu;
pub mod scores;
pub mod swing;
pub mod ui;

pub use hand::Hand;
pub use handpad::HandStyle;
pub use input::Input;

/// Whether a game is still running or has finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Playing,
    Lost,
    Won,
    Draw,
}

/// A game drawn in the virtual play area described in [`ui`].
pub trait Game {
    /// Advance the game by `dt` seconds. Only called while `status` is `Playing`.
    fn update(&mut self, input: &Input, dt: f32);
    fn draw(&self);
    fn score(&self) -> u32;
    fn status(&self) -> Status;
    /// Extra text for the top bar, such as lives or level.
    fn info(&self) -> String;
    /// How the game is played when the camera follows the player's hand.
    fn hand_style(&self) -> HandStyle {
        HandStyle::Stick
    }
}
