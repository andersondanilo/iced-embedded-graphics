//! Drives a text input with the keyboard through `Instance`.
use super::layout::Frame;
use super::pages::{Action, Page};
use super::{Shape, keyboard};
use crate::Renderer;

use alloc::string::String;
use alloc::vec::Vec;
use embedded_graphics::pixelcolor::Rgb888;
use iced_core::Vector;
use iced_core::time::Instant;
use iced_core::touch::{self, Finger};
use iced_core::widget::operation::focusable;
use iced_core::widget::{Id, Operation, operation::Scrollable};
use iced_core::{Element, Event, Point, Rectangle, Size, clipboard, mouse};
use iced_runtime::{Instance, Program, Task};
use iced_widget::{Theme, button, column, scrollable, space, text_input};

type R = Renderer<Rgb888>;

const WIDTH: f32 = 240.0;
const HEIGHT: f32 = 240.0;

#[derive(Debug, Clone, PartialEq)]
enum Message {
    Input(String),
    Focus(bool),
    Submit,
}

struct Form {
    shape: Shape,
    drag_to_scroll: bool,
    value: String,
    keyboard: bool,
    submitted: usize,
    focus_changes: Vec<bool>,
}

impl Program for Form {
    type Message = Message;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Input(value) => self.value = value,
            Message::Focus(focused) => {
                self.keyboard = focused;
                self.focus_changes.push(focused);
            }
            Message::Submit => self.submitted += 1,
        }

        Task::none()
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        // Taller than the screen, so it scrolls.
        keyboard(
            scrollable(
                column![
                    text_input("Name", &self.value)
                        .id("name")
                        .on_input(Message::Input)
                        .on_submit(Message::Submit),
                    button("Go").on_press(Message::Submit),
                    space().height(400),
                ]
                .padding(40),
            )
            .id("form"),
        )
        .shape(self.shape)
        .drag_to_scroll(self.drag_to_scroll)
        .visible(self.keyboard)
        .on_focus_change(Message::Focus)
        .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}

struct Harness {
    instance: Instance<Form>,
    renderer: R,
}

impl Harness {
    fn new(shape: Shape) -> Self {
        Self {
            instance: Instance::new(
                Form {
                    shape,
                    drag_to_scroll: false,
                    value: String::new(),
                    keyboard: false,
                    submitted: 0,
                    focus_changes: Vec::new(),
                },
                Size::new(WIDTH, HEIGHT),
            ),
            renderer: R::new(),
        }
    }

    fn form(&self) -> &Form {
        self.instance.program()
    }

    fn update(&mut self) {
        let _ = self
            .instance
            .update(&mut self.renderer, &mut clipboard::Null);
    }

    fn tap(&mut self, position: Point) {
        let id = Finger(0);

        self.instance
            .queue_event(Event::Touch(touch::Event::FingerPressed {
                id,
                position,
            }));
        self.update();
        self.instance
            .queue_event(Event::Touch(touch::Event::FingerLifted {
                id,
                position,
            }));
        self.update();
    }

    /// Taps the input (inside the 40 px padding of the form).
    fn tap_input(&mut self) {
        self.tap(Point::new(60.0, 50.0));
    }

    /// Taps the first key of `page` doing `action`.
    fn tap_key(&mut self, page: Page, action: Action) {
        let frame = Frame::new(
            self.form().shape,
            Rectangle::with_size(Size::new(WIDTH, HEIGHT)),
        );
        let key = frame
            .keys(page)
            .into_iter()
            .find(|placed| placed.key.action == action)
            .unwrap_or_else(|| panic!("no {action:?} on {page:?}"));

        self.tap(key.cell.center());
    }

    fn type_letters(&mut self, letters: &str) {
        for c in letters.chars() {
            self.tap_key(Page::Letters, Action::Char(c));
        }
    }
}

#[test]
fn focusing_the_input_shows_the_keyboard() {
    let mut h = Harness::new(Shape::Rectangle);

    h.tap_input();
    assert!(h.form().keyboard);
    assert_eq!(h.form().focus_changes, [true]);
}

