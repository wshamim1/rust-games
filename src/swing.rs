//! Throwing by swinging a hand or flicking the mouse upwards.

use std::collections::VecDeque;

use macroquad::prelude::*;

use crate::{Hand, Input, ui};

// Swings are measured in screen or picture heights per second.
const MOUSE_MIN: f32 = 0.5;
const MOUSE_FULL: f32 = 3.0;
const HAND_MIN: f32 = 0.7;
const HAND_FULL: f32 = 3.0;
/// Shortest upward hand movement that counts as a throw.
const HAND_RISE: f32 = 0.15;
/// How long the hand must be still before a throw.
const HAND_STILL: f32 = 0.35;
/// Fast hands blur and vanish, so a swing that disappears still counts.
const HAND_LOST: f32 = 0.12;

const RED: Color = Color::new(0.93, 0.30, 0.34, 1.0);
const GREEN: Color = Color::new(0.42, 0.84, 0.50, 1.0);

/// A finished upward swing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    /// From 0 to 1.
    pub power: f32,
    /// Sideways distance per distance up; negative is left.
    pub lean: f32,
}

fn lean(dir: Vec2) -> f32 {
    dir.x / (-dir.y).max(0.01)
}

/// Recent positions of the mouse or hand.
#[derive(Default)]
struct Trail(VecDeque<(f32, Vec2)>);

impl Trail {
    fn push(&mut self, time: f32, pos: Vec2) {
        self.0.push_back((time, pos));
        while self.0.front().is_some_and(|(t, _)| time - t > 0.5) {
            self.0.pop_front();
        }
    }

    /// The oldest position at most `span` seconds before the newest.
    fn since(&self, span: f32) -> Option<(f32, Vec2)> {
        let (now, _) = *self.0.back()?;
        self.0.iter().copied().find(|(t, _)| now - t <= span)
    }

    /// Average velocity over the last `span` seconds.
    fn velocity(&self, span: f32) -> Vec2 {
        match (self.since(span), self.0.back()) {
            (Some((t0, p0)), Some(&(t1, p1))) if t1 > t0 => (p1 - p0) / (t1 - t0),
            _ => Vec2::ZERO,
        }
    }
}

/// Recognises a throw with the mouse: hold the button, move up and let go.
#[derive(Default)]
pub struct Flick {
    /// Set while the button is held.
    drag: Option<Trail>,
}

impl Flick {
    /// Call every frame. Returns the swing when the button is let go.
    pub fn update(&mut self, input: &Input, time: f32) -> Option<Swing> {
        if input.click {
            self.drag = Some(Trail::default());
        }
        let trail = self.drag.as_mut()?;
        trail.push(time, input.mouse / ui::HEIGHT);
        if input.mouse_down {
            return None;
        }
        let vel = trail.velocity(0.12);
        self.drag = None;
        (-vel.y > MOUSE_MIN).then(|| Swing {
            power: ((-vel.y - MOUSE_MIN) / (MOUSE_FULL - MOUSE_MIN)).clamp(0.0, 1.0),
            lean: lean(vel),
        })
    }

    pub fn is_held(&self) -> bool {
        self.drag.is_some()
    }

