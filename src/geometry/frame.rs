//! The canvas [`Frame`]: records shapes in frame coordinates.
use crate::geometry::stroke::{self, Contours, P, Polyline};
use crate::geometry::{Geometry, Shape};

use alloc::rc::Rc;
use alloc::vec::Vec;
use iced_core::{Color, Point, Radians, Rectangle, Size, Vector};
use iced_graphics::geometry::{
    Fill, Image, Path, Stroke, Style, Text, fill, frame,
};
use iced_graphics::gradient::Gradient;
use lyon_path::PathEvent;
use lyon_path::iterator::PathIterator;

/// A 2D affine transformation: `x' = a·x + c·y + e`, `y' = b·x + d·y + f`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Affine {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

impl Affine {
    const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    fn translation(x: f32, y: f32) -> Self {
        Self {
            e: x,
            f: y,
            ..Self::IDENTITY
        }
    }

    /// Returns `self · other` (`other` is applied first).
    fn then(self, other: Self) -> Self {
        Self {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            e: self.a * other.e + self.c * other.f + self.e,
            f: self.b * other.e + self.d * other.f + self.f,
        }
    }

    fn apply(&self, x: f32, y: f32) -> P {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    /// The average scale factor, used for stroke widths and tolerances.
    fn scale(&self) -> f32 {
        libm::sqrtf(libm::fabsf(self.a * self.d - self.b * self.c))
    }
}

/// Flattening tolerance, in pixels.
const TOLERANCE: f32 = 0.25;

/// A frame for the `canvas` widget.
///
/// It records fills, strokes and text in frame coordinates; strokes are
/// turned into polygons right away so cached geometry does not need to be
/// stroked again (ADR 0009).
#[derive(Debug)]
pub struct Frame {
    clip_bounds: Rectangle,
    transform: Affine,
    stack: Vec<Affine>,
    shapes: Vec<Shape>,
}

impl Frame {
    /// Creates a new [`Frame`] with the given clip bounds.
    pub fn new(bounds: Rectangle) -> Self {
        Self {
            clip_bounds: bounds,
            transform: Affine::translation(bounds.x, bounds.y),
            stack: Vec::new(),
            shapes: Vec::new(),
        }
    }

    fn flatten(&self, path: &Path) -> Vec<Polyline> {
        let tolerance = TOLERANCE / self.transform.scale().max(1e-3);
        let mut polylines = Vec::new();
        let mut current = Polyline::default();

        for event in path.raw().iter().flattened(tolerance) {
            match event {
                PathEvent::Begin { at } => {
                    current = Polyline::default();
                    current.points.push(self.transform.apply(at.x, at.y));
                }
                PathEvent::Line { to, .. } => {
                    current.points.push(self.transform.apply(to.x, to.y));
                }
                PathEvent::End { close, .. } => {
                    current.closed = close;
                    polylines.push(core::mem::take(&mut current));
                }
                PathEvent::Quadratic { .. } | PathEvent::Cubic { .. } => {}
            }
        }

        polylines
    }

    fn push(&mut self, contours: Contours, even_odd: bool, style: Style) {
        if contours.ends.is_empty() {
            return;
        }

        self.shapes.push(Shape::Fill {
            points: Rc::from(contours.points),
            ends: Rc::from(contours.ends),
            even_odd,
            color: color(style),
            clip: self.clip_bounds,
        });
    }
}

/// The color of a [`Style`]; gradients are approximated by the average of
/// their stops (ADR 0011).
fn color(style: Style) -> Color {
    match style {
        Style::Solid(color) => color,
        Style::Gradient(Gradient::Linear(linear)) => {
            let mut sum = [0.0_f32; 4];
            let mut count = 0.0;

            for stop in linear.stops.iter().flatten() {
                sum[0] += stop.color.r;
                sum[1] += stop.color.g;
                sum[2] += stop.color.b;
                sum[3] += stop.color.a;
                count += 1.0;
            }

            if count == 0.0 {
                Color::TRANSPARENT
            } else {
                Color::from_rgba(
                    sum[0] / count,
                    sum[1] / count,
                    sum[2] / count,
                    sum[3] / count,
                )
            }
        }
    }
}

impl frame::Backend for Frame {
    type Geometry = Geometry;

