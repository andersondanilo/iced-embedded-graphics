//! A tour of the extra widgets on a round screen, one page at a time:
//!
//! - **Dial**: an [`arc`] sets a level, two [`led`]s follow it.
//! - **Gauge**: a [`gauge`] shows the level with a red zone.
//! - **Mode**: a [`roller`] picks a mode; a [`spinner`] turns while it is
//!   applied.
//! - **History**: a [`chart`] of the level, sampled every second.
//!
//! The `<` and `>` buttons in the gap at the bottom of the circle turn the
//! pages.
use alloc::collections::VecDeque;

use iced_embedded_graphics::core::time::{Duration, Instant};
use iced_embedded_graphics::core::{
    Color, Element, Length, Padding, alignment,
};
use iced_embedded_graphics::extra_widgets::{
    arc, chart, gauge, led, roller, spinner,
};
use iced_embedded_graphics::runtime::futures::{Subscription, time};
use iced_embedded_graphics::runtime::{Program, Task};
use iced_embedded_graphics::widget::{
    Space, Theme, button, center, column, container, row, stack, text,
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
}

impl Page {
    const ALL: [Page; 4] = [Page::Dial, Page::Gauge, Page::Mode, Page::History];

    fn index(self) -> usize {
        Self::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }

    fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    fn previous(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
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
}

impl Default for ExtraWidgets {
    fn default() -> Self {
        Self {
            level: 40.0,
            page: Page::default(),
            mode: MODES[2],
            applying: 0,
            history: VecDeque::new(),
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
    /// The `>` button was pressed.
    Next,
    /// The `<` button was pressed.
    Previous,
    /// A second went by.
    Tick(Instant),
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
            Message::Next => self.page = self.page.next(),
            Message::Previous => self.page = self.page.previous(),
            Message::Tick(_) => {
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
        let page: Element<'_, Message, Theme, R> = match self.page {
            Page::Dial => stack![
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
            .into(),
            Page::Gauge => stack![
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
            .into(),
            Page::Mode => center(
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
            .into(),
            Page::History => center(
                column![
                    text("History").size(14),
                    chart()
                        .series(
                            &self.history,
                            Color::from_rgb8(0xff, 0x8a, 0x3d)
                        )
                        .range(0.0..=100.0)
                        .width(176)
                        .height(96),
                    text!("{:.0}%", self.level).size(14),
                ]
                .spacing(6)
                .align_x(alignment::Horizontal::Center),
            )
            .into(),
        };

        let turn = |label| button(text(label).size(16).center()).width(40);

        let pages = container(
            row![
                turn("<").on_press(Message::Previous),
                turn(">").on_press(Message::Next),
            ]
            .spacing(16),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(alignment::Horizontal::Center)
        .align_y(alignment::Vertical::Bottom)
        .padding(14);

        stack![page, pages].into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}
