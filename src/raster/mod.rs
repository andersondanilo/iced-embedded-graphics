//! Replaying the display list into pixel strips.
#[cfg(feature = "canvas")]
pub(crate) mod polygon;
mod surface;

pub(crate) use surface::Surface;

use crate::color::DisplayColor;
use crate::primitive::{Item, Primitive, TextRun};

use crate::quad;
use crate::text::icons;
use embedded_graphics::Drawable;
use embedded_graphics::mono_font::MonoTextStyleBuilder;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::{Baseline, Text};

/// Draws a single display list [`Item`] into the [`Surface`].
pub(crate) fn draw<C: DisplayColor>(
    item: &Item<C>,
    surface: &mut Surface<'_, C>,
) {
    match &item.primitive {
        Primitive::Quad(q) => quad::draw(q, &item.clip, surface),
        Primitive::Text(run) => draw_text(run, &item.clip, surface),
        Primitive::Icon(icon) => icons::draw(icon, &item.clip, surface),
        #[cfg(feature = "image")]
        Primitive::Image(image) => {
            crate::image::draw(image, &item.clip, surface);
        }
        #[cfg(feature = "canvas")]
        Primitive::Polygon(polygon) => {
            polygon::draw(polygon, &item.clip, surface);
        }
    }
}

fn draw_text<C: DisplayColor>(
    run: &TextRun<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    let mut style = MonoTextStyleBuilder::new()
        .font(run.font)
        .text_color(run.paint.color);

    if run.underline {
        style = style.underline();
    }

    if run.strikethrough {
        style = style.strikethrough();
    }

    surface.set_state(clip, run.paint.alpha);

    let _ = Text::with_baseline(
        &run.content[run.start as usize..run.end as usize],
        run.origin,
        style.build(),
        Baseline::Top,
    )
    .draw(surface);
}