    fn width(&self) -> f32 {
        self.clip_bounds.width
    }

    fn height(&self) -> f32 {
        self.clip_bounds.height
    }

    fn size(&self) -> Size {
        self.clip_bounds.size()
    }

    fn center(&self) -> Point {
        Point::new(self.clip_bounds.width / 2.0, self.clip_bounds.height / 2.0)
    }

    fn push_transform(&mut self) {
        self.stack.push(self.transform);
    }

    fn pop_transform(&mut self) {
        if let Some(transform) = self.stack.pop() {
            self.transform = transform;
        }
    }

    fn translate(&mut self, translation: Vector) {
        self.transform = self
            .transform
            .then(Affine::translation(translation.x, translation.y));
    }

    fn rotate(&mut self, angle: impl Into<Radians>) {
        let angle = angle.into().0;
        let (sin, cos) = (libm::sinf(angle), libm::cosf(angle));

        self.transform = self.transform.then(Affine {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            e: 0.0,
            f: 0.0,
        });
    }

    fn scale(&mut self, scale: impl Into<f32>) {
        let scale = scale.into();

        self.scale_nonuniform(Vector::new(scale, scale));
    }

    fn scale_nonuniform(&mut self, scale: impl Into<Vector>) {
        let scale = scale.into();

        self.transform = self.transform.then(Affine {
            a: scale.x,
            d: scale.y,
            ..Affine::IDENTITY
        });
    }

    fn draft(&mut self, clip_bounds: Rectangle) -> Self {
        Self::new(clip_bounds)
    }

    fn paste(&mut self, frame: Self) {
        self.shapes.extend(frame.shapes);
    }

    fn stroke<'a>(&mut self, path: &Path, stroke: impl Into<Stroke<'a>>) {
        let stroke = stroke.into();
        let polylines = stroke::dash(self.flatten(path), &stroke.line_dash);
        let width = stroke.width * self.transform.scale();
        let contours = stroke::stroke(&polylines, width, stroke.line_cap);

        self.push(contours, false, stroke.style);
    }

    fn stroke_rectangle<'a>(
        &mut self,
        top_left: Point,
        size: Size,
        stroke: impl Into<Stroke<'a>>,
    ) {
        self.stroke(&Path::rectangle(top_left, size), stroke);
    }

    fn stroke_text<'a>(
        &mut self,
        text: impl Into<Text>,
        _stroke: impl Into<Stroke<'a>>,
    ) {
        // Bitmap fonts have no outlines: draw the text filled.
        self.fill_text(text);
    }

    fn fill(&mut self, path: &Path, fill: impl Into<Fill>) {
        let fill = fill.into();
        let mut contours = Contours::default();

        for polyline in self.flatten(path) {
            contours.push(polyline.points);
        }

        self.push(contours, fill.rule == fill::Rule::EvenOdd, fill.style);
    }

    fn fill_rectangle(
        &mut self,
        top_left: Point,
        size: Size,
        fill: impl Into<Fill>,
    ) {
        self.fill(&Path::rectangle(top_left, size), fill);
    }

    fn fill_text(&mut self, text: impl Into<Text>) {
        let mut text = text.into();
        let (x, y) = self.transform.apply(text.position.x, text.position.y);
        text.position = Point::new(x, y);

        self.shapes.push(Shape::Text {
            text,
            clip: self.clip_bounds,
        });
    }

    fn draw_image(&mut self, _bounds: Rectangle, _image: impl Into<Image>) {}

    fn into_geometry(self) -> Geometry {
        Geometry(Rc::from(self.shapes))
    }
}
