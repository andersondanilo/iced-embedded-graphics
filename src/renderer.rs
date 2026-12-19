//! The [`Renderer`].
use crate::color::{DisplayColor, Paint, opaque};
use crate::convert::{self, intersect, is_empty};
use crate::damage::{self, Piece, Pieces};
use crate::fixed;
use crate::gradient::{Dither, Ramp};
use crate::primitive::{Item, Polygon, Primitive, Quad};
use crate::raster::polygon;
use crate::raster::{self, Scratch, Surface};

use crate::text::{DefaultFonts, FontProvider};
use alloc::rc::Rc;
use alloc::vec::Vec;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::primitives::Rectangle;
use iced_core::renderer;

use core::fmt;
use core::marker::PhantomData;
use iced_core::{
    Background, Color, Font, Gradient, Pixels, Transformation, gradient, image,
};

/// An iced renderer that records a display list and presents it to an
/// `embedded-graphics` [`DrawTarget`].
///
/// Widgets draw into the renderer through the iced renderer traits; nothing
/// touches the display until [`Renderer::present`] replays the recorded
/// primitives, strip by strip, into a buffer provided by the caller.
///
/// `C` is the pixel color of the display, e.g. `Rgb565`. `F` chooses the
/// fonts used for text (see [`FontProvider`]).
pub struct Renderer<C, F = DefaultFonts> {
    items: Vec<Item<C>>,
    viewport: Rectangle,
    clips: Vec<Rectangle>,
    transformations: Vec<Transform>,
    pub(crate) default_font: Font,
    pub(crate) default_size: Pixels,
    pub(crate) antialiasing: bool,
    /// How gradients are dithered for `C` (measured once).
    dither: Option<Dither>,
    ramps: Ramps,
    damage: Option<Damage>,
    hashes: Vec<u64>,
    polygon_hashes: Vec<u64>,
    pieces: Vec<Pieces>,
    buckets: Buckets,
    /// Memory of the rasterizers, kept between frames.
    scratch: Scratch,
    _fonts: PhantomData<fn() -> F>,
}

/// What was presented last by [`Renderer::present_damaged`].
#[derive(Debug, Clone, PartialEq)]
struct Damage {
    area: Rectangle,
    rows: u32,
    hashes: Vec<u64>,
    pieces: Vec<Pieces>,
}