    /// Held but not moving up yet, so the mouse sets where to throw from.
    pub fn is_aiming(&self) -> bool {
        let still = |trail: &Trail| -trail.velocity(0.12).y < MOUSE_MIN;
        self.drag.as_ref().is_some_and(still)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Gesture {
    /// Waiting for the hand to be low and still.
    #[default]
    Waiting,
    Ready,
    Swinging {
        start: Vec2,
        end: Vec2,
        peak: f32,
    },
}

/// Recognises an underarm throw: hold the hand low, then swing it up.
#[derive(Default)]
pub struct HandSwing {
    trail: Trail,
    gesture: Gesture,
    still_since: Option<f32>,
    /// Time since the hand was last seen.
    unseen: f32,
}

impl HandSwing {
    /// Call every frame. Returns the swing when it ends.
    pub fn update(&mut self, hand: Hand, dt: f32) -> Option<Swing> {
        self.unseen += dt;
        if let Hand::Seen { pos, time, .. } = hand {
            // The camera is slower than the game, so pictures repeat.
            if self.trail.0.back().is_none_or(|&(t, _)| t != time) {
                self.unseen = 0.0;
                // Pictures are wider than high; use the same unit both ways.
                return self.moved(vec2(pos.x * 4.0 / 3.0, pos.y), time);
            }
        }
        match self.gesture {
            Gesture::Swinging { .. } if self.unseen > HAND_LOST => self.release(),
            _ if self.unseen > 1.0 => {
                self.reset();
                None
            }
            _ => None,
        }
    }

    fn moved(&mut self, pos: Vec2, time: f32) -> Option<Swing> {
        self.trail.push(time, pos);
        let vel = self.trail.velocity(0.2);
        let up = -vel.y;
        match self.gesture {
            Gesture::Waiting => {
                if pos.y < 0.5 || vel.length() > 0.35 {
                    self.still_since = None;
                } else if time - *self.still_since.get_or_insert(time) >= HAND_STILL {
                    self.gesture = Gesture::Ready;
                }
            }
            Gesture::Ready if up > HAND_MIN => {
                let start = self.trail.since(0.2).map_or(pos, |(_, p)| p);
                self.gesture = Gesture::Swinging {
                    start,
                    end: pos,
                    peak: up,
                };
            }
            // Raised slowly: not a throw.
            Gesture::Ready if pos.y < 0.35 => self.reset(),
            Gesture::Ready => {}
            Gesture::Swinging { start, end, peak } => {
                let slowing = up < 0.6 * peak;
                self.gesture = Gesture::Swinging {
                    start,
                    end: if pos.y < end.y { pos } else { end },
                    peak: peak.max(up),
                };
                if slowing || pos.y < 0.1 {
                    return self.release();
                }
            }
        }
        None
    }

    fn release(&mut self) -> Option<Swing> {
        let gesture = self.gesture;
        self.reset();
        match gesture {
            Gesture::Swinging { start, end, peak } if start.y - end.y >= HAND_RISE => Some(Swing {
                power: ((peak - HAND_MIN) / (HAND_FULL - HAND_MIN)).clamp(0.0, 1.0),
                lean: lean(end - start),
            }),
            _ => None,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether the hand is on its way up, so aiming should stop.
    pub fn is_swinging(&self) -> bool {
        matches!(self.gesture, Gesture::Swinging { .. })
    }

    /// What the player should do next, or `None` if the camera is off.
    pub fn hint(&self, hand: Hand) -> Option<(&'static str, Color)> {
        Some(match (hand, self.gesture) {
            (Hand::Off, _) => return None,
            (Hand::Starting, _) => ("Starting the camera...", ui::MUTED),
            (Hand::Failed(reason), _) => (reason, RED),
            (_, Gesture::Ready) => ("Swing your hand up to throw!", GREEN),
            (_, Gesture::Swinging { .. }) => ("", GREEN),
            (Hand::Missing, _) => ("Show your hand to the camera", ui::ACCENT),
            (Hand::Seen { .. }, _) => ("Hold your hand low and still", ui::ACCENT),
        })
    }

    /// Shows where the camera sees the hand.
    pub fn draw(&self, hand: Hand, corner: Vec2) {
        if matches!(hand, Hand::Off | Hand::Failed(_)) {
            return;
        }
        let r = Rect::new(corner.x, corner.y, 128.0, 96.0);
        draw_rectangle(r.x, r.y, r.w, r.h, ui::PANEL);
        // Hold the hand in the lower half to get ready.
        draw_rectangle(r.x, r.y + r.h / 2.0, r.w, r.h / 2.0, ui::LINE);
        let ready = self.gesture != Gesture::Waiting;
        let color = if ready { GREEN } else { ui::ACCENT };
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 4.0, color);
        if let Hand::Seen { pos, .. } = hand {
            let p = corner + pos.clamp(Vec2::ZERO, Vec2::ONE) * r.size();
            draw_circle(p.x, p.y, 8.0, color);
        }
        ui::text("C: next camera / off", r.x, r.bottom() + 18.0, 16.0, ui::MUTED);
    }
}
