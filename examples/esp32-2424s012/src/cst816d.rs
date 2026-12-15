//! A minimal driver for the CST816D capacitive touch controller (I2C).
//!
//! Register map (shared with the CST816S/T): 0x01 gesture, 0x02 number of
//! fingers, 0x03-0x04 X (12 bits), 0x05-0x06 Y (12 bits), 0xFE disable
//! auto sleep.
use embedded_hal::delay::DelayNs;
use embedded_hal::digital::OutputPin;
use embedded_hal::i2c::I2c;

const ADDRESS: u8 = 0x15;
const REG_GESTURE: u8 = 0x01;
const REG_DISABLE_AUTO_SLEEP: u8 = 0xFE;

/// A CST816D on an I2C bus.
pub struct Cst816d<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Cst816d<I2C> {
    /// Resets the controller and disables its auto sleep, so it can be
    /// polled at any time.
    pub fn new(
        i2c: I2C,
        reset: &mut impl OutputPin,
        delay: &mut impl DelayNs,
    ) -> Self {
        let _ = reset.set_low();
        delay.delay_ms(10);
        let _ = reset.set_high();
        delay.delay_ms(50);

        let mut touch = Self { i2c };
        // Without this, the controller sleeps a few seconds after the last
        // touch and stops answering on I2C until the next one.
        let _ = touch.i2c.write(ADDRESS, &[REG_DISABLE_AUTO_SLEEP, 0x01]);

        touch
    }

    /// Returns the raw position of the finger, if one is down. Bus errors
    /// count as "no touch".
    pub fn read(&mut self) -> Option<(u16, u16)> {
        let mut data = [0; 6];

        self.i2c
            .write_read(ADDRESS, &[REG_GESTURE], &mut data)
            .ok()?;

        let [_gesture, fingers, xh, xl, yh, yl] = data;

        if fingers & 0x0f == 0 {
            return None;
        }

        let x = u16::from(xh & 0x0f) << 8 | u16::from(xl);
        let y = u16::from(yh & 0x0f) << 8 | u16::from(yl);

        Some((x, y))
    }
}
