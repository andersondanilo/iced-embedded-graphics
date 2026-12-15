//! The display list.
use crate::color::Paint;

use alloc::rc::Rc;
use embedded_graphics::geometry::Point;
use embedded_graphics::mono_font::MonoFont;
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
    /// A built-in icon.
    Icon(Icon<C>),
    /// A raster image scaled to a rectangle.
    #[cfg(feature = "image")]
    Image(Image),
    /// A filled polygon (canvas geometry).
    #[cfg(feature = "canvas")]
    Polygon(Polygon<C>),
}

/// A (rounded) rectangle with an optional inner border.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quad<C> {
    pub rect: Rectangle,
    /// Top left, top right, bottom right and bottom left radii.
    pub radii: [u32; 4],
    pub fill: Option<Paint<C>>,
    pub border: Option<(u32, Paint<C>)>,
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
    pub font: &'static MonoFont<'static>,
    pub paint: Paint<C>,
    pub underline: bool,
    pub strikethrough: bool,
}

/// A built-in icon, drawn as vector shapes in a square.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Icon<C> {
    pub kind: IconKind,
    pub rect: Rectangle,
    pub paint: Paint<C>,
}

/// The built-in icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IconKind {
    Checkmark,
    Down,
    Up,
    Left,
    Right,
    Logo,
}

/// A filled polygon made of one or more closed contours.
#[cfg(feature = "canvas")]
#[derive(Debug, Clone)]
pub(crate) struct Polygon<C> {
    /// Vertices in fixed point screen coordinates
    /// (see [`crate::raster::polygon::SHIFT`]).
    pub points: Rc<[Point]>,
    /// The end index (exclusive) of each contour in `points`.
    pub ends: Rc<[u32]>,
    pub even_odd: bool,
    pub paint: Paint<C>,
}

/// A raster image scaled to a rectangle.
#[cfg(feature = "image")]
#[derive(Debug, Clone)]
pub(crate) struct Image {
    pub handle: iced_core::image::Handle,
    pub rect: Rectangle,
    pub opacity: u8,
}
