//! Canvas support: [`iced_graphics::geometry::Renderer`].
mod frame;
mod stroke;

pub use frame::Frame;

use crate::color::{DisplayColor, Paint};
use crate::convert;
use crate::primitive::{Polygon, Primitive};
use crate::raster::polygon::{ONE, bounds};
use crate::renderer::Renderer;
use crate::text::FontProvider;

use alloc::rc::Rc;
use alloc::vec::Vec;
use embedded_graphics::geometry::Point;
use embedded_graphics::primitives::Rectangle;
use iced_core::text::Renderer as _;
use iced_core::{Color, text};
use iced_graphics::cache::{Cached, Group};

/// Geometry recorded by a [`Frame`], cheap to clone and cache.
#[derive(Debug, Clone)]
pub struct Geometry(Rc<[Shape]>);

/// A shape in canvas coordinates.
#[derive(Debug, Clone)]
pub(crate) enum Shape {
    /// Closed contours (strokes are converted to fills).
    Fill {
        points: Rc<[(f32, f32)]>,
        ends: Rc<[u32]>,
        even_odd: bool,
        color: Color,
        clip: iced_core::Rectangle,
    },
    /// Text.
    Text {
        text: iced_graphics::geometry::Text,
        clip: iced_core::Rectangle,
    },
}

impl Cached for Geometry {
    type Cache = Geometry;

    fn load(cache: &Geometry) -> Self {
        cache.clone()
    }

    fn cache(self, _group: Group, _previous: Option<Geometry>) -> Geometry {
        self
    }
}

impl<C: DisplayColor, F: FontProvider> iced_graphics::geometry::Renderer
    for Renderer<C, F>
{
    type Geometry = Geometry;
    type Frame = Frame;

    fn new_frame(&self, bounds: iced_core::Rectangle) -> Frame {
        Frame::new(bounds)
    }

    fn draw_geometry(&mut self, geometry: Geometry) {
        let transformation = self.transformation();
        let scale = transformation.scale_factor();
        let offset = transformation.translation();

        for shape in geometry.0.iter() {
            match shape {
                Shape::Fill {
                    points,
                    ends,
                    even_odd,
                    color,
                    clip,
                } => {
                    let Some(paint) = Paint::new(*color) else {
                        continue;
                    };

                    let fixed = ONE as f32;
                    let points: Vec<Point> = points
                        .iter()
                        .map(|&(x, y)| {
                            Point::new(
                                convert::coord((x * scale + offset.x) * fixed),
                                convert::coord((y * scale + offset.y) * fixed),
                            )
                        })
                        .collect();

                    let Some(bounds) = bounds(&points) else {
                        continue;
                    };

                    let clip = convert::rectangle(*clip * transformation);

                    self.push(
                        bounds,
                        Some(clip),
                        Primitive::Polygon(Polygon {
                            points: Rc::from(points),
                            ends: Rc::clone(ends),
                            even_odd: *even_odd,
                            antialias: self.antialiasing,
                            paint,
                            layer_clip: Rectangle::zero(),
                        }),
                    );
                }
                Shape::Text { text, clip } => {
                    self.fill_text(
                        text::Text {
                            content: text.content.clone(),
                            bounds: iced_core::Size::new(
                                text.max_width,
                                f32::INFINITY,
                            ),
                            size: text.size,
                            line_height: text.line_height,
                            font: text.font,
                            align_x: text.align_x,
                            align_y: text.align_y,
                            shaping: text.shaping,
                            wrapping: text::Wrapping::default(),
                        },
                        text.position,
                        text.color,
                        *clip,
                    );
                }
            }
        }
    }
}
