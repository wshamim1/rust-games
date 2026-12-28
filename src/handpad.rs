//! Lets the hand stand in for the keyboard or mouse, so that games don't need
//! to know about it. Pinching thumb and index finger is the action button.

use macroquad::prelude::*;

use crate::{Hand, Input, ui};

/// How a game is played by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandStyle {
    /// Away from the middle is a direction; a pinch is Space.
    Stick,
    /// The hand moves the mouse; a pinch is a click.
    Pointer,
    /// The game reads the hand itself.
    Own,
}

/// Gap between the fingertips, compared to the palm, that starts a pinch.
const PINCH_CLOSE: f32 = 0.30;
/// The gap that ends it. Larger, so a pinch doesn't flicker.
const PINCH_OPEN: f32 = 0.50;

/// Distance from the middle that gives a direction, in picture heights.
const STICK_OUT: f32 = 0.16;
/// Distance at which the direction ends again.
const STICK_BACK: f32 = 0.10;

/// Part of the picture that covers the whole screen for the pointer, so the
/// player needn't reach its edges.
const REACH: Rect = Rect::new(0.2, 0.2, 0.6, 0.55);

/// A hand that vanishes for a moment is assumed to be where it was.
const LOST_TIME: f32 = 0.2;

const GREEN: Color = Color::new(0.42, 0.84, 0.50, 1.0);
const RED: Color = Color::new(0.95, 0.38, 0.36, 1.0);

#[derive(Default)]
pub struct HandPad {
    hand: Hand,
    pinched: bool,
    pinch_started: bool,
    /// Current direction, each -1, 0 or 1.
    x: i32,
    y: i32,
    unseen: f32,
    /// Where the hand last pointed, until the mouse is used instead.
    point: Option<Vec2>,
    /// The real mouse last frame.
    mouse: Vec2,
}

/// Direction along one axis. `other` is the distance along the other axis.
fn axis(value: f32, other: f32, current: i32) -> i32 {
    let limit = if current == 0 { STICK_OUT } else { STICK_BACK };
    // Mostly sideways movements shouldn't also count as up or down.
    if value.abs() < limit || value.abs() < 0.5 * other.abs() {
        0
    } else {
        value.signum() as i32
    }
}

fn pointer(pos: Vec2) -> Vec2 {
    let part = (pos - REACH.point()) / REACH.size();
    part.clamp(Vec2::ZERO, Vec2::ONE) * vec2(ui::WIDTH, ui::HEIGHT)
}

impl HandPad {
    /// Adds the hand to this frame's keyboard and mouse input.
    pub fn apply(&mut self, hand: Hand, style: HandStyle, input: &mut Input, dt: f32) {
        self.hand = hand;
        input.hand = hand;
        let was_pinched = self.pinched;
        let (old_x, old_y) = (self.x, self.y);
        match hand {
            Hand::Seen { pos, pinch, .. } => {
                self.unseen = 0.0;
                // Keep the last answer when the fingertips can't be seen.
                if let Some(gap) = pinch {
                    let limit = if self.pinched { PINCH_OPEN } else { PINCH_CLOSE };
                    self.pinched = gap < limit;
                }
                let away = (pos - 0.5) * vec2(4.0 / 3.0, 1.0);
                self.x = axis(away.x, away.y, self.x);
                self.y = axis(away.y, away.x, self.y);
            }
            Hand::Missing if self.unseen < LOST_TIME => self.unseen += dt,
            _ => {
                self.pinched = false;
                (self.x, self.y) = (0, 0);
            }
        }
        self.pinch_started = self.pinched && !was_pinched;

        match style {
            HandStyle::Stick => {
                input.left |= self.x < 0;
                input.right |= self.x > 0;
                input.up |= self.y < 0;
                input.down |= self.y > 0;
                input.left_pressed |= self.x < 0 && old_x >= 0;
                input.right_pressed |= self.x > 0 && old_x <= 0;
                input.up_pressed |= self.y < 0 && old_y >= 0;
                input.down_pressed |= self.y > 0 && old_y <= 0;
                input.fire |= self.pinched;
                input.fire_pressed |= self.pinch_started;
            }
            HandStyle::Pointer => {
                let clicked = input.click || input.right_click;
                let moved = input.mouse != self.mouse;
                self.mouse = input.mouse;
                match hand {
                    // A real click happens where the mouse is.
                    _ if clicked => self.point = None,
                    Hand::Seen { pos, .. } => self.point = Some(pointer(pos)),
                    // Losing sight of the hand must not make the pointer jump.
                    Hand::Missing if !moved => {}
                    _ => self.point = None,
                }
                if let Some(point) = self.point {
                    input.mouse = point;
                    input.click = self.pinch_started;
                    input.mouse_down |= self.pinched;
                }
            }
            HandStyle::Own => {}
        }
    }

    /// Whether a pinch began this frame.
    pub fn pinch_started(&self) -> bool {
        self.pinch_started
    }