#[test]
fn typing_edits_the_focused_input() {
    for shape in [Shape::Rectangle, Shape::Round] {
        let mut h = Harness::new(shape);

        h.tap_input();
        h.type_letters("hey");
        assert_eq!(h.form().value, "hey", "{shape:?}");

        h.tap_key(Page::Letters, Action::Backspace);
        h.tap_key(Page::Letters, Action::Space);
        assert_eq!(h.form().value, "he ", "{shape:?}");

        // Taps on the keyboard never unfocus the input.
        assert!(h.form().keyboard, "{shape:?}");
        assert_eq!(h.form().focus_changes, [true], "{shape:?}");
    }
}

#[test]
fn shift_once_then_caps_lock() {
    let mut h = Harness::new(Shape::Rectangle);

    h.tap_input();
    h.tap_key(Page::Letters, Action::Shift);
    h.type_letters("ab");
    assert_eq!(h.form().value, "Ab");

    h.tap_key(Page::Letters, Action::Shift);
    h.tap_key(Page::Letters, Action::Shift);
    h.type_letters("cd");
    assert_eq!(h.form().value, "AbCD");
}

#[test]
fn pages_type_symbols_and_accents() {
    let mut h = Harness::new(Shape::Round);

    h.tap_input();
    h.type_letters("caf");
    h.tap_key(Page::Letters, Action::Page(Page::Accents));
    h.tap_key(Page::Accents, Action::Char('é'));
    h.tap_key(Page::Accents, Action::Page(Page::Symbols));
    h.tap_key(Page::Symbols, Action::Char('!'));
    h.tap_key(Page::Symbols, Action::Page(Page::Letters));
    h.tap_key(Page::Letters, Action::Space);
    // Shift applies to accented letters too.
    h.tap_key(Page::Letters, Action::Page(Page::Accents));
    h.tap_key(Page::Accents, Action::Shift);
    h.tap_key(Page::Accents, Action::Char('é'));
    h.tap_key(Page::Accents, Action::Page(Page::Letters));
    h.type_letters("clair");

    assert_eq!(h.form().value, "café! Éclair");
}

#[test]
fn enter_submits_and_hide_unfocuses() {
    let mut h = Harness::new(Shape::Rectangle);

    h.tap_input();
    h.tap_key(Page::Letters, Action::Enter);
    assert_eq!(h.form().submitted, 1);
    assert!(h.form().keyboard);

    h.tap_key(Page::Letters, Action::Hide);
    assert!(!h.form().keyboard);
    assert_eq!(h.form().focus_changes, [true, false]);
}

#[test]
fn tapping_outside_the_input_unfocuses() {
    let mut h = Harness::new(Shape::Rectangle);

    h.tap_input();
    h.tap(Point::new(120.0, 10.0));
    assert!(!h.form().keyboard);
    assert_eq!(h.form().focus_changes, [true, false]);
}

#[test]
fn tapping_a_focused_input_shows_a_hidden_keyboard() {
    let mut h = Harness::new(Shape::Rectangle);

    h.tap_input();
    // The application hides the keyboard but the input keeps the focus.
    h.instance.publish(Message::Focus(false));
    h.update();
    assert!(!h.form().keyboard);

    h.tap_input();
    assert!(h.form().keyboard);
}

#[test]
fn sliding_off_a_key_cancels_it() {
    let mut h = Harness::new(Shape::Rectangle);
    let id = Finger(0);

    h.tap_input();

    let frame = Frame::new(
        Shape::Rectangle,
        Rectangle::with_size(Size::new(WIDTH, HEIGHT)),
    );
    let keys = frame.keys(Page::Letters);
    let (q, w) = (keys[0].cell.center(), keys[1].cell.center());

    h.instance
        .queue_event(Event::Touch(touch::Event::FingerPressed {
            id,
            position: q,
        }));
    h.instance
        .queue_event(Event::Touch(touch::Event::FingerMoved {
            id,
            position: w,
        }));
    h.instance
        .queue_event(Event::Touch(touch::Event::FingerLifted {
            id,
            position: w,
        }));
    h.update();

    assert_eq!(h.form().value, "");
}

#[test]
fn the_application_can_focus_the_input() {
    let mut h = Harness::new(Shape::Rectangle);

    h.instance
        .operate(&mut h.renderer, &mut focusable::focus("name".into()));
    // The focus is noticed when the next frame is drawn.
    h.instance
        .redraw(Instant::ZERO, &mut h.renderer, &mut clipboard::Null);
    h.update();
    assert!(h.form().keyboard);

    h.tap_key(Page::Letters, Action::Char('a'));
    assert_eq!(h.form().value, "a");
}

