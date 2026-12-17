//! A calendar: a month as a grid of days, with the month and year on top
//! and arrows to change the month, like LVGL's calendar. Tap a day to select
//! it.
//!
//! The application keeps the month shown and the selected day. The calendar
//! sends the day tapped to [`on_select`](Calendar::on_select) and the month
//! the arrows go to to [`on_month_change`](Calendar::on_month_change); the
//! arrows only show up with the latter. Days of the neighbouring months
//! fill the grid, dimmed, and cannot be selected.
//!
//! Like a [`list`](mod@super::list), a day is selected when the finger lifts
//! close to where it went down, so a calendar on a page of a
//! [`tile_view`](mod@super::tile_view) can still be swiped. Dates are
//! computed with integers (the proleptic Gregorian calendar), and the
//! application gives the calendar today's date: it has no clock.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # use iced_embedded_graphics::extra_widgets::calendar::Date;
//! # #[derive(Debug, Clone)]
//! # enum Message { Pick(Date), Month(i32, u8) }
//! # struct Planner { year: i32, month: u8, picked: Option<Date>, today: Date }
//! # impl Planner {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::calendar;
//!
//! calendar(self.year, self.month)
//!     .selected(self.picked)
//!     .today(self.today)
//!     .on_select(Message::Pick)
//!     .on_month_change(Message::Month)
//! # .into()
//! # }
//! # }
//! ```
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Border, Clipboard, Color, Element, Event, Font, Layout, Length,
    Pixels, Point, Rectangle, Shell, Size, Widget, alignment, font, mouse,
    renderer,
};

/// How far (in logical pixels) a finger may move and still tap a day.
const SLOP: f32 = 8.0;
/// The weeks the grid always has: enough for any month.
const WEEKS: usize = 6;
/// The rows of the grid: the title, the weekdays and the weeks.
const ROWS: usize = WEEKS + 2;
/// The space left around the highlight of a day.
const INSET: f32 = 2.0;

/// The names of the months, in English.
pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The short names of the days of the week, in English, from Monday.
pub const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

/// A day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weekday {
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
    /// Sunday.
    Sunday,
}

impl Weekday {
    /// The days of the week, from Monday.
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    /// How many days after Monday it is: 0 for Monday, 6 for Sunday.
    pub fn from_monday(self) -> u8 {
        match self {
            Weekday::Monday => 0,
            Weekday::Tuesday => 1,
            Weekday::Wednesday => 2,
            Weekday::Thursday => 3,
            Weekday::Friday => 4,
            Weekday::Saturday => 5,
            Weekday::Sunday => 6,
        }
    }
}

/// A day, in the proleptic Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    /// The year.
    pub year: i32,
    /// The month, from 1 (January) to 12.
    pub month: u8,
    /// The day of the month, from 1.
    pub day: u8,
}

impl Date {
    /// Creates a [`Date`], keeping the month between 1 and 12 and the day
    /// within the month.
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        let month = month.clamp(1, 12);

        Self {
            year,
            month,
            day: day.clamp(1, days_in_month(year, month)),
        }
    }

    /// The day of the week.
    pub fn weekday(self) -> Weekday {
        weekday(self.year, self.month, self.day)
    }
}

/// Whether `year` has a 29th of February.
pub fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// How many days `month` (1 to 12) has in `year`.
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The day of the week of a date (Sakamoto's method).
fn weekday(year: i32, month: u8, day: u8) -> Weekday {
    const OFFSET: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];

    let month = month.clamp(1, 12);
    let y = if month < 3 { year - 1 } else { year };
    // 0 is Sunday.
    let sunday_first = (y + y.div_euclid(4) - y.div_euclid(100)
        + y.div_euclid(400)
        + OFFSET[usize::from(month) - 1]
        + i32::from(day))
    .rem_euclid(7);

    Weekday::ALL[((sunday_first + 6) % 7) as usize]
}