impl<C: DisplayColor, F: FontProvider> Renderer<C, F> {
    /// Creates a new, empty [`Renderer`].
    ///
    /// The default text size is 16 (Fira Sans 16 px with [`DefaultFonts`]).
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            viewport: Rectangle::zero(),
            clips: Vec::new(),
            transformations: Vec::new(),
            default_font: Font::DEFAULT,
            default_size: Pixels(16.0),
            antialiasing: true,
            dither: Dither::of::<C>(),
            ramps: Ramps::default(),
            damage: None,
            hashes: Vec::new(),
            polygon_hashes: Vec::new(),
            pieces: Vec::new(),
            buckets: Buckets::default(),
            scratch: Scratch::default(),
            _fonts: PhantomData,
        }
    }

    /// Sets the default [`Font`] of text.
    pub fn with_default_font(mut self, font: Font) -> Self {
        self.default_font = font;
        self
    }

    /// Enables or disables anti-aliasing of rounded corners, canvas paths
    /// and icons (enabled by default).
    ///
    /// Turn it off for monochrome displays, or to trade smooth edges for
    /// speed. Text uses bitmap fonts and is never anti-aliased.
    pub fn with_antialiasing(mut self, antialiasing: bool) -> Self {
        self.antialiasing = antialiasing;
        self
    }

    /// Sets the default text size. Widgets also use it to size checkboxes,
    /// togglers, pick lists...
    pub fn with_default_size(mut self, size: impl Into<Pixels>) -> Self {
        self.default_size = size.into();
        self
    }

    /// Returns the number of primitives recorded since the last reset.
    pub fn primitive_count(&self) -> usize {
        self.items.len()
    }

    /// Draws the recorded primitives into `target`.
    ///
    /// The bounding box of the target is drawn in horizontal strips as tall
    /// as `buffer` allows (`buffer.len() / width` rows): each strip is
    /// cleared with `background`, the primitives that touch it are drawn
    /// into `buffer`, and the strip is sent with
    /// [`DrawTarget::fill_contiguous`]. A buffer the size of the screen draws
    /// everything in a single strip.
    ///
    /// # Panics
    /// If `buffer` cannot hold a single row of the target.
    pub fn present<D>(
        &self,
        target: &mut D,
        buffer: &mut [C],
        background: Color,
    ) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        let Some((area, rows)) = strips(target, buffer) else {
            return Ok(());
        };
        let background = opaque(background);
        let mut buckets = Buckets::default();
        buckets.fill(&self.items, area, rows);
        let mut scratch = Scratch::default();

        for (index, strip) in strip_areas(area, rows).enumerate() {
            let pixels = self.draw_strip(
                strip,
                buckets.strip(index),
                buffer,
                background,
                &mut scratch,
            );
            target.fill_contiguous(&strip, pixels.iter().copied())?;
        }

        Ok(())
    }

    /// Draws only the strips that changed since the last call, and returns
    /// how many strips were sent (in whole or in part) to `target`.
    ///
    /// Strips are the same as in [`Renderer::present`]. For every strip the
    /// renderer keeps a fingerprint of the primitives that touch it (and of
    /// the background); a strip is rasterized and sent only when its
    /// fingerprint differs from the previous call (ADR 0015). Within a
    /// changed strip, only the columns where something changed are drawn and
    /// sent (ADR 0027), so the target receives rectangles narrower than the
    /// screen. The first call, or any call after the target size, strip
    /// height or background change, sends everything.
    ///
    /// The target must still hold what the previous call sent. Call
    /// [`Renderer::invalidate`] if something else drew on it.
    ///
    /// # Panics
    /// If `buffer` cannot hold a single row of the target.
    pub fn present_damaged<D>(
        &mut self,
        target: &mut D,
        buffer: &mut [C],
        background: Color,
    ) -> Result<usize, D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        let Some((area, rows)) = strips(target, buffer) else {
            return Ok(0);
        };
        let background = opaque(background);
        let count = area.size.height.div_ceil(rows) as usize;

        let mut hashes = core::mem::take(&mut self.hashes);
        hashes.clear();
        hashes.resize(count, damage::seed(background));

        let mut pieces = core::mem::take(&mut self.pieces);
        pieces.resize_with(count, Pieces::default);
        pieces.truncate(count);
        pieces.iter_mut().for_each(Pieces::clear);

        let top = area.top_left.y;
        let bottom = top + area.size.height as i32;

        for item in &self.items {
            let y0 = item.clip.top_left.y.max(top);
            let y1 = (item.clip.top_left.y + item.clip.size.height as i32)
                .min(bottom);

            if y0 >= y1 {
                continue;
            }

            let first = ((y0 - top) as u32 / rows) as usize;
            let last = ((y1 - 1 - top) as u32 / rows) as usize;

            if let Primitive::Polygon(polygon) = &item.primitive {
                let strips = &mut self.polygon_hashes;
                strips.clear();
                strips.resize(last - first + 1, 0);
                damage::polygon_strips(
                    polygon,
                    &area,
                    rows,
                    first,
                    strips,
                    &mut pieces[first..=last],
                );

                for (hash, polygon) in
                    hashes[first..=last].iter_mut().zip(strips)
                {
                    *hash = damage::mix(*hash, *polygon);
                }
            } else {
                let fingerprint = damage::fingerprint(item);
                let piece = Piece {
                    hash: fingerprint,
                    x0: item.clip.top_left.x,
                    x1: item.clip.top_left.x + item.clip.size.width as i32,
                };

                for (hash, strip) in hashes[first..=last]
                    .iter_mut()
                    .zip(&mut pieces[first..=last])
                {
                    *hash = damage::mix(*hash, fingerprint);
                    strip.push(piece);
                }
            }
        }

        pieces.iter_mut().for_each(Pieces::finish);

        let mut buckets = core::mem::take(&mut self.buckets);
        buckets.fill(&self.items, area, rows);

        let previous = match self.damage.take() {
            Some(damage) if damage.area == area && damage.rows == rows => {
                Some(damage)
            }
            _ => None,
        };

        let mut sent = 0;
        let mut scratch = core::mem::take(&mut self.scratch);
        let mut result = Ok(());

        for (index, strip) in strip_areas(area, rows).enumerate() {
            let window = match &previous {
                Some(previous) if previous.hashes[index] == hashes[index] => {
                    continue;
                }
                // Only the columns of the pieces that changed (ADR 0027).
                Some(previous) => damage::changed_columns(
                    &previous.pieces[index],
                    &pieces[index],
                )
                .map(|(x0, x1)| columns(&strip, x0, x1))
                .filter(|window| !is_empty(window))
                .unwrap_or(strip),
                None => strip,
            };

            let pixels = self.draw_strip(
                window,
                buckets.strip(index),
                buffer,
                background,
                &mut scratch,
            );
            result = target.fill_contiguous(&window, pixels.iter().copied());

            if result.is_err() {
                break;
            }

            sent += 1;
        }

        self.scratch = scratch;
        self.buckets = buckets;
        // On an error the target is in an unknown state: nothing is
        // remembered, so the next call sends everything.
        result?;

        let (old_hashes, old_pieces) = previous
            .map(|damage| (damage.hashes, damage.pieces))
            .unwrap_or_default();

        self.hashes = old_hashes;
        self.pieces = old_pieces;
        self.damage = Some(Damage {
            area,
            rows,
            hashes,
            pieces,
        });

        Ok(sent)
    }

    /// Forgets what was presented, so the next
    /// [`Renderer::present_damaged`] sends every strip.
    pub fn invalidate(&mut self) {
        self.damage = None;
    }

    /// Clears `strip` with the background, draws the primitives listed in
    /// `items` that touch it into `buffer`, and returns its pixels.
    fn draw_strip<'a>(
        &self,
        strip: Rectangle,
        items: &[u32],
        buffer: &'a mut [C],
        background: C,
        scratch: &mut Scratch,
    ) -> &'a [C] {
        let len = (strip.size.width * strip.size.height) as usize;
        let mut surface = Surface::with_scratch(
            &mut buffer[..len],
            strip,
            core::mem::take(scratch),
        );
        surface.clear_all(background);

        for &index in items {
            let item = &self.items[index as usize];

            if !is_empty(&intersect(&item.clip, &strip)) {
                raster::draw(item, &mut surface);
            }
        }

        *scratch = surface.into_scratch();
        &buffer[..len]
    }

    /// The recorded primitives.
    #[cfg(all(test, feature = "image"))]
    pub(crate) fn items(&self) -> &[Item<C>] {
        &self.items
    }

    /// Returns the current clip rectangle.
    pub(crate) fn clip(&self) -> Rectangle {
        self.clips.last().copied().unwrap_or(self.viewport)
    }

    /// Returns the current transformation.
    pub(crate) fn transformation(&self) -> Transform {
        self.transformations
            .last()
            .copied()
            .unwrap_or(Transform::IDENTITY)
    }

    /// Records a filled polygon given in logical coordinates (canvas
    /// geometry, extra widget paths): applies the current transformation and
    /// converts the vertices to fixed point.
    pub(crate) fn fill_polygon(
        &mut self,
        points: impl Iterator<Item = (f32, f32)>,
        ends: Rc<[u32]>,
        even_odd: bool,
        color: Color,
        clip: Option<Rectangle>,
    ) {
        let Some(paint) = Paint::new(color) else {
            return;
        };

        let transformation = self.transformation();
        let shift = polygon::SHIFT as u32;
        // Without a transformation (the usual case) no float operation is
        // needed: floats are emulated on the main targets.
        // Collected straight into the shared slice: the iterators of the
        // callers know their length.
        let points: Rc<[Point]> = points
            .map(|(x, y)| {
                let (x, y) = transformation.apply(x, y);

                Point::new(
                    convert::subpixel(x, shift),
                    convert::subpixel(y, shift),
                )
            })
            .collect();

        self.push_polygon(points, ends, even_odd, paint, clip);
    }

    /// Records a filled polygon (non-zero rule) whose vertices are in
    /// logical coordinates in Q16, like the ones of the extra widgets'
    /// paths. Without a transformation they stay integers all the way.
    pub(crate) fn fill_polygon_q16(
        &mut self,
        vertices: &[[i32; 2]],
        ends: Rc<[u32]>,
        color: Color,
    ) {
        let transformation = self.transformation();

        if !transformation.is_identity() {
            return self.fill_polygon(
                vertices
                    .iter()
                    .map(|&[x, y]| (fixed::from_q16(x), fixed::from_q16(y))),
                ends,
                false,
                color,
                None,
            );
        }

        let Some(paint) = Paint::new(color) else {
            return;
        };

        let shift = polygon::SHIFT as u32;
        let points: Rc<[Point]> = vertices
            .iter()
            .map(|&[x, y]| {
                Point::new(
                    fixed::q16_round(x, shift),
                    fixed::q16_round(y, shift),
                )
            })
            .collect();

        self.push_polygon(points, ends, false, paint, None);
    }

    /// Records a polygon whose vertices are already in the units of the
    /// rasterizer.
    fn push_polygon(
        &mut self,
        points: Rc<[Point]>,
        ends: Rc<[u32]>,
        even_odd: bool,
        paint: Paint<C>,
        clip: Option<Rectangle>,
    ) {
        let Some(bounds) = polygon::bounds(&points) else {
            return;
        };

        self.push(
            bounds,
            clip,
            Primitive::Polygon(Polygon {
                points,
                ends,
                even_odd,
                antialias: self.antialiasing,
                paint,
                layer_clip: Rectangle::zero(),
            }),
        );
    }

    /// Records a primitive covering `bounds`, clipped to `clip` and to the
    /// current layer.
    pub(crate) fn push(
        &mut self,
        bounds: Rectangle,
        clip: Option<Rectangle>,
        mut primitive: Primitive<C>,
    ) {
        let layer = match clip {
            Some(extra) => intersect(&self.clip(), &extra),
            None => self.clip(),
        };
        let clip_rect = intersect(&layer, &bounds);

        if let Primitive::Polygon(polygon) = &mut primitive {
            polygon.layer_clip = layer;
        }

        if !is_empty(&clip_rect) {
            self.items.push(Item {
                clip: clip_rect,
                primitive,
            });
        }
    }
}