#[test]
fn clicks_type_like_taps() {
    let mut h = Harness::new(Shape::Rectangle);
    let click = |h: &mut Harness, position: Point| {
        h.instance
            .queue_event(Event::Mouse(mouse::Event::CursorMoved { position }));
        h.instance
            .queue_event(Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )));
        h.instance
            .queue_event(Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            )));
        h.update();
    };

    click(&mut h, Point::new(60.0, 50.0));
    assert!(h.form().keyboard);

    let frame = Frame::new(
        Shape::Rectangle,
        Rectangle::with_size(Size::new(WIDTH, HEIGHT)),
    );
    let keys = frame.keys(Page::Letters);
    click(&mut h, keys[0].cell.center());
    click(&mut h, keys[1].cell.center());

    assert_eq!(h.form().value, "qw");
    assert_eq!(h.form().focus_changes, [true]);
}

/// Reads how far the form is scrolled.
fn scrolled(h: &mut Harness) -> f32 {
    struct Offset(f32);

    impl Operation for Offset {
        fn scrollable(
            &mut self,
            _id: Option<&Id>,
            _bounds: Rectangle,
            _content_bounds: Rectangle,
            translation: Vector,
            _state: &mut dyn Scrollable,
        ) {
            self.0 = translation.y;
        }

        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
    }

    let mut offset = Offset(0.0);
    h.instance.operate(&mut h.renderer, &mut offset);
    offset.0
}

#[test]
fn dragging_the_content_scrolls_and_keeps_the_focus() {
    let mut h = Harness::new(Shape::Rectangle);
    let id = Finger(0);

    h.tap_input();
    assert!(h.form().keyboard);

    for event in [
        touch::Event::FingerPressed {
            id,
            position: Point::new(120.0, 100.0),
        },
        // Under the drag threshold: still a possible tap.
        touch::Event::FingerMoved {
            id,
            position: Point::new(120.0, 97.0),
        },
        touch::Event::FingerMoved {
            id,
            position: Point::new(120.0, 70.0),
        },
        touch::Event::FingerMoved {
            id,
            position: Point::new(120.0, 40.0),
        },
        touch::Event::FingerLifted {
            id,
            position: Point::new(120.0, 40.0),
        },
    ] {
        h.instance.queue_event(Event::Touch(event));
        h.update();
    }

    assert_eq!(scrolled(&mut h), 60.0);
    assert!(h.form().keyboard, "the input is still focused");
    assert_eq!(h.form().focus_changes, [true]);

    // Typing still goes to the input.
    h.tap_key(Page::Letters, Action::Char('a'));
    assert_eq!(h.form().value, "a");
}

#[test]
fn a_still_finger_on_the_content_is_a_tap() {
    let mut h = Harness::new(Shape::Rectangle);
    let id = Finger(0);

    h.tap_input();

    // A small wobble is still a tap, outside the input: it unfocuses.
    for event in [
        touch::Event::FingerPressed {
            id,
            position: Point::new(120.0, 100.0),
        },
        touch::Event::FingerMoved {
            id,
            position: Point::new(122.0, 101.0),
        },
        touch::Event::FingerLifted {
            id,
            position: Point::new(122.0, 101.0),
        },
    ] {
        h.instance.queue_event(Event::Touch(event));
        h.update();
    }

    assert_eq!(scrolled(&mut h), 0.0);
    assert!(!h.form().keyboard);
}

#[test]
fn buttons_work_while_the_keyboard_is_shown() {
    let mut h = Harness::new(Shape::Rectangle);

    h.tap_input();
    assert!(h.form().keyboard);

    h.tap(GO);
    assert_eq!(h.form().submitted, 1);
}

/// Drags a finger from `from` to `to` in steps of 10 px.
fn drag(h: &mut Harness, from: Point, to: Point) {
    let id = Finger(0);
    let steps = (from.distance(to) / 10.0).ceil() as usize;

    h.instance
        .queue_event(Event::Touch(touch::Event::FingerPressed {
            id,
            position: from,
        }));
    h.update();

    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let position = Point::new(
            from.x + (to.x - from.x) * t,
            from.y + (to.y - from.y) * t,
        );

        h.instance
            .queue_event(Event::Touch(touch::Event::FingerMoved {
                id,
                position,
            }));
        h.update();
    }

    h.instance
        .queue_event(Event::Touch(touch::Event::FingerLifted {
            id,
            position: to,
        }));
    h.update();
}

