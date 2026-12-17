//! A tour of the extra widgets on a round screen, one page at a time:
//!
//! - **Dial**: an [`arc`] sets a level, two [`led`]s follow it.
//! - **Gauge**: a [`gauge`] shows the level with a red zone.
//! - **Mode**: a [`roller`] picks a mode; a [`spinner`] turns while it is
//!   applied.
//! - **History**: a [`chart`] of the level, sampled every second.
//! - **Clock**: a [`clock`] that ticks every second, with a [`battery`], a
//!   [`wifi`] and a [`signal`] indicator that follow the level.
//! - **Settings**: a [`list`] of switches that shows a [`toast`] when one is
//!   tapped, and a [`spinbox`] for the brightness.
//! - **Calendar**: a [`calendar`] with arrows to change the month.
//!
//! The pages are the tiles of a [`tile_view`]: swipe left or right to turn
//! them; the dots at the bottom show the page.
use alloc::collections::VecDeque;

use iced_embedded_graphics::core::time::{Duration, Instant};
use iced_embedded_graphics::core::{
    Color, Element, Length, Padding, alignment,
};
use iced_embedded_graphics::extra_widgets::calendar::Date;
use iced_embedded_graphics::extra_widgets::list::item;
use iced_embedded_graphics::extra_widgets::toast::Position;
use iced_embedded_graphics::extra_widgets::{
    arc, battery, calendar, chart, clock, gauge, led, list, roller, signal,
    spinbox, spinner, tile_view, toast, wifi,
};
use iced_embedded_graphics::runtime::futures::{Subscription, time};
use iced_embedded_graphics::runtime::{Program, Task};
use iced_embedded_graphics::widget::{
    Space, Theme, center, column, container, row, stack, text,
};

use crate::R;

/// The modes of the [`roller`].
pub const MODES: [&str; 5] = ["Off", "Eco", "Comfort", "Boost", "Away"];

/// How many samples the history chart keeps.
const HISTORY: usize = 30;

/// Levels above this are in the red zone.
const HIGH: f32 = 80.0;

/// The red of the zone and the warning LED.
const RED: Color = Color::from_rgb(1.0, 0.3, 0.3);

/// The time the clock starts at: 10:08:30, in seconds since midnight.
const START: u32 = 10 * 3600 + 8 * 60 + 30;

/// The date the calendar starts at, and calls today.
pub const TODAY: Date = Date {
    year: 2026,
    month: 12,
    day: 17,
};

/// The switches of the settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// Wi-Fi.
    Wifi,
    /// Sound.
    Sound,
}

/// The pages of the tour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// The arc and the LEDs.
    #[default]
    Dial,
    /// The gauge.
    Gauge,
    /// The roller and the spinner.
    Mode,
    /// The chart.
    History,
    /// The clock and the status icons.
    Clock,
    /// The list, the spinbox and the toast.
    Settings,
    /// The calendar.
    Calendar,
}

impl Page {
    /// The pages, in order.
    pub const ALL: [Page; 7] = [
        Page::Dial,
        Page::Gauge,
        Page::Mode,
        Page::History,
        Page::Clock,
        Page::Settings,
        Page::Calendar,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }
}

/// The extra widgets tour.
#[derive(Debug, Clone)]
pub struct ExtraWidgets {
    /// The level set with the arc, from 0 to 100.
    pub level: f32,
    /// The page shown.
    pub page: Page,
    /// The mode picked with the roller.
    pub mode: &'static str,
    /// Seconds left until the mode is applied (the spinner turns).
    pub applying: u8,
    /// The level, sampled every second.
    pub history: VecDeque<f32>,
    /// The time of the clock, in seconds since midnight.
    pub seconds: u32,
    /// Whether Wi-Fi is switched on.
    pub wifi: bool,
    /// Whether sound is switched on.
    pub sound: bool,
    /// The brightness set with the spinbox, a multiple of 10.
    pub brightness: u8,
    /// Whether the toast of the settings is shown.
    pub saved: bool,
    /// The year of the month the calendar shows.
    pub year: i32,
    /// The month the calendar shows, from 1.
    pub month: u8,
    /// The day picked in the calendar.
    pub picked: Option<Date>,
}

impl Default for ExtraWidgets {
    fn default() -> Self {
        Self {
            level: 40.0,
            page: Page::default(),
            mode: MODES[2],
            applying: 0,
            history: VecDeque::new(),
            seconds: START,
            wifi: true,
            sound: false,
            brightness: 70,
            saved: false,
            year: TODAY.year,
            month: TODAY.month,
            picked: None,
        }
    }
}

/// The messages of [`ExtraWidgets`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Message {
    /// The arc was dragged.
    LevelChanged(f32),
    /// The roller picked a mode.
    ModeSelected(&'static str),
    /// A swipe turned the page.
    PageChanged(Page),
    /// A second went by.
    Tick(Instant),
    /// A row of the settings was tapped.
    Toggled(Switch),
    /// The brightness was stepped.
    Brightness(u8),
    /// The toast of the settings timed out, or was tapped.
    HideToast,
    /// A day was tapped in the calendar.
    DayPicked(Date),
    /// The calendar goes to another month.
    MonthChanged(i32, u8),
}