/// The gradients of the previous frame and of the current one.
///
/// Building a [`Ramp`] takes trigonometry on emulated floats, and the
/// gradients of a user interface rarely change from a frame to the next.
#[derive(Debug, Default)]
struct Ramps {
    previous: Vec<RampEntry>,
    current: Vec<RampEntry>,
}

/// A gradient, the bounds it fills (in screen pixels) and its ramp, if it
/// is visible.
type RampEntry = (gradient::Linear, iced_core::Rectangle, Option<Rc<Ramp>>);

impl Ramps {
    /// Returns the ramp of `linear` over `bounds`, built only if the same
    /// gradient was not drawn in this frame or in the previous one.
    fn get(
        &mut self,
        linear: &gradient::Linear,
        bounds: iced_core::Rectangle,
        dither: Option<Dither>,
    ) -> Option<Rc<Ramp>> {
        let find = |entries: &[RampEntry]| {
            entries
                .iter()
                .find(|(l, b, _)| l == linear && *b == bounds)
                .map(|(_, _, ramp)| ramp.clone())
        };

        if let Some(ramp) = find(&self.current) {
            return ramp;
        }

        let ramp = find(&self.previous)
            .unwrap_or_else(|| Ramp::new(linear, bounds, dither).map(Rc::new));

        self.current.push((*linear, bounds, ramp.clone()));
        ramp
    }