/// The month before `month` of `year`.
pub fn previous_month(year: i32, month: u8) -> (i32, u8) {
    if month <= 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

/// The month after `month` of `year`.
pub fn next_month(year: i32, month: u8) -> (i32, u8) {
    if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

/// Creates a [`Calendar`] showing `month` (1 to 12) of `year`.
pub fn calendar<'a, Message, Theme>(
    year: i32,
    month: u8,
) -> Calendar<'a, Message, Theme>
where
    Theme: Catalog,
{
    Calendar::new(year, month)
}

/// A month as a grid of days. See the [module documentation](self).
pub struct Calendar<'a, Message, Theme>
where
    Theme: Catalog,
{
    year: i32,
    month: u8,
    selected: Option<Date>,
    today: Option<Date>,
    first_weekday: Weekday,
    month_names: [&'a str; 12],
    weekday_names: [&'a str; 7],
    on_select: Option<Box<dyn Fn(Date) -> Message + 'a>>,
    on_month_change: Option<Box<dyn Fn(i32, u8) -> Message + 'a>>,
    text_size: Option<Pixels>,
    width: Length,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme> Calendar<'a, Message, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`Calendar`] showing `month` (1 to 12) of `year`, with the
    /// weeks starting on Monday and the names in English. It only shows the
    /// month until it gets an [`on_select`](Self::on_select) or an
    /// [`on_month_change`](Self::on_month_change).
    pub fn new(year: i32, month: u8) -> Self {
        Self {
            year,
            month: month.clamp(1, 12),
            selected: None,
            today: None,
            first_weekday: Weekday::Monday,
            month_names: MONTHS,
            weekday_names: WEEKDAYS,
            on_select: None,
            on_month_change: None,
            text_size: None,
            width: Length::Fixed(196.0),
            class: Theme::default(),
        }
    }

    /// Sets the day shown as selected.
    pub fn selected(mut self, selected: Option<Date>) -> Self {
        self.selected = selected;
        self
    }

    /// Sets today's date, which is marked in the grid.
    pub fn today(mut self, today: Date) -> Self {
        self.today = Some(today);
        self
    }

    /// Makes the days of the month selectable: `on_select` is called with
    /// the day tapped.
    pub fn on_select(
        mut self,
        on_select: impl Fn(Date) -> Message + 'a,
    ) -> Self {
        self.on_select = Some(Box::new(on_select));
        self
    }

    /// Shows arrows to go to the previous and next months: `on_month_change`
    /// is called with the year and month to show.
    pub fn on_month_change(
        mut self,
        on_month_change: impl Fn(i32, u8) -> Message + 'a,
    ) -> Self {
        self.on_month_change = Some(Box::new(on_month_change));
        self
    }

    /// Sets the day the weeks start on (Monday by default).
    pub fn first_weekday(mut self, weekday: Weekday) -> Self {
        self.first_weekday = weekday;
        self
    }

    /// Sets the names of the months, from January, e.g. to translate them.
    pub fn month_names(mut self, names: [&'a str; 12]) -> Self {
        self.month_names = names;
        self
    }

    /// Sets the short names of the days of the week, **from Monday**, whatever
    /// the first day shown is.
    pub fn weekday_names(mut self, names: [&'a str; 7]) -> Self {
        self.weekday_names = names;
        self
    }

    /// Sets the size of the text (seven eighths of the default size by
    /// default, so that the grid fits a small screen). The rows are 10 pixels
    /// higher than the text.
    pub fn text_size(mut self, size: impl Into<Pixels>) -> Self {
        self.text_size = Some(size.into());
        self
    }

    /// Sets the width of the calendar, seven columns (196 by default).
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the style of the calendar.
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the calendar.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    fn text_pixels<Renderer: text::Renderer>(
        &self,
        renderer: &Renderer,
    ) -> Pixels {
        self.text_size.unwrap_or_else(|| {
            Pixels(libm::roundf(renderer.default_size().0 * 7.0 / 8.0))
        })
    }

    fn row_height<Renderer: text::Renderer>(&self, renderer: &Renderer) -> f32 {
        libm::roundf(self.text_pixels(renderer).0 + 10.0)
    }

    /// The date of the `index`th cell of the grid (0 to 41), and whether it
    /// is in the month shown.
    fn cell_date(&self, index: usize) -> (Date, bool) {
        let first = weekday(self.year, self.month, 1);
        let offset = (i32::from(first.from_monday())
            - i32::from(self.first_weekday.from_monday()))
        .rem_euclid(7);
        let day = index as i32 - offset + 1;
        let length = i32::from(days_in_month(self.year, self.month));

        if day < 1 {
            let (year, month) = previous_month(self.year, self.month);
            let before = i32::from(days_in_month(year, month));

            (Date::new(year, month, (before + day) as u8), false)
        } else if day > length {
            let (year, month) = next_month(self.year, self.month);

            (Date::new(year, month, (day - length) as u8), false)
        } else {
            (Date::new(self.year, self.month, day as u8), true)
        }
    }

    /// The area of the cell of a column and a row of the grid, in
    /// `bounds`. Row 0 is the title, row 1 the weekdays.
    fn cell(
        &self,
        bounds: Rectangle,
        row_height: f32,
        col: usize,
        row: usize,
    ) -> Rectangle {
        let width = bounds.width / 7.0;

        Rectangle::new(
            Point::new(
                bounds.x + col as f32 * width,
                bounds.y + row as f32 * row_height,
            ),
            Size::new(width, row_height),
        )
    }

    /// What is under `point` and can be tapped.
    fn target_at(
        &self,
        bounds: Rectangle,
        row_height: f32,
        point: Point,
    ) -> Option<Target> {
        if !bounds.contains(point) {
            return None;
        }

        let row = ((point.y - bounds.y) / row_height) as usize;
        let col =
            (((point.x - bounds.x) / (bounds.width / 7.0)) as usize).min(6);

        match row {
            0 if self.on_month_change.is_some() => {
                let arrow = arrow_width(row_height);

                if point.x - bounds.x < arrow {
                    Some(Target::Previous)
                } else if bounds.x + bounds.width - point.x < arrow {
                    Some(Target::Next)
                } else {
                    None
                }
            }
            2..ROWS if self.on_select.is_some() => {
                let index = (row - 2) * 7 + col;

                self.cell_date(index).1.then_some(Target::Day(index))
            }
            _ => None,
        }
    }
}

/// The width of the area of each arrow.
fn arrow_width(row_height: f32) -> f32 {
    row_height * 1.5
}

/// Something of a calendar that can be tapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Previous,
    Next,
    /// The cell of the grid with that index.
    Day(usize),
}

/// A finger that went down on a target.
#[derive(Debug, Clone, Copy)]
struct Press {
    target: Target,
    origin: Point,
}

/// The state of a [`Calendar`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    press: Option<Press>,
}

/// Whether two points are close enough to be the same tap.
fn near(a: Point, b: Point) -> bool {
    let (dx, dy) = (a.x - b.x, a.y - b.y);

    dx * dx + dy * dy <= SLOP * SLOP
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Calendar<'_, Message, Theme>
where
    Theme: Catalog,
    Renderer: text::Renderer<Font = Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        layout::atomic(
            limits,
            self.width,
            Length::Fixed(ROWS as f32 * self.row_height(renderer)),
        )
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let row_height = self.row_height(renderer);
        let state = tree.state.downcast_mut::<State>();

        match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) => {
                state.press =
                    self.target_at(bounds, row_height, point).map(|target| {
                        Press {
                            target,
                            origin: point,
                        }
                    });

                if state.press.is_some() {
                    shell.request_redraw();
                }
            }
            Some(Pointer::Moved(point)) => {
                // A drag is not a tap: leave it to whoever swipes.
                if let Some(press) = state.press
                    && !near(press.origin, point)
                {
                    state.press = None;
                    shell.request_redraw();
                }
            }
            Some(Pointer::Released(point)) => {
                let Some(press) = state.press.take() else {
                    return;
                };

                shell.request_redraw();

                let Some(point) = point else {
                    return;
                };

                if !near(press.origin, point)
                    || self.target_at(bounds, row_height, point)
                        != Some(press.target)
                {
                    return;
                }

                match press.target {
                    Target::Day(index) => {
                        if let Some(on_select) = &self.on_select {
                            shell.publish(on_select(self.cell_date(index).0));
                        }
                    }
                    Target::Previous | Target::Next => {
                        if let Some(on_month_change) = &self.on_month_change {
                            let (year, month) = if press.target == Target::Next
                            {
                                next_month(self.year, self.month)
                            } else {
                                previous_month(self.year, self.month)
                            };

                            shell.publish(on_month_change(year, month));
                        }
                    }
                }
            }
            None => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let row_height = self.row_height(renderer);

        match cursor
            .position()
            .and_then(|p| self.target_at(layout.bounds(), row_height, p))
        {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::None,
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let row_height = self.row_height(renderer);
        let size = self.text_pixels(renderer);
        let font = renderer.default_font();
        let bold = Font {
            weight: font::Weight::Bold,
            ..font
        };
        let pressed =
            tree.state.downcast_ref::<State>().press.map(|p| p.target);
        let hovered = cursor
            .position()
            .and_then(|p| self.target_at(bounds, row_height, p));

        let write = |renderer: &mut Renderer,
                     area: Rectangle,
                     content: String,
                     font: Font,
                     style: Style| {
            if !matches!(style.background, Background::Color(c) if c.a == 0.0)
                || style.border.width > 0.0
            {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: area.shrink(INSET),
                        border: style.border,
                        ..renderer::Quad::default()
                    },
                    style.background,
                );
            }

            renderer.fill_text(
                text::Text {
                    content,
                    bounds: area.size(),
                    size,
                    line_height: LineHeight::default(),
                    font,
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: Shaping::Basic,
                    wrapping: Wrapping::None,
                },
                area.center(),
                style.text_color,
                *viewport,
            );
        };

        // The title and its arrows.
        let title = Rectangle::new(
            bounds.position(),
            Size::new(bounds.width, row_height),
        );
        let look = |status| theme.style(&self.class, status);
        let arrow = arrow_width(row_height);

        write(
            renderer,
            Rectangle::new(
                Point::new(title.x + arrow, title.y),
                Size::new((title.width - 2.0 * arrow).max(0.0), row_height),
            ),
            format!(
                "{} {}",
                self.month_names[usize::from(self.month) - 1],
                self.year
            ),
            bold,
            look(Status::Title),
        );

        if self.on_month_change.is_some() {
            for (target, x, glyph) in [
                (Target::Previous, title.x, "<"),
                (Target::Next, title.x + title.width - arrow, ">"),
            ] {
                let status = if pressed == Some(target) {
                    Status::Pressed
                } else if hovered == Some(target) {
                    Status::Hovered
                } else {
                    Status::Title
                };

                write(
                    renderer,
                    Rectangle::new(
                        Point::new(x, title.y),
                        Size::new(arrow, row_height),
                    ),
                    glyph.into(),
                    bold,
                    look(status),
                );
            }
        }

        // The weekdays, from the first day of the week.
        for col in 0..7 {
            let weekday =
                (usize::from(self.first_weekday.from_monday()) + col) % 7;

            write(
                renderer,
                self.cell(bounds, row_height, col, 1),
                self.weekday_names[weekday].into(),
                font,
                look(Status::Weekday),
            );
        }

        // The days.
        for index in 0..WEEKS * 7 {
            let (date, inside) = self.cell_date(index);
            let target = Target::Day(index);
            let status = if !inside {
                Status::Outside
            } else if pressed == Some(target) {
                Status::Pressed
            } else if self.selected == Some(date) {
                Status::Selected
            } else if self.today == Some(date) {
                Status::Today
            } else if hovered == Some(target) {
                Status::Hovered
            } else {
                Status::Day
            };

            write(
                renderer,
                self.cell(bounds, row_height, index % 7, 2 + index / 7),
                format!("{}", date.day),
                font,
                look(status),
            );
        }
    }
}

