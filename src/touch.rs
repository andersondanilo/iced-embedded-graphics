//! Touch input from polled touch controllers.
use iced_core::touch::{self, Finger};
use iced_core::{Event, Point};

/// Turns polled touch samples into iced touch [`Event`]s.
///
/// Most small touch controllers (CST816, FT6236, XPT2046...) are polled:
/// each read says whether a finger is down and where. Feed every read to
/// [`TouchTracker::update`] and queue the returned event, e.g. with
/// `Instance::queue_event`. Only one finger is tracked.
///
/// ```rust
/// # use iced_embedded_graphics::TouchTracker;
/// # use iced_embedded_graphics::core::Point;
/// # /// A touch controller driver, e.g. for a CST816.
/// # struct Touch;
/// # impl Touch { fn read(&mut self) -> Option<(u16, u16)> { Some((10, 20)) } }
/// # let mut touch = Touch;
/// # let mut tracker = TouchTracker::new();
/// # let mut events = Vec::new();
/// let sample = touch.read().map(|(x, y)| Point::new(x as f32, y as f32));
///
/// if let Some(event) = tracker.update(sample) {
///     // instance.queue_event(event);
/// #   events.push(event);
/// }
/// # assert_eq!(events.len(), 1);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TouchTracker {
    position: Option<Point>,
}

impl TouchTracker {
    /// Creates a [`TouchTracker`] with no finger down.
    pub const fn new() -> Self {
        Self { position: None }
    }

    /// Returns the position of the finger, if it is down.
    pub fn position(&self) -> Option<Point> {
        self.position
    }

    /// Updates the tracker with a new sample (`None` when no finger is
    /// down) and returns the resulting event, if any:
    /// [`FingerPressed`](touch::Event::FingerPressed) when a finger touches,
    /// [`FingerMoved`](touch::Event::FingerMoved) when it moves by a pixel
    /// or more, and [`FingerLifted`](touch::Event::FingerLifted) at its last
    /// position when it is lifted.
    pub fn update(&mut self, sample: Option<Point>) -> Option<Event> {
        let id = Finger(0);

        let event = match (self.position, sample) {
            (None, Some(position)) => {
                touch::Event::FingerPressed { id, position }
            }
            (Some(previous), Some(position)) => {
                if libm::fabsf(position.x - previous.x) < 1.0
                    && libm::fabsf(position.y - previous.y) < 1.0
                {
                    return None;
                }

                touch::Event::FingerMoved { id, position }
            }
            (Some(position), None) => {
                touch::Event::FingerLifted { id, position }
            }
            (None, None) => return None,
        };

        self.position = sample;

        Some(Event::Touch(event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_move_lift() {
        let mut tracker = TouchTracker::new();
        let id = Finger(0);
        let a = Point::new(10.0, 20.0);
        let b = Point::new(12.0, 20.0);

        assert_eq!(tracker.update(None), None);
        assert_eq!(
            tracker.update(Some(a)),
            Some(Event::Touch(touch::Event::FingerPressed {
                id,
                position: a
            }))
        );
        assert_eq!(tracker.update(Some(Point::new(10.4, 20.3))), None);
        assert_eq!(
            tracker.update(Some(b)),
            Some(Event::Touch(touch::Event::FingerMoved { id, position: b }))
        );
        assert_eq!(tracker.position(), Some(b));
        assert_eq!(
            tracker.update(None),
            Some(Event::Touch(touch::Event::FingerLifted { id, position: b }))
        );
        assert_eq!(tracker.update(None), None);
    }
}