    /// Shows what the camera makes of the hand.
    pub fn draw(&self, style: HandStyle) {
        if style == HandStyle::Own || self.hand == Hand::Off {
            return;
        }
        let message = match self.hand {
            Hand::Starting => Some(("Starting the camera...", ui::TEXT)),
            Hand::Missing if self.unseen >= LOST_TIME => {
                Some(("Show your hand to the camera", ui::ACCENT))
            }
            Hand::Failed(reason) => Some((reason, RED)),
            _ => None,
        };
        if let Some((message, color)) = message {
            let w = ui::text_width(message, 20.0) + 24.0;
            let (x, y) = ((ui::WIDTH - w) / 2.0, ui::HEIGHT - 34.0);
            draw_rectangle(x, y, w, 28.0, Color::new(0.02, 0.02, 0.05, 0.9));
            ui::text(message, x + 12.0, y + 19.0, 20.0, color);
            return;
        }
        let Hand::Seen { pos, .. } = self.hand else {
            return;
        };
        let color = if self.pinched { GREEN } else { ui::ACCENT };
        if style == HandStyle::Pointer {
            let p = pointer(pos);
            draw_circle_lines(p.x, p.y, 13.0, 3.0, color);
            draw_circle(p.x, p.y, if self.pinched { 8.0 } else { 3.0 }, color);
            return;
        }
        // A small joystick in the corner.
        let r = Rect::new(8.0, ui::HEIGHT - 80.0, 96.0, 72.0);
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.02, 0.02, 0.05, 0.6));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, ui::MUTED);
        let middle = r.center();
        let gate = STICK_OUT * r.h;
        draw_rectangle_lines(
            middle.x - gate,
            middle.y - gate,
            2.0 * gate,
            2.0 * gate,
            2.0,
            ui::MUTED,
        );
        let p = r.point() + pos.clamp(Vec2::ZERO, Vec2::ONE) * r.size();
        draw_circle(p.x, p.y, if self.pinched { 8.0 } else { 5.0 }, color);
        let dir = vec2(self.x as f32, self.y as f32);
        if dir != Vec2::ZERO {
            draw_line(middle.x, middle.y, p.x, p.y, 2.0, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn seen(x: f32, y: f32, gap: f32) -> Hand {
        Hand::Seen {
            pos: vec2(x, y),
            time: 0.0,
            pinch: Some(gap),
        }
    }

    fn frame(pad: &mut HandPad, hand: Hand, style: HandStyle) -> Input {
        let mut input = Input::default();
        pad.apply(hand, style, &mut input, DT);
        input
    }

    #[test]
    fn stick_presses_once_and_holds() {
        let mut pad = HandPad::default();
        let stick = HandStyle::Stick;
        let i = frame(&mut pad, seen(0.5, 0.5, 1.0), stick);
        assert!(!i.left && !i.right && !i.up && !i.down);
        let i = frame(&mut pad, seen(0.8, 0.55, 1.0), stick);
        assert!(i.right && i.right_pressed && !i.down);
        let i = frame(&mut pad, seen(0.8, 0.55, 1.0), stick);
        assert!(i.right && !i.right_pressed);
        // Straight from right to up, without stopping in the middle.
        let i = frame(&mut pad, seen(0.5, 0.2, 1.0), stick);
        assert!(i.up && i.up_pressed && !i.right);
    }

    #[test]
    fn a_trembling_hand_at_the_edge_presses_once() {
        let mut pad = HandPad::default();
        let presses = (0..40)
            .filter(|i| {
                let x = 0.63 + if i % 2 == 0 { 0.01 } else { -0.02 };
                frame(&mut pad, seen(x, 0.5, 1.0), HandStyle::Stick).right_pressed
            })
            .count();
        assert_eq!(presses, 1);
    }

    #[test]
    fn a_pinch_fires_once_until_opened() {
        let mut pad = HandPad::default();
        let fires: Vec<bool> = [1.0, 0.2, 0.4, 0.2, 0.7, 0.4, 0.2]
            .map(|gap| frame(&mut pad, seen(0.5, 0.5, gap), HandStyle::Stick).fire_pressed)
            .to_vec();
        assert_eq!(fires, [false, true, false, false, false, false, true]);
    }

    #[test]
    fn a_short_loss_is_ignored_and_a_long_one_lets_go() {
        let mut pad = HandPad::default();
        frame(&mut pad, seen(0.9, 0.5, 0.1), HandStyle::Stick);
        let i = frame(&mut pad, Hand::Missing, HandStyle::Stick);
        assert!(i.right && i.fire && !i.fire_pressed);
        for _ in 0..30 {
            frame(&mut pad, Hand::Missing, HandStyle::Stick);
        }
        let i = frame(&mut pad, Hand::Missing, HandStyle::Stick);
        assert!(!i.right && !i.fire);
    }

    #[test]
    fn pointer_covers_the_screen_and_clicks() {
        let mut pad = HandPad::default();
        let corner = frame(&mut pad, seen(0.1, 0.1, 1.0), HandStyle::Pointer);
        assert_eq!(corner.mouse, Vec2::ZERO);
        let far = frame(&mut pad, seen(0.9, 0.9, 0.1), HandStyle::Pointer);
        assert_eq!(far.mouse, vec2(ui::WIDTH, ui::HEIGHT));
        assert!(far.click && !far.fire_pressed);
    }

    #[test]
    fn the_pointer_stays_when_the_hand_is_lost_until_the_mouse_moves() {
        let mut pad = HandPad::default();
        let there = frame(&mut pad, seen(0.5, 0.4, 1.0), HandStyle::Pointer).mouse;
        for _ in 0..60 {
            let i = frame(&mut pad, Hand::Missing, HandStyle::Pointer);
            assert_eq!(i.mouse, there);
        }
        let mut input = Input {
            mouse: vec2(9.0, 9.0),
            ..Default::default()
        };
        pad.apply(Hand::Missing, HandStyle::Pointer, &mut input, DT);
        assert_eq!(input.mouse, vec2(9.0, 9.0));
    }

    #[test]
    fn keyboard_and_mouse_still_work_with_the_camera_on() {
        let mut pad = HandPad::default();
        let mut input = Input {
            left: true,
            click: true,
            mouse: vec2(5.0, 6.0),
            ..Default::default()
        };
        pad.apply(seen(0.5, 0.5, 1.0), HandStyle::Pointer, &mut input, DT);
        assert!(input.left && input.click);
        assert_eq!(input.mouse, vec2(5.0, 6.0));
    }
}