impl Program for ExtraWidgets {
    type Message = Message;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::LevelChanged(level) => self.level = level,
            Message::ModeSelected(mode) => {
                if mode != self.mode {
                    self.mode = mode;
                    self.applying = 2;
                }
            }
            Message::PageChanged(page) => self.page = page,
            Message::Toggled(switch) => {
                match switch {
                    Switch::Wifi => self.wifi = !self.wifi,
                    Switch::Sound => self.sound = !self.sound,
                }

                self.saved = true;
            }
            Message::Brightness(brightness) => self.brightness = brightness,
            Message::HideToast => self.saved = false,
            Message::DayPicked(day) => self.picked = Some(day),
            Message::MonthChanged(year, month) => {
                self.year = year;
                self.month = month;
            }
            Message::Tick(_) => {
                self.seconds = (self.seconds + 1) % 86_400;
                self.applying = self.applying.saturating_sub(1);

                if self.history.len() == HISTORY {
                    let _ = self.history.pop_front();
                }

                self.history.push_back(self.level);
            }
        }

        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        time::every(Duration::from_secs(1)).map(Message::Tick)
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        let dial: Element<'_, Message, Theme, R> = stack![
            center(
                arc(0.0..=100.0, self.level)
                    .on_change(Message::LevelChanged)
                    .step(1.0)
                    .thickness(14)
                    .size(224),
            ),
            center(
                column![
                    text!("{:.0}%", self.level).size(32),
                    row![
                        led().size(28).brightness(self.level / 100.0),
                        led().size(28).color(RED).on(self.level > HIGH),
                    ]
                    .spacing(12),
                ]
                .spacing(8)
                .align_x(alignment::Horizontal::Center),
            ),
        ]
        .into();

        let gauge: Element<'_, Message, Theme, R> = stack![
            center(
                gauge(0.0..=100.0, self.level)
                    .section(HIGH..=100.0, RED)
                    .ticks(5, 4)
                    .label_size(14)
                    .size(224),
            ),
            // Below the hub of the needle.
            container(text!("{:.0}%", self.level).size(20))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Center)
                .padding(Padding::ZERO.top(150)),
        ]
        .into();

        let mode: Element<'_, Message, Theme, R> = center(
            column![
                text("Mode").size(14),
                roller(MODES, Some(self.mode), Message::ModeSelected)
                    .text_size(18)
                    .width(120),
                if self.applying > 0 {
                    Element::from(spinner().size(28))
                } else {
                    Space::new().height(28).into()
                },
            ]
            .spacing(8)
            .align_x(alignment::Horizontal::Center),
        )
        .into();

        let history: Element<'_, Message, Theme, R> = center(
            column![
                text("History").size(14),
                chart()
                    .series(&self.history, Color::from_rgb8(0xff, 0x8a, 0x3d))
                    .range(0.0..=100.0)
                    .width(176)
                    .height(96),
                text!("{:.0}%", self.level).size(14),
            ]
            .spacing(6)
            .align_x(alignment::Horizontal::Center),
        )
        .into();

        let (hour, minute, second) = (
            (self.seconds / 3600) as u8,
            (self.seconds / 60 % 60) as u8,
            (self.seconds % 60) as u8,
        );
        let clock: Element<'_, Message, Theme, R> = center(
            column![
                row![
                    signal((self.level / 25.0) as u8),
                    wifi((self.level / 34.0) as u8),
                    battery(self.level / 100.0).charging(self.applying > 0),
                ]
                .spacing(10)
                .align_y(alignment::Vertical::Center),
                clock(hour, minute).second(second).numbers(true).size(150),
                text!("{hour:02}:{minute:02}").size(14),
            ]
            .spacing(6)
            .align_x(alignment::Horizontal::Center),
        )
        .into();

        let on = |on| if on { "On" } else { "Off" };
        let switches = list()
            .row_height(30)
            .text_size(16)
            .width(170)
            .push(
                item("Wi-Fi")
                    .icon(wifi(if self.wifi { 3 } else { 0 }))
                    .detail(on(self.wifi))
                    .on_press(Message::Toggled(Switch::Wifi)),
            )
            .push(
                item("Sound")
                    .detail(on(self.sound))
                    .on_press(Message::Toggled(Switch::Sound)),
            );
        let mut settings = stack![center(
            column![
                text("Settings").size(14),
                switches,
                text("Brightness").size(14),
                spinbox(10..=100, self.brightness, Message::Brightness)
                    .step(10)
                    .width(150)
                    .height(28)
                    .text_size(14),
            ]
            .spacing(6)
            .align_x(alignment::Horizontal::Center),
        )];

        if self.saved {
            // Under the spinbox: the pill is narrow enough for the rim.
            settings = settings.push(
                toast("Saved")
                    .position(Position::Bottom)
                    .duration(Duration::from_secs(2))
                    .on_timeout(Message::HideToast),
            );
        }

        let calendar: Element<'_, Message, Theme, R> = center(
            calendar(self.year, self.month)
                .today(TODAY)
                .selected(self.picked)
                .on_select(Message::DayPicked)
                .on_month_change(Message::MonthChanged)
                .text_size(11)
                .width(168),
        )
        .into();

        tile_view(self.page.index(), |page| {
            Message::PageChanged(Page::ALL[page])
        })
        .push(dial)
        .push(gauge)
        .push(mode)
        .push(history)
        .push(clock)
        .push(Element::from(settings))
        .push(calendar)
        .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}