    /// Starts a frame: the gradients of the last one are kept for it.
    fn next_frame(&mut self) {
        core::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
    }
}

/// A uniform scale followed by a translation: everything iced's
/// [`Transformation`] is used for, without multiplying 4×4 matrices of
/// emulated floats for every primitive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Transform {
    scale: f32,
    x: f32,
    y: f32,
    /// Whether coordinates are left as they are (the usual case).
    identity: bool,
}

impl Transform {
    /// Leaves coordinates as they are.
    pub(crate) const IDENTITY: Self = Self {
        scale: 1.0,
        x: 0.0,
        y: 0.0,
        identity: true,
    };

    fn new(transformation: Transformation) -> Self {
        let translation = transformation.translation();

        Self::from_parts(
            transformation.scale_factor(),
            translation.x,
            translation.y,
        )
    }

    fn from_parts(scale: f32, x: f32, y: f32) -> Self {
        Self {
            scale,
            x,
            y,
            identity: scale == 1.0 && x == 0.0 && y == 0.0,
        }
    }

    /// The transformation that applies `inner` and then `self`.
    fn then(self, inner: Self) -> Self {
        if self.identity {
            inner
        } else if inner.identity {
            self
        } else {
            Self::from_parts(
                self.scale * inner.scale,
                self.x + self.scale * inner.x,
                self.y + self.scale * inner.y,
            )
        }
    }

    /// The scale factor.
    pub(crate) fn scale(self) -> f32 {
        self.scale
    }

    /// Whether coordinates are left as they are.
    pub(crate) fn is_identity(self) -> bool {
        self.identity
    }

    /// Transforms a point.
    pub(crate) fn apply(self, x: f32, y: f32) -> (f32, f32) {
        if self.identity {
            (x, y)
        } else {
            self.transformed(x, y)
        }
    }

    /// Scales and translates a point.
    ///
    /// Out of line on purpose: inlined, the compiler computes it for every
    /// point and then picks a result, and each of these operations is a
    /// software routine without an FPU.
    #[inline(never)]
    fn transformed(self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale + self.x, y * self.scale + self.y)
    }

    /// Transforms a point.
    pub(crate) fn point(self, point: iced_core::Point) -> iced_core::Point {
        let (x, y) = self.apply(point.x, point.y);

        iced_core::Point::new(x, y)
    }

    /// Transforms a rectangle.
    pub(crate) fn rectangle(
        self,
        rectangle: iced_core::Rectangle,
    ) -> iced_core::Rectangle {
        if self.identity {
            rectangle
        } else {
            let (x, y) = self.apply(rectangle.x, rectangle.y);

            iced_core::Rectangle {
                x,
                y,
                width: rectangle.width * self.scale,
                height: rectangle.height * self.scale,
            }
        }
    }

    /// Transforms a rectangle and rounds it to pixels.
    pub(crate) fn pixels(self, rectangle: iced_core::Rectangle) -> Rectangle {
        convert::rectangle(self.rectangle(rectangle))
    }
}

/// Returns the area of the target and the height of the strips that fit in
/// `buffer`, or `None` if the target is empty.
fn strips<C, D: DrawTarget<Color = C>>(
    target: &D,
    buffer: &[C],
) -> Option<(Rectangle, u32)> {
    let area = target.bounding_box();

    if is_empty(&area) {
        return None;
    }

    let rows = buffer.len() / area.size.width as usize;

    assert!(rows > 0, "the strip buffer must hold at least one row");

    Some((area, (rows as u32).min(area.size.height)))
}

