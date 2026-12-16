//! Canvas support: [`iced_graphics::geometry::Renderer`].
mod frame;
mod stroke;

pub use frame::Frame;

use crate::color::DisplayColor;
use crate::convert;
use crate::renderer::Renderer;
use crate::text::FontProvider;

use alloc::rc::Rc;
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
        for shape in geometry.0.iter() {
            match shape {
                Shape::Fill {
                    points,
                    ends,
                    even_odd,
                    color,
                    clip,
                } => {
                    let clip =
                        convert::rectangle(*clip * self.transformation());

                    self.fill_polygon(
                        points.iter().copied(),
                        Rc::clone(ends),
                        *even_odd,
                        *color,
                        Some(clip),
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