/// Where "Go" is, under the input.
const GO: Point = Point::new(55.0, 90.0);

#[test]
fn a_drag_starting_on_a_button_does_not_scroll_by_default() {
    let mut h = Harness::new(Shape::Rectangle);

    drag(&mut h, GO, Point::new(55.0, 30.0));
    assert_eq!(scrolled(&mut h), 0.0);
}

#[test]
fn drag_to_scroll_scrolls_from_buttons_with_the_keyboard_hidden() {
    let mut h = Harness::new(Shape::Rectangle);
    h.instance.program_mut().drag_to_scroll = true;

    drag(&mut h, GO, Point::new(55.0, 30.0));
    assert_eq!(scrolled(&mut h), 60.0);
    assert_eq!(h.form().submitted, 0, "a drag is not a tap");

    // Taps still reach the content, at the scrolled positions.
    drag(&mut h, Point::new(55.0, 30.0), GO);
    assert_eq!(scrolled(&mut h), 0.0);
    h.tap(GO);
    assert_eq!(h.form().submitted, 1);
    h.tap_input();
    assert!(h.form().keyboard);
}

#[test]
fn a_sideways_drag_does_not_scroll_or_press() {
    let mut h = Harness::new(Shape::Rectangle);
    h.instance.program_mut().drag_to_scroll = true;

    drag(&mut h, GO, Point::new(150.0, 92.0));
    assert_eq!(scrolled(&mut h), 0.0);
    assert_eq!(h.form().submitted, 0, "a drag is not a tap");
}

/// A tile view around the form: the keyboard page must still swipe.
struct Tiles {
    form: Form,
    page: usize,
}

impl Program for Tiles {
    type Message = Result<usize, Message>;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            Ok(page) => self.page = page,
            Err(message) => {
                let _ = self.form.update(message);
            }
        }

        Task::none()
    }

    fn view(&self) -> Element<'_, Self::Message, Theme, R> {
        crate::extra_widgets::tile_view(self.page, Ok)
            .push(self.form.view().map(Err))
            .push(text_input::<Self::Message, Theme, R>("Other", ""))
            .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}

fn tiles() -> (Instance<Tiles>, R) {
    let form = Form {
        shape: Shape::Rectangle,
        drag_to_scroll: true,
        value: String::new(),
        keyboard: false,
        submitted: 0,
        focus_changes: Vec::new(),
    };

    (
        Instance::new(Tiles { form, page: 0 }, Size::new(WIDTH, HEIGHT)),
        R::new(),
    )
}

fn drag_tiles(
    (instance, renderer): &mut (Instance<Tiles>, R),
    from: Point,
    to: Point,
) {
    let id = Finger(0);
    let steps = (from.distance(to) / 10.0).ceil() as usize;
    let mut send = |event: touch::Event| {
        instance.queue_event(Event::Touch(event));
        let _ = instance.update(renderer, &mut clipboard::Null);
    };

    send(touch::Event::FingerPressed { id, position: from });

    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let position = Point::new(
            from.x + (to.x - from.x) * t,
            from.y + (to.y - from.y) * t,
        );

        send(touch::Event::FingerMoved { id, position });
    }

    send(touch::Event::FingerLifted { id, position: to });
}

#[test]
fn a_tile_view_swipes_from_a_drag_to_scroll_keyboard() {
    let mut t = tiles();

    drag_tiles(&mut t, Point::new(200.0, 92.0), Point::new(20.0, 92.0));
    assert_eq!(t.0.program().page, 1);
    assert_eq!(t.0.program().form.submitted, 0);
}

#[test]
fn a_vertical_drag_on_a_tile_scrolls_instead_of_swiping() {
    let mut t = tiles();

    drag_tiles(&mut t, GO, Point::new(55.0, 30.0));
    assert_eq!(t.0.program().page, 0);
    assert_eq!(t.0.program().form.submitted, 0);
}