/// The items of each strip, in drawing order, so drawing a strip does not
/// look at every item.
#[derive(Debug, Default)]
struct Buckets {
    /// Where the items of strip `s` start in `items`; one more entry than
    /// strips.
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl Buckets {
    /// Sorts `items` into the strips of `rows` rows covering `area`.
    fn fill<C>(&mut self, items: &[Item<C>], area: Rectangle, rows: u32) {
        let count = area.size.height.div_ceil(rows) as usize;
        let top = area.top_left.y;
        let bottom = top + area.size.height as i32;
        let span = |item: &Item<C>| {
            let y0 = item.clip.top_left.y.max(top);
            let y1 = (item.clip.top_left.y + item.clip.size.height as i32)
                .min(bottom);

            (y0 < y1).then(|| {
                (
                    ((y0 - top) as u32 / rows) as usize,
                    ((y1 - 1 - top) as u32 / rows) as usize,
                )
            })
        };

        // Count the items of each strip, then turn the counts into starts.
        self.starts.clear();
        self.starts.resize(count + 1, 0);

        for (first, last) in items.iter().filter_map(span) {
            for start in &mut self.starts[first + 1..=last + 1] {
                *start += 1;
            }
        }

        for s in 1..=count {
            self.starts[s] += self.starts[s - 1];
        }

        self.items.clear();
        self.items.resize(self.starts[count] as usize, 0);

        let mut next = self.starts.clone();

        for (index, item) in items.iter().enumerate() {
            if let Some((first, last)) = span(item) {
                for slot in &mut next[first..=last] {
                    self.items[*slot as usize] = index as u32;
                    *slot += 1;
                }
            }
        }
    }

    /// The items of strip `index`.
    fn strip(&self, index: usize) -> &[u32] {
        &self.items
            [self.starts[index] as usize..self.starts[index + 1] as usize]
    }
}

/// The columns `[x0, x1)` of `strip`.
fn columns(strip: &Rectangle, x0: i32, x1: i32) -> Rectangle {
    let left = strip.top_left.x;
    let right = left + strip.size.width as i32;
    let (x0, x1) = (x0.clamp(left, right), x1.clamp(left, right));

    Rectangle::new(
        Point::new(x0, strip.top_left.y),
        Size::new((x1 - x0) as u32, strip.size.height),
    )
}

/// The strips of `rows` rows covering `area`, from top to bottom.
fn strip_areas(area: Rectangle, rows: u32) -> impl Iterator<Item = Rectangle> {
    let bottom = area.top_left.y + area.size.height as i32;

    (area.top_left.y..bottom)
        .step_by(rows as usize)
        .map(move |y| {
            Rectangle::new(
                Point::new(area.top_left.x, y),
                Size::new(area.size.width, rows.min((bottom - y) as u32)),
            )
        })
}

impl<C, F> fmt::Debug for Renderer<C, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer")
            .field("primitives", &self.items.len())
            .field("viewport", &self.viewport)
            .finish_non_exhaustive()
    }
}

impl<C: DisplayColor, F: FontProvider> Default for Renderer<C, F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: DisplayColor, F: FontProvider> iced_core::Renderer for Renderer<C, F> {
    fn start_layer(&mut self, bounds: iced_core::Rectangle) {
        let bounds = self.transformation().pixels(bounds);
        let clip = intersect(&self.clip(), &bounds);

        self.clips.push(clip);
    }

    fn end_layer(&mut self) {
        let _ = self.clips.pop();
    }

    fn start_transformation(&mut self, transformation: Transformation) {
        let current = self.transformation();

        self.transformations
            .push(current.then(Transform::new(transformation)));
    }

    fn end_transformation(&mut self) {
        let _ = self.transformations.pop();
    }

    fn fill_quad(
        &mut self,
        quad: renderer::Quad,
        background: impl Into<Background>,
    ) {
        let transformation = self.transformation();
        let scale = transformation.scale();
        let rect = transformation.pixels(quad.bounds);

        if is_empty(&rect) {
            return;
        }

        let (fill, gradient) = match background.into() {
            Background::Color(color) => (Paint::new(color), None),
            Background::Gradient(Gradient::Linear(linear)) => {
                // In screen pixels, unrounded, so the gradient lines up
                // with the bounds whatever the transformation.
                let bounds = transformation.rectangle(quad.bounds);

                (None, self.ramps.get(&linear, bounds, self.dither))
            }
        };

        let border_width = convert::length(quad.border.width * scale);
        let border = if border_width > 0 {
            Paint::new(quad.border.color).map(|paint| (border_width, paint))
        } else {
            None
        };

        if fill.is_none() && gradient.is_none() && border.is_none() {
            return;
        }

        let max_radius = rect.size.width.min(rect.size.height) / 2;
        let radius = quad.border.radius;
        let radii = [
            radius.top_left,
            radius.top_right,
            radius.bottom_right,
            radius.bottom_left,
        ]
        .map(|r| convert::length(r * scale).min(max_radius));

        self.push(
            rect,
            None,
            Primitive::Quad(Quad {
                rect,
                radii,
                fill,
                gradient,
                border,
                antialias: self.antialiasing,
            }),
        );
    }

