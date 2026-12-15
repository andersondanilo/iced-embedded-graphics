//! Replaying the display list into pixel strips.
mod surface;

pub(crate) use surface::Surface;

use crate::color::DisplayColor;
use crate::primitive::{Item, Primitive};
use crate::quad;

/// Draws a single display list [`Item`] into the [`Surface`].
pub(crate) fn draw<C: DisplayColor>(
    item: &Item<C>,
    surface: &mut Surface<'_, C>,
) {
    match &item.primitive {
        Primitive::Quad(q) => quad::draw(q, &item.clip, surface),
    }
}
