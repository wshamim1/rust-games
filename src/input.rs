use macroquad::prelude::*;

use crate::{Hand, ui};

/// Keyboard and mouse state for one frame. Games take this instead of reading
/// the devices directly, so their logic can be tested without a window.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    // Held down
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub fire: bool,
    pub mouse_down: bool,
    // Pressed this frame
    pub left_pressed: bool,
    pub right_pressed: bool,
    pub up_pressed: bool,
    pub down_pressed: bool,
    pub fire_pressed: bool,
    pub flag_pressed: bool,
    pub click: bool,
    pub right_click: bool,
    /// Mouse position on the virtual canvas.
    pub mouse: Vec2,
    /// The player's hand, if the game uses the camera.
    pub hand: Hand,
}

impl Input {
    /// Reads arrow keys or WASD, space, F and the mouse. The camera is separate
    /// because it only runs when asked for.
    pub fn read() -> Self {
        let held = |a, b| is_key_down(a) || is_key_down(b);
        let pressed = |a, b| is_key_pressed(a) || is_key_pressed(b);
        Self {
            left: held(KeyCode::Left, KeyCode::A),
            right: held(KeyCode::Right, KeyCode::D),
            up: held(KeyCode::Up, KeyCode::W),
            down: held(KeyCode::Down, KeyCode::S),
            fire: is_key_down(KeyCode::Space),
            mouse_down: is_mouse_button_down(MouseButton::Left),
            left_pressed: pressed(KeyCode::Left, KeyCode::A),
            right_pressed: pressed(KeyCode::Right, KeyCode::D),
            up_pressed: pressed(KeyCode::Up, KeyCode::W),
            down_pressed: pressed(KeyCode::Down, KeyCode::S),
            fire_pressed: is_key_pressed(KeyCode::Space),
            flag_pressed: is_key_pressed(KeyCode::F),
            click: is_mouse_button_pressed(MouseButton::Left),
            right_click: is_mouse_button_pressed(MouseButton::Right),
            mouse: ui::to_canvas(mouse_position().into()),
            hand: Hand::Off,
        }
    }
}