    fn reset(&mut self, new_bounds: iced_core::Rectangle) {
        self.items.clear();
        self.clips.clear();
        self.transformations.clear();
        self.ramps.next_frame();
        self.viewport = convert::rectangle(new_bounds);
    }

    fn allocate_image(
        &mut self,
        handle: &image::Handle,
        callback: impl FnOnce(Result<image::Allocation, image::Error>) + 'static,
    ) {
        #[cfg(feature = "image")]
        callback(crate::image::load(handle));

        #[cfg(not(feature = "image"))]
        {
            let _ = handle;
            callback(Err(image::Error::Unsupported));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_display::TestDisplay;
    use alloc::vec::Vec;
    use embedded_graphics::pixelcolor::{Rgb888, RgbColor};
    use iced_core::Renderer as _;
    use iced_core::{
        Border, Point as IPoint, Rectangle as IRect, Size as ISize,
    };

    fn rect(x: f32, y: f32, w: f32, h: f32) -> IRect {
        IRect::new(IPoint::new(x, y), ISize::new(w, h))
    }

    #[test]
    fn gradients_are_built_once_while_they_stay_the_same() {
        use iced_core::{Degrees, gradient};

        let linear = gradient::Linear::new(Degrees(180.0))
            .add_stop(0.0, Color::WHITE)
            .add_stop(1.0, Color::BLACK);
        let mut renderer = Renderer::<Rgb888>::new();
        let mut frame = |width: f32| {
            renderer.reset(rect(0.0, 0.0, 100.0, 100.0));

            for _ in 0..2 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: rect(0.0, 0.0, width, 50.0),
                        ..renderer::Quad::default()
                    },
                    Background::Gradient(Gradient::Linear(linear)),
                );
            }

            let ramps: Vec<_> = renderer
                .items
                .iter()
                .map(|item| match &item.primitive {
                    Primitive::Quad(quad) => {
                        quad.gradient.clone().expect("a gradient")
                    }
                    _ => unreachable!(),
                })
                .collect();

            assert!(Rc::ptr_eq(&ramps[0], &ramps[1]));
            ramps[0].clone()
        };

        let first = frame(100.0);
        let second = frame(100.0);
        let resized = frame(80.0);
        let back = frame(100.0);