impl<'a, Message, Theme, Renderer> From<Calendar<'a, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(calendar: Calendar<'a, Message, Theme>) -> Self {
        Element::new(calendar)
    }
}

/// The status of a part of a [`Calendar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A day of the month.
    Day,
    /// A day of the month with the cursor over it, or an arrow.
    Hovered,
    /// A day or an arrow with the finger on it.
    Pressed,
    /// Today, if it is not the selected day.
    Today,
    /// The [selected](Calendar::selected) day.
    Selected,
    /// A day of the previous or next month.
    Outside,
    /// The names of the days of the week.
    Weekday,
    /// The month and year, and the arrows.
    Title,
}

/// The appearance of a part of a [`Calendar`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the cell, inside a margin of 2 pixels.
    pub background: Background,
    /// The color of the text.
    pub text_color: Color,
    /// The border of the cell, inside the same margin.
    pub border: Border,
}

/// The theme catalog of a [`Calendar`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class with the given status.
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}

/// A styling function for a [`Calendar`].
pub type StyleFn<'a, Theme> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

impl Catalog for iced_widget::Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// The default style of a [`Calendar`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme, status: Status) -> Style {
    let palette = theme.extended_palette();
    let text = palette.background.base.text;
    let mut border = Border {
        radius: 6.0.into(),
        ..Border::default()
    };
    let (background, text_color) = match status {
        Status::Day | Status::Title => (Color::TRANSPARENT, text),
        Status::Hovered => {
            (palette.background.weak.color, palette.background.weak.text)
        }
        Status::Pressed => (
            palette.background.strong.color,
            palette.background.strong.text,
        ),
        Status::Today => {
            border.color = palette.primary.base.color;
            border.width = 1.0;

            (Color::TRANSPARENT, text)
        }
        Status::Selected => {
            (palette.primary.base.color, palette.primary.base.text)
        }
        Status::Outside => (Color::TRANSPARENT, text.scale_alpha(0.3)),
        Status::Weekday => (Color::TRANSPARENT, palette.primary.base.color),
    };

    Style {
        background: background.into(),
        text_color,
        border,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type C = Calendar<'static, Date, iced_widget::Theme>;

    #[test]
    fn leap_years_and_month_lengths() {
        assert!(is_leap_year(2024));
        assert!(is_leap_year(2000));
        assert!(!is_leap_year(1900));
        assert!(!is_leap_year(2023));

        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2023, 2), 28);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2026, 4), 30);
        assert_eq!(days_in_month(2026, 12), 31);
    }

    #[test]
    fn weekdays_of_known_dates() {
        assert_eq!(Date::new(1970, 1, 1).weekday(), Weekday::Thursday);
        assert_eq!(Date::new(2000, 1, 1).weekday(), Weekday::Saturday);
        assert_eq!(Date::new(2024, 2, 29).weekday(), Weekday::Thursday);
        assert_eq!(Date::new(2026, 12, 1).weekday(), Weekday::Tuesday);
        assert_eq!(Date::new(2026, 12, 17).weekday(), Weekday::Thursday);
        assert_eq!(Date::new(2023, 3, 5).weekday(), Weekday::Sunday);
        assert_eq!(Date::new(2023, 3, 6).weekday(), Weekday::Monday);
        // Before year 1 still follows the cycle of 400 years.
        assert_eq!(
            Date::new(-400, 1, 1).weekday(),
            Date::new(0, 1, 1).weekday()
        );
    }

    #[test]
    fn dates_are_kept_valid() {
        assert_eq!(
            Date::new(2023, 2, 31),
            Date {
                year: 2023,
                month: 2,
                day: 28
            }
        );
        assert_eq!(
            Date::new(2024, 13, 0),
            Date {
                year: 2024,
                month: 12,
                day: 1
            }
        );
        assert!(Date::new(2026, 12, 31) > Date::new(2026, 12, 3));
        assert!(Date::new(2027, 1, 1) > Date::new(2026, 12, 31));
    }

    #[test]
    fn months_roll_over_the_year() {
        assert_eq!(previous_month(2027, 1), (2026, 12));
        assert_eq!(previous_month(2026, 7), (2026, 6));
        assert_eq!(next_month(2026, 12), (2027, 1));
        assert_eq!(next_month(2026, 7), (2026, 8));
    }

    #[test]
    fn the_grid_starts_on_the_first_weekday_and_fills_with_other_months() {
        // December 2026 starts on a Tuesday.
        let monday = C::new(2026, 12);

        assert_eq!(monday.cell_date(0), (Date::new(2026, 11, 30), false));
        assert_eq!(monday.cell_date(1), (Date::new(2026, 12, 1), true));
        assert_eq!(monday.cell_date(31), (Date::new(2026, 12, 31), true));
        assert_eq!(monday.cell_date(32), (Date::new(2027, 1, 1), false));
        assert_eq!(monday.cell_date(41), (Date::new(2027, 1, 10), false));

        // With weeks from Sunday, the 1st is in the third column.
        let sunday = C::new(2026, 12).first_weekday(Weekday::Sunday);

        assert_eq!(sunday.cell_date(2), (Date::new(2026, 12, 1), true));
        assert_eq!(sunday.cell_date(1), (Date::new(2026, 11, 30), false));

        // January shows the end of the last year.
        assert_eq!(
            C::new(2027, 1).cell_date(0),
            (Date::new(2026, 12, 28), false)
        );
    }

    #[test]
    fn every_month_fits_the_grid() {
        for month in 1..=12 {
            for first in Weekday::ALL {
                let calendar = C::new(2024, month).first_weekday(first);
                let inside =
                    (0..WEEKS * 7).filter(|&i| calendar.cell_date(i).1).count();

                assert_eq!(inside, usize::from(days_in_month(2024, month)));
            }
        }
    }

    mod touch {
        use super::*;
        use embedded_graphics::pixelcolor::Rgb888;
        use iced_core::clipboard;
        use iced_core::touch::{self, Finger};
        use iced_runtime::user_interface::{Cache, UserInterface};

        #[derive(Debug, Clone, PartialEq)]
        enum Msg {
            Day(Date),
            Month(i32, u8),
        }

        type R = crate::Renderer<Rgb888>;

        fn finger(
            x: f32,
            y: f32,
            what: fn(Finger, Point) -> touch::Event,
        ) -> Event {
            Event::Touch(what(Finger(0), Point::new(x, y)))
        }

        fn press(x: f32, y: f32) -> Event {
            finger(x, y, |id, position| touch::Event::FingerPressed {
                id,
                position,
            })
        }

        fn drag(x: f32, y: f32) -> Event {
            finger(x, y, |id, position| touch::Event::FingerMoved {
                id,
                position,
            })
        }

        fn lift(x: f32, y: f32) -> Event {
            finger(x, y, |id, position| touch::Event::FingerLifted {
                id,
                position,
            })
        }

        /// Plays `events` on a calendar of 196 × 192 (columns of 28 and rows
        /// of 24).
        fn play(
            year: i32,
            month: u8,
            events: &[Event],
        ) -> alloc::vec::Vec<Msg> {
            let mut renderer = R::new();
            let element: Element<'_, Msg, iced_widget::Theme, R> =
                calendar(year, month)
                    .text_size(14)
                    .on_select(Msg::Day)
                    .on_month_change(Msg::Month)
                    .into();
            let mut ui = UserInterface::build(
                element,
                Size::new(196.0, 192.0),
                Cache::default(),
                &mut renderer,
            );
            let mut messages = alloc::vec::Vec::new();

            for event in events {
                let _ = ui.update(
                    core::slice::from_ref(event),
                    mouse::Cursor::Unavailable,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
            }

            messages
        }

        fn tap(year: i32, month: u8, x: f32, y: f32) -> alloc::vec::Vec<Msg> {
            play(year, month, &[press(x, y), lift(x, y)])
        }

        #[test]
        fn a_tap_on_a_day_of_the_month_selects_it() {
            // The 17th of December 2026 is in the fourth column of the
            // third week (the grid's fifth row).
            assert_eq!(
                tap(2026, 12, 98.0, 108.0),
                [Msg::Day(Date::new(2026, 12, 17))]
            );
            // The 1st is in the second column of the first week.
            assert_eq!(
                tap(2026, 12, 42.0, 60.0),
                [Msg::Day(Date::new(2026, 12, 1))]
            );
        }

        #[test]
        fn days_of_other_months_the_title_and_the_weekdays_do_nothing() {
            // The 30th of November, in the first cell.
            assert!(tap(2026, 12, 14.0, 60.0).is_empty());
            // The title, between the arrows, and the weekdays.
            assert!(tap(2026, 12, 98.0, 12.0).is_empty());
            assert!(tap(2026, 12, 98.0, 36.0).is_empty());
        }

        #[test]
        fn the_arrows_change_the_month() {
            assert_eq!(tap(2026, 12, 10.0, 12.0), [Msg::Month(2026, 11)]);
            assert_eq!(tap(2026, 12, 186.0, 12.0), [Msg::Month(2027, 1)]);
            assert_eq!(tap(2027, 1, 10.0, 12.0), [Msg::Month(2026, 12)]);
        }

        #[test]
        fn a_drag_is_not_a_tap() {
            let swipe =
                [press(98.0, 108.0), drag(60.0, 108.0), lift(20.0, 108.0)];
            assert!(play(2026, 12, &swipe).is_empty());

            // Nor is a finger that lifts on another day.
            let slid = [press(98.0, 108.0), lift(126.0, 108.0)];
            assert!(play(2026, 12, &slid).is_empty());
        }
    }
}
