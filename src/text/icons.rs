//! Built-in icons drawn as small vector shapes (ADR 0007).
use crate::color::DisplayColor;
use crate::primitive::{Icon, IconKind};
use crate::raster::Surface;
use crate::text::icon;

use embedded_graphics::Drawable;
use embedded_graphics::geometry::Point;
use embedded_graphics::primitives::{
    Polyline, Primitive as _, PrimitiveStyle, Rectangle, StrokeAlignment,
    Triangle,
};

impl IconKind {
    /// Returns the icon drawn for a character of the icon font, if any.
    pub(crate) fn from_char(c: char) -> Option<Self> {
        Some(match c {
            icon::CHECKMARK => IconKind::Checkmark,
            icon::ARROW_DOWN | icon::SCROLL_DOWN => IconKind::Down,
            icon::SCROLL_UP => IconKind::Up,
            icon::SCROLL_LEFT => IconKind::Left,
            icon::SCROLL_RIGHT => IconKind::Right,
            icon::ICED_LOGO => IconKind::Logo,
            _ => return None,
        })
    }
}

/// Draws an [`Icon`] clipped to `clip`.
pub(crate) fn draw<C: DisplayColor>(
    icon: &Icon<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    let size = icon.rect.size.width.min(icon.rect.size.height) as i32;
    let origin = icon.rect.top_left;
    // Maps a point in a 0..=100 box to the icon square.
    let p =
        |x: i32, y: i32| origin + Point::new(x * size / 100, y * size / 100);
    let fill = PrimitiveStyle::with_fill(icon.paint.color);

    surface.set_state(clip, icon.paint.alpha);

    let _ = match icon.kind {
        IconKind::Checkmark => {
            let mut style = PrimitiveStyle::with_stroke(
                icon.paint.color,
                (size as u32 / 6).max(1),
            );
            style.stroke_alignment = StrokeAlignment::Center;

            Polyline::new(&[p(15, 52), p(40, 77), p(85, 25)])
                .into_styled(style)
                .draw(surface)
        }
        IconKind::Down => Triangle::new(p(20, 35), p(80, 35), p(50, 70))
            .into_styled(fill)
            .draw(surface),
        IconKind::Up => Triangle::new(p(20, 65), p(80, 65), p(50, 30))
            .into_styled(fill)
            .draw(surface),
        IconKind::Left => Triangle::new(p(65, 20), p(65, 80), p(30, 50))
            .into_styled(fill)
            .draw(surface),
        IconKind::Right => Triangle::new(p(35, 20), p(35, 80), p(70, 50))
            .into_styled(fill)
            .draw(surface),
        IconKind::Logo => Triangle::new(p(10, 50), p(50, 10), p(90, 50))
            .into_styled(fill)
            .draw(surface)
            .and_then(|()| {
                Triangle::new(p(10, 50), p(50, 90), p(90, 50))
                    .into_styled(fill)
                    .draw(surface)
            }),
    };
}