        assert!(Rc::ptr_eq(&first, &second));
        assert!(!Rc::ptr_eq(&second, &resized));
        // Only the previous frame is remembered.
        assert!(!Rc::ptr_eq(&second, &back));
        assert_eq!(second, back);
    }

    fn scene() -> Renderer<Rgb888> {
        let mut renderer = Renderer::<Rgb888>::new();
        renderer.reset(rect(0.0, 0.0, 8.0, 6.0));
        renderer.fill_quad(
            renderer::Quad {
                bounds: rect(1.0, 1.0, 6.0, 4.0),
                border: Border {
                    color: Color::WHITE,
                    width: 1.0,
                    ..Border::default()
                },
                ..renderer::Quad::default()
            },
            Color::from_rgb8(255, 0, 0),
        );
        renderer.with_layer(rect(0.0, 0.0, 4.0, 6.0), |renderer| {
            renderer.with_translation(iced_core::Vector::new(1.0, 0.0), |r| {
                r.fill_quad(
                    renderer::Quad {
                        bounds: rect(2.0, 2.0, 4.0, 2.0),
                        ..renderer::Quad::default()
                    },
                    Color::from_rgba8(0, 0, 255, 0.5),
                );
            });
        });
        renderer
    }

    #[test]
    fn quads_layers_and_translations() {
        let renderer = scene();
        let mut display = TestDisplay::new(8, 6);
        let mut buffer = [Rgb888::BLACK; 8 * 6];

        renderer
            .present(&mut display, &mut buffer, Color::BLACK)
            .unwrap();

        let k = Rgb888::BLACK;
        let w = Rgb888::WHITE;
        let r = Rgb888::RED;
        let m = Rgb888::new(127, 0, 128);
        assert_eq!(
            display.pixels,
            [
                k, k, k, k, k, k, k, k, //
                k, w, w, w, w, w, w, k, //
                k, w, r, m, r, r, w, k, //
                k, w, r, m, r, r, w, k, //
                k, w, w, w, w, w, w, k, //
                k, k, k, k, k, k, k, k, //
            ]
        );
    }

    #[test]
    fn rounded_quads_with_borders() {
        let mut renderer = Renderer::<Rgb888>::new().with_antialiasing(false);
        renderer.reset(rect(0.0, 0.0, 12.0, 8.0));
        renderer.fill_quad(
            renderer::Quad {
                bounds: rect(0.0, 0.0, 12.0, 8.0),
                border: Border {
                    color: Color::WHITE,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..renderer::Quad::default()
            },
            Color::TRANSPARENT,
        );

        let mut display = TestDisplay::new(12, 8);
        let mut buffer = [Rgb888::BLACK; 12 * 8];
        renderer
            .present(&mut display, &mut buffer, Color::BLACK)
            .unwrap();

        assert_eq!(
            display.ascii(),
            "\
.##########.
##........##
#..........#
#..........#
#..........#
#..........#
##........##
.##########.
"
        );
    }

    fn rounded(antialiasing: bool) -> Renderer<Rgb888> {
        let mut renderer =
            Renderer::<Rgb888>::new().with_antialiasing(antialiasing);
        renderer.reset(rect(0.0, 0.0, 12.0, 12.0));
        renderer.fill_quad(
            renderer::Quad {
                bounds: rect(0.0, 0.0, 12.0, 12.0),
                border: Border {
                    color: Color::from_rgb8(0, 255, 0),
                    width: 2.0,
                    radius: 5.0.into(),
                },
                ..renderer::Quad::default()
            },
            Color::from_rgb8(255, 0, 0),
        );
        renderer
    }

    fn present(renderer: &Renderer<Rgb888>, rows: usize) -> Vec<Rgb888> {
        let mut display = TestDisplay::new(12, 12);
        let mut buffer = alloc::vec![Rgb888::BLACK; 12 * rows];
        renderer
            .present(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        display.pixels
    }

    #[test]
    fn antialiased_corners_blend_edges_only() {
        let aliased = present(&rounded(false), 12);
        let smooth = present(&rounded(true), 12);
        let at = |pixels: &[Rgb888], x: usize, y: usize| pixels[y * 12 + x];

        // Straight edges and the inside are identical.
        for y in 5..7 {
            for x in 0..12 {
                assert_eq!(at(&smooth, x, y), at(&aliased, x, y), "{x},{y}");
            }
        }
        assert_eq!(at(&smooth, 6, 0), Rgb888::GREEN);
        assert_eq!(at(&smooth, 6, 6), Rgb888::RED);

        // The outermost corner pixel is partially covered, so dimmer than
        // the border but not black.
        let corner = at(&smooth, 1, 1);
        assert!(corner.g() > 0 && corner.g() < 255, "{corner:?}");
        assert_eq!(at(&smooth, 0, 0), Rgb888::BLACK);

        // The four corners are symmetric.
        for y in 0..12 {
            for x in 0..12 {
                assert_eq!(at(&smooth, x, y), at(&smooth, 11 - x, y));
                assert_eq!(at(&smooth, x, y), at(&smooth, x, 11 - y));
            }
        }
    }

    #[test]
    fn antialiased_strips_match_a_full_buffer() {
        let renderer = rounded(true);
        let full = present(&renderer, 12);

        for rows in 1..12 {
            assert_eq!(present(&renderer, rows), full, "{rows} rows per strip");
        }
    }

    /// A 12×12 scene: two quads, the second one at `y`.
    fn damage_scene(renderer: &mut Renderer<Rgb888>, y: f32) {
        renderer.reset(rect(0.0, 0.0, 12.0, 12.0));
        renderer.fill_quad(
            renderer::Quad {
                bounds: rect(1.0, 1.0, 4.0, 2.0),
                ..renderer::Quad::default()
            },
            Color::WHITE,
        );
        renderer.fill_quad(
            renderer::Quad {
                bounds: rect(6.0, y, 4.0, 2.0),
                border: Border {
                    radius: 1.0.into(),
                    ..Border::default()
                },
                ..renderer::Quad::default()
            },
            Color::from_rgb8(255, 0, 0),
        );
    }

    #[test]
    fn damaged_strips_only() {
        let mut renderer = Renderer::<Rgb888>::new();
        let mut display = TestDisplay::new(12, 12);
        // 3 rows per strip: 4 strips.
        let mut buffer = [Rgb888::BLACK; 12 * 3];

        damage_scene(&mut renderer, 6.0);
        let sent = renderer
            .present_damaged(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        assert_eq!(sent, 4);

        // Nothing changed.
        damage_scene(&mut renderer, 6.0);
        let sent = renderer
            .present_damaged(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        assert_eq!(sent, 0);

        // The red quad moves from rows 6..8 (strip 2) to rows 8..10
        // (strips 2 and 3).
        damage_scene(&mut renderer, 8.0);
        let sent = renderer
            .present_damaged(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        assert_eq!(sent, 2);

        let mut full = TestDisplay::new(12, 12);
        renderer
            .present(&mut full, &mut buffer, Color::BLACK)
            .unwrap();
        assert_eq!(display.pixels, full.pixels);

        // A new background repaints everything, and so does invalidate.
        let sent = renderer
            .present_damaged(&mut display, &mut buffer, Color::WHITE)
            .unwrap();
        assert_eq!(sent, 4);

        renderer.invalidate();
        let sent = renderer
            .present_damaged(&mut display, &mut buffer, Color::WHITE)
            .unwrap();
        assert_eq!(sent, 4);
    }

    /// A display that records the areas sent to it.
    struct Areas(TestDisplay, Vec<Rectangle>);

    impl embedded_graphics::geometry::OriginDimensions for Areas {
        fn size(&self) -> Size {
            self.0.size()
        }
    }

    impl DrawTarget for Areas {
        type Color = Rgb888;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = embedded_graphics::Pixel<Rgb888>>,
        {
            self.0.draw_iter(pixels)
        }

        fn fill_contiguous<I>(
            &mut self,
            area: &Rectangle,
            colors: I,
        ) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Rgb888>,
        {
            self.1.push(*area);
            self.0.fill_contiguous(area, colors)
        }
    }

    #[test]
    fn damage_sends_only_the_changed_columns() {
        let scene = |renderer: &mut Renderer<Rgb888>, x: f32| {
            renderer.reset(rect(0.0, 0.0, 40.0, 8.0));
            renderer.fill_quad(
                renderer::Quad {
                    bounds: rect(1.0, 1.0, 6.0, 6.0),
                    ..renderer::Quad::default()
                },
                Color::WHITE,
            );
            renderer.fill_quad(
                renderer::Quad {
                    bounds: rect(x, 2.0, 4.0, 4.0),
                    ..renderer::Quad::default()
                },
                Color::from_rgb(1.0, 0.0, 0.0),
            );
        };

        let mut renderer = Renderer::<Rgb888>::new();
        let mut display = Areas(TestDisplay::new(40, 8), Vec::new());
        let mut buffer = [Rgb888::BLACK; 40 * 8];

        scene(&mut renderer, 20.0);
        let _ = renderer
            .present_damaged(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        display.1.clear();

        // The red quad moves right by 6: columns 20..30 change.
        scene(&mut renderer, 26.0);
        let sent = renderer
            .present_damaged(&mut display, &mut buffer, Color::BLACK)
            .unwrap();

        assert_eq!(sent, 1);
        assert_eq!(
            display.1,
            [Rectangle::new(Point::new(20, 0), Size::new(10, 8))]
        );

        let mut full = TestDisplay::new(40, 8);
        renderer
            .present(&mut full, &mut buffer, Color::BLACK)
            .unwrap();
        assert_eq!(display.0.pixels, full.pixels);
    }

    /// One polygon with a fixed square at the top and a square at `x` in
    /// the bottom strip (rows 9..11).
    fn polygon_scene(renderer: &mut Renderer<Rgb888>, x: i32) {
        use crate::raster::polygon::ONE;

        renderer.reset(rect(0.0, 0.0, 12.0, 12.0));

        let points: Vec<Point> = [
            (1, 1),
            (4, 1),
            (4, 3),
            (1, 3),
            (x, 9),
            (x + 3, 9),
            (x + 3, 11),
            (x, 11),
        ]
        .into_iter()
        .map(|(x, y)| Point::new(x * ONE, y * ONE))
        .collect();

        let polygon = crate::primitive::Polygon {
            points: points.into(),
            ends: [4, 8].into(),
            even_odd: false,
            antialias: true,
            paint: Paint::new(Color::WHITE).unwrap(),
            layer_clip: Rectangle::zero(),
        };
        let bounds = crate::raster::polygon::bounds(&polygon.points).unwrap();

        renderer.push(bounds, None, Primitive::Polygon(polygon));
    }

    #[test]
    fn polygons_damage_only_the_strips_their_changed_edges_cross() {
        let mut renderer = Renderer::<Rgb888>::new();
        let mut display = TestDisplay::new(12, 12);
        let mut buffer = [Rgb888::BLACK; 12 * 3];

        polygon_scene(&mut renderer, 1);
        let sent = renderer
            .present_damaged(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        assert_eq!(sent, 4);

        // The bounds of the polygon grow, but only the bottom square moved.
        polygon_scene(&mut renderer, 7);
        let sent = renderer
            .present_damaged(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        assert_eq!(sent, 1);

        let mut full = TestDisplay::new(12, 12);
        renderer
            .present(&mut full, &mut buffer, Color::BLACK)
            .unwrap();
        assert_eq!(display.pixels, full.pixels);
    }

    #[test]
    fn strips_match_a_full_buffer() {
        let renderer = scene();

        let mut full = TestDisplay::new(8, 6);
        let mut buffer = [Rgb888::BLACK; 8 * 6];
        renderer
            .present(&mut full, &mut buffer, Color::BLACK)
            .unwrap();

        for rows in 1..6 {
            let mut strips = TestDisplay::new(8, 6);
            let mut buffer = alloc::vec![Rgb888::BLACK; 8 * rows];
            renderer
                .present(&mut strips, &mut buffer, Color::BLACK)
                .unwrap();

            assert_eq!(strips.pixels, full.pixels, "{rows} rows per strip");
        }
    }
}
