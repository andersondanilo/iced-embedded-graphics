//! The display list.
use crate::color::Paint;
use crate::gradient::Ramp;

use alloc::rc::Rc;
use embedded_graphics::geometry::Point;
use embedded_graphics::primitives::Rectangle;

/// A recorded primitive with its clip rectangle, in screen pixels.
///
/// `clip` is already intersected with the bounds of the primitive, so it is
/// also used to skip primitives outside of the strip being drawn.
#[derive(Debug, Clone)]
pub(crate) struct Item<C> {
    pub clip: Rectangle,
    pub primitive: Primitive<C>,
}

/// Something to draw, in integer screen coordinates.
#[derive(Debug, Clone)]
pub(crate) enum Primitive<C> {
    /// A (rounded) rectangle with an optional inner border.
    Quad(Quad<C>),
    /// A run of text in a single font and color.
    Text(TextRun<C>),
    /// A raster image scaled to a rectangle.
    #[cfg(feature = "image")]
    Image(Image),
    /// A filled polygon (canvas geometry, icons).
    Polygon(Polygon<C>),
}

/// A (rounded) rectangle with an optional inner border.
#[derive(Debug, Clone)]
pub(crate) struct Quad<C> {
    pub rect: Rectangle,
    /// Top left, top right, bottom right and bottom left radii.
    pub radii: [u32; 4],
    pub fill: Option<Paint<C>>,
    /// A gradient background, drawn instead of `fill` (ADR 0021).
    pub gradient: Option<Rc<Ramp>>,
    pub border: Option<(u32, Paint<C>)>,
    /// Whether rounded corners are anti-aliased.
    pub antialias: bool,
}

/// A run of text in a single font and color.
#[derive(Debug, Clone)]
pub(crate) struct TextRun<C> {
    /// The shared content of the paragraph and the byte range of the run.
    pub content: Rc<str>,
    pub start: u32,
    pub end: u32,
    /// The top left corner of the first glyph.
    pub origin: Point,
    pub face: crate::text::Face,
    pub paint: Paint<C>,
    pub underline: bool,
    pub strikethrough: bool,
}

/// A filled polygon made of one or more closed contours.
#[derive(Debug, Clone)]
pub(crate) struct Polygon<C> {
    /// Vertices in fixed point screen coordinates
    /// (see [`crate::raster::polygon::SHIFT`]).
    pub points: Rc<[Point]>,
    /// The end index (exclusive) of each contour in `points`.
    pub ends: Rc<[u32]>,
    pub even_odd: bool,
    pub antialias: bool,
    pub paint: Paint<C>,
    /// The clip of the layer the polygon was drawn in, before it was
    /// intersected with the polygon's bounds. Set by `Renderer::push`; used by
    /// damage tracking, which must not depend on the bounds (ADR 0015).
    pub layer_clip: Rectangle,
}

/// A raster image scaled to a rectangle.
#[cfg(feature = "image")]
#[derive(Debug, Clone)]
pub(crate) struct Image {
    pub handle: iced_core::image::Handle,
    pub rect: Rectangle,
    pub opacity: u8,
}
