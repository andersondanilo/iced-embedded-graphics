//! Touch and left mouse button events, seen the same way.
use iced_core::{Event, Point, mouse, touch};

/// The position of a touch or left button event, and whether it is a
/// press, a move or a release.
pub(crate) enum Pointer {
    Pressed(Point),
    Moved(Point),
    Released(Option<Point>),
}

pub(crate) fn pointer(event: &Event, cursor: mouse::Cursor) -> Option<Pointer> {
    Some(match event {
        Event::Touch(touch::Event::FingerPressed { position, .. }) => {
            Pointer::Pressed(*position)
        }
        Event::Touch(touch::Event::FingerMoved { position, .. }) => {
            Pointer::Moved(*position)
        }
        Event::Touch(touch::Event::FingerLifted { position, .. }) => {
            Pointer::Released(Some(*position))
        }
        Event::Touch(touch::Event::FingerLost { .. }) => {
            Pointer::Released(None)
        }
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
            Pointer::Pressed(cursor.position()?)
        }
        Event::Mouse(mouse::Event::CursorMoved { position }) => {
            Pointer::Moved(*position)
        }
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Pointer::Released(cursor.position())
        }
        _ => return None,
    })
}
