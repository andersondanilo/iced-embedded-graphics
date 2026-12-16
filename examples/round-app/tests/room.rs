//! The thermostat's `time::every` subscription, driven by the frame clock.
//!
//! In its own test binary: the frame clock is global, and the other tests
//! expect it to stay still.
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::SimulatorDisplay;
use iced_embedded_graphics::core::time::{self, Duration, Instant};
use iced_embedded_graphics::core::{Size as ISize, clipboard};
use iced_embedded_graphics::runtime::Instance;
use round_app::{Message, R, SIZE, Thermostat};

#[test]
fn the_room_follows_the_target_every_second() {
    time::set_now(Instant::ZERO);

    let mut instance = Instance::new(
        Thermostat::default(),
        ISize::new(SIZE as f32, SIZE as f32),
    );
    let mut renderer = R::new();
    let mut display = SimulatorDisplay::<Rgb565>::new(Size::new(SIZE, SIZE));
    let mut buffer = vec![Rgb565::BLACK; SIZE as usize * 16];
    let mut frame = |instance: &mut Instance<Thermostat>, at: Instant| {
        time::set_now(at);
        let _ = instance.update(&mut renderer, &mut clipboard::Null);

        if !instance.is_redraw_needed(at) {
            return 0;
        }

        instance.redraw(at, &mut renderer, &mut clipboard::Null);
        renderer
            .present_damaged(
                &mut display,
                &mut buffer,
                instance.background_color(),
            )
            .unwrap()
    };
    let second = |n: u64| Instant::ZERO + Duration::from_secs(n);

    assert_eq!(frame(&mut instance, second(0)), 15);
    assert_eq!(instance.program().room, 18.0);
    assert_eq!(
        instance.next_wakeup(),
        Some(second(1)),
        "the main loop can sleep until the next tick"
    );

    // Heating: up a tenth of a degree per second, towards the target.
    for n in 1..=5 {
        let sent = frame(&mut instance, second(n));
        assert!(
            sent <= 2,
            "a tick only resends the room line: {sent} strips"
        );
    }
    assert_eq!(instance.program().room, 18.5);

    // Off: down towards the outside temperature.
    instance.publish(Message::HeatingToggled(false));
    let _ = frame(&mut instance, second(5));
    let _ = frame(&mut instance, second(6));
    assert_eq!(instance.program().room, 18.4);
}
