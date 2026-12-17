//! Replaying the display list into pixel strips.
pub(crate) mod polygon;
mod surface;

pub(crate) use surface::{Scratch, Surface};

use crate::color::{DisplayColor, Source, mul_u8};
use crate::primitive::{Item, Primitive, TextRun};
use crate::text::{Face, GrayFont};

use crate::quad;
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
        #[cfg(feature = "image")]
        Primitive::Image(image) => {
            crate::image::draw(image, &item.clip, surface);
        }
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
    let text = &run.content[run.start as usize..run.end as usize];

    surface.set_state(clip, run.paint.alpha);

    match run.face {
        Face::Mono(font) => {
            let mut style = MonoTextStyleBuilder::new()
                .font(font)
                .text_color(run.paint.color);

            if run.underline {
                style = style.underline();
            }

            if run.strikethrough {
                style = style.strikethrough();
            }

            let _ = Text::with_baseline(
                text,
                run.origin,
                style.build(),
                Baseline::Top,
            )
            .draw(surface);
        }
        Face::Gray(font) => draw_gray(font, run, text, surface),
    }
}

/// Draws text with an anti-aliased [`GrayFont`], blending each glyph pixel
/// with its 4-bit coverage.
fn draw_gray<C: DisplayColor>(
    font: &GrayFont,
    run: &TextRun<C>,
    text: &str,
    surface: &mut Surface<'_, C>,
) {
    let clip = surface.clip();

    if clip.size.width == 0 || clip.size.height == 0 {
        return;
    }

    let clip_top = clip.top_left.y;
    let clip_bottom = clip_top + clip.size.height as i32;
    let clip_right = clip.top_left.x + clip.size.width as i32;
    let baseline = run.origin.y + i32::from(font.ascent());
    let color = run.paint.color;
    let source = Source::new(color);
    // The opacity of each 4-bit coverage.
    let alpha = surface.alpha();
    let alphas: [u8; 16] =
        core::array::from_fn(|coverage| mul_u8(alpha, coverage as u8 * 17));
    // The pen is only needed after the clip to end the lines.
    let lines = run.underline || run.strikethrough;
    let mut pen = run.origin.x;

    for c in text.chars() {
        // Glyphs start at most 128 pixels before the pen (`left` is an
        // `i8`): the rest of the run is right of the clip.
        if !lines && pen - 128 >= clip_right {
            break;
        }

        let glyph = font.glyph(c);
        let width = i32::from(glyph.width);
        let x0 = pen + i32::from(glyph.left);
        let y0 = baseline - i32::from(glyph.top);

        pen += i32::from(glyph.advance);

        // The rows of the glyph inside the clip.
        let first = (clip_top - y0).max(0);
        let last = (clip_bottom - y0).min(i32::from(glyph.height));

        if first >= last || x0 >= clip_right || x0 + width <= clip.top_left.x {
            continue;
        }

        let bitmap = font.bitmap(&glyph);
        let stride = usize::from(glyph.width).div_ceil(2);

        for (row, bytes) in bitmap
            .chunks(stride.max(1))
            .enumerate()
            .skip(first as usize)
            .take((last - first) as usize)
        {
            let y = y0 + row as i32;

            let Some((pixels, start)) = surface.span_mut(y, x0, x0 + width)
            else {
                continue;
            };

            let first_column = (start - x0) as usize;

            for (pixel, column) in pixels.iter_mut().zip(first_column..) {
                let byte = bytes[column / 2];
                let nibble = if column % 2 == 0 {
                    byte >> 4
                } else {
                    byte & 0x0f
                };

                if nibble != 0 {
                    *pixel = source.over(*pixel, alphas[usize::from(nibble)]);
                }
            }
        }
    }

    let thickness = (i32::from(font.size()) / 14).max(1);
    let lines = [
        run.underline.then_some(baseline + 1),
        run.strikethrough
            .then_some(baseline - i32::from(font.ascent()) * 3 / 10),
    ];

    for y in lines.into_iter().flatten() {
        for dy in 0..thickness {
            surface.hspan(y + dy, run.origin.x, pen, color);
        }
    }
}
