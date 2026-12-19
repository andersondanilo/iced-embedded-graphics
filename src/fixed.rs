//! Float math done with integers.
//!
//! The main targets have no FPU: every `f32` operation is a call into a
//! software routine, and `libm`'s `sinf`/`cosf` work in emulated `f64`.
//! These helpers read the bits of an `f32` once and continue with integer
//! arithmetic (ADR 0005, ADR 0031).
//!
//! Where there is an FPU (as `iced_core::float::uses_fpu` tells: detected
//! on aarch64, ARM `eabihf` and x86, or the `fpu` feature), the conversions
//! from `f32` use float instructions instead, with the same results
//! (ADR 0034). The fixed-point trigonometry stays integer everywhere: a
//! table lookup is as cheap as `sinf` with an FPU.

/// The number of table intervals in a quarter turn.
const STEPS: usize = 128;

/// `sin(i · π/2 / STEPS)` in Q31, for `i` in `0..=STEPS`.
static QUARTER_SINE: [u32; STEPS + 1] = quarter_sine();

/// π in Q29.
const PI_Q29: i64 = 1_686_629_713;

/// 2⁴⁰ / τ, to turn the mantissa of an angle into a fraction of a turn.
const TURNS_Q40: u64 = 174_992_710_548;

const fn quarter_sine() -> [u32; STEPS + 1] {
    let mut table = [0; STEPS + 1];
    let mut i = 0;

    while i <= STEPS {
        let x = core::f64::consts::FRAC_PI_2 * i as f64 / STEPS as f64;

        // The Taylor series converges quickly below π/2.
        let mut term = x;
        let mut sum = x;
        let mut k = 1;

        while k < 12 {
            term *= -x * x / ((2 * k) as f64 * (2 * k + 1) as f64);
            sum += term;
            k += 1;
        }

        table[i] = (sum * 2_147_483_648.0 + 0.5) as u32;
        i += 1;
    }

    table
}

/// Rounds `value · 2^shift` to the nearest integer (halves away from zero),
/// clamped to ±2²⁰. `NaN` is 0.
///
/// The same as `libm::roundf` on the clamped product, without `libm` (and
/// without any float operation where there is no FPU).
pub(crate) fn round_scaled(value: f32, shift: u32) -> i32 {
    round_clamped(value, shift, 1 << 20)
}

/// `value` in Q16, clamped to ±2³⁰ (±16384). `NaN` is 0.
pub(crate) fn to_q16(value: f32) -> i32 {
    round_clamped(value, 16, 1 << 30)
}

/// Rounds `value · 2^shift` to the nearest integer, clamped to ±`limit`.
fn round_clamped(value: f32, shift: u32, limit: u32) -> i32 {
    if iced_core::float::uses_fpu() {
        native::round_clamped(value, shift, limit)
    } else {
        soft::round_clamped(value, shift, limit)
    }
}

/// Rounds `value · 255` to the nearest integer, clamped to `0..=255`: a
/// color channel from 0 to 1 as a byte. `NaN` is 0.
///
/// The same as `(value * 255.0).round() as u8`, including the rounding of
/// the product to an `f32` (it decides halves like 147.5 / 255).
pub(crate) fn unit_to_u8(value: f32) -> u8 {
    if iced_core::float::uses_fpu() {
        native::unit_to_u8(value)
    } else {
        soft::unit_to_u8(value)
    }
}

/// The integer versions, for targets without an FPU.
mod soft {
    /// Rounds `value · 2^shift` to the nearest integer, clamped to ±`limit`.
    pub(super) fn round_clamped(value: f32, shift: u32, limit: u32) -> i32 {
        let bits = value.to_bits();
        let exponent = ((bits >> 23) & 0xff) as i32;
        let mantissa = bits & 0x007f_ffff;

        let magnitude = if exponent == 0xff {
            if mantissa != 0 { 0 } else { limit }
        } else if exponent == 0 {
            // Zero and subnormals.
            0
        } else {
            // value = (1.mantissa) · 2^(exponent - 150)
            let mantissa = mantissa | 0x0080_0000;
            let right = 150 - exponent - shift as i32;

            if right > 25 {
                0
            } else if right > 0 {
                (((mantissa >> (right - 1)) + 1) >> 1).min(limit)
            } else if right > -8 {
                (mantissa << -right).min(limit)
            } else {
                limit
            }
        };

        if bits >> 31 == 0 {
            magnitude as i32
        } else {
            -(magnitude as i32)
        }
    }

    /// [`super::unit_to_u8`] reading the bits of the value.
    pub(super) fn unit_to_u8(value: f32) -> u8 {
        let bits = value.to_bits();
        let exponent = ((bits >> 23) & 0xff) as i32;
        let mantissa = bits & 0x007f_ffff;

        if bits >> 31 != 0
            || exponent == 0
            || (exponent == 0xff && mantissa != 0)
        {
            return 0;
        }

        // value · 255 = product · 2^(exponent - 150), and the product has 31
        // or 32 bits: an `f32` keeps 24 of them, rounding to even.
        let product = (mantissa | 0x0080_0000) * 255;
        let dropped = if product >> 31 == 0 { 7 } else { 8 };
        let half = 1 << (dropped - 1);
        let rest = product & ((1 << dropped) - 1);
        let mut kept = product >> dropped;

        if rest > half || (rest == half && kept & 1 == 1) {
            kept += 1;
        }

        let right = 150 - exponent - dropped;

        if right <= 0 {
            255
        } else if right > 26 {
            0
        } else {
            let halves = kept >> (right - 1);

            ((halves >> 1) + (halves & 1)).min(255) as u8
        }
    }
}

/// The float versions, for targets with an FPU: a handful of float
/// instructions where `soft` takes a few dozen integer ones.
mod native {
    /// [`super::round_clamped`] with float instructions.
    pub(super) fn round_clamped(value: f32, shift: u32, limit: u32) -> i32 {
        // Exact: a power of two (an overflow is clamped below).
        let scaled = value * (1_u32 << shift) as f32;
        let bound = limit as f32;

        if scaled.is_nan() {
            0
        } else if scaled >= bound {
            limit as i32
        } else if scaled <= -bound {
            -(limit as i32)
        } else {
            half_away(scaled)
        }
    }

    /// [`super::unit_to_u8`] with float instructions.
    pub(super) fn unit_to_u8(value: f32) -> u8 {
        // The same `f32` product as `(value * 255.0).round()`.
        let product = value * 255.0;

        if product.is_nan() || product <= 0.0 {
            0
        } else if product >= 255.0 {
            255
        } else {
            half_away(product) as u8
        }
    }

    /// Rounds a value below 2³¹ in magnitude to the nearest integer, halves
    /// away from zero, like `roundf`.
    fn half_away(value: f32) -> i32 {
        let whole = value as i32;
        // Exact: the fraction of an `f32` is an `f32`.
        let fraction = value - whole as f32;

        if fraction >= 0.5 {
            whole + 1
        } else if fraction <= -0.5 {
            whole - 1
        } else {
            whole
        }
    }
}

/// Rounds a Q16 `value` to the nearest multiple of `2^-shift` (halves away
/// from zero) and returns it in those units, clamped to ±2²⁰: what
/// [`round_scaled`] returns for [`from_q16`] of the value.
pub(crate) fn q16_round(value: i32, shift: u32) -> i32 {
    let right = 16 - shift;
    let magnitude =
        (((value.unsigned_abs() >> (right - 1)) + 1) >> 1).min(1 << 20);

    if value < 0 {
        -(magnitude as i32)
    } else {
        magnitude as i32
    }
}

/// `value · 2⁻¹⁶` as an `f32`.
pub(crate) fn from_q16(value: i32) -> f32 {
    scale_down(value, 16)
}

/// `value · 2⁻³⁰` as an `f32`.
pub(crate) fn from_q30(value: i32) -> f32 {
    scale_down(value, 30)
}

/// `value · 2^-shift` as an `f32`.
fn scale_down(value: i32, shift: u32) -> f32 {
    if value == 0 {
        return 0.0;
    }

    // Exact below 2²⁴ and rounded above; then the exponent is lowered.
    f32::from_bits((value as f32).to_bits() - (shift << 23))
}

/// A whole turn in the unit of [`turns`].
pub(crate) const TURN: i64 = 1 << 32;

/// `angle` (radians) as a fraction of a turn in Q32. Angles too large to
/// tell their fraction of a turn (and `NaN`) are 0.
pub(crate) fn turns(angle: f32) -> i64 {
    let bits = angle.to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32;
    // angle / τ · 2³² = mantissa · 2^(exponent - 150) · TURNS_Q40 / 2⁸
    let right = 158 - exponent;

    if exponent == 0 || !(0..64).contains(&right) {
        return 0;
    }

    let mantissa = u64::from((bits & 0x007f_ffff) | 0x0080_0000);
    let turns = ((mantissa * TURNS_Q40) >> right) as i64;

    if bits >> 31 == 0 { turns } else { -turns }
}

/// The sine and cosine of a fraction of a turn in Q32 (wrapping around), in
/// Q30.
pub(crate) fn sin_cos_q30(phase: u32) -> (i32, i32) {
    // The closest table entry and the (signed) distance to it.
    let within = phase & 0x3fff_ffff;
    let index = ((within + (1 << 22)) >> 23) as usize;
    let delta = within as i32 - ((index as i32) << 23);
    // The distance in radians, in Q32 (below 2⁻⁷).
    let delta = (i64::from(delta) * PI_Q29) >> 28;
    let half_square = (delta * delta) >> 33;

    let sin = i64::from(QUARTER_SINE[index]);
    let cos = i64::from(QUARTER_SINE[STEPS - index]);

    // Second order Taylor series around the entry: the error is below 4e-8.
    let s = sin + ((delta * cos) >> 32) - ((half_square * sin) >> 32);
    let c = cos - ((delta * sin) >> 32) - ((half_square * cos) >> 32);
    let (s, c) = ((s >> 1) as i32, (c >> 1) as i32);

    match phase >> 30 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both versions of the conversions, whichever one this build uses.
    const ROUND: [(&str, fn(f32, u32, u32) -> i32); 2] = [
        ("soft", soft::round_clamped),
        ("native", native::round_clamped),
    ];

    /// Both versions of [`unit_to_u8`].
    const UNIT: [(&str, fn(f32) -> u8); 2] =
        [("soft", soft::unit_to_u8), ("native", native::unit_to_u8)];

    /// The sine and cosine of `angle` (radians).
    fn sin_cos(angle: f32) -> (f32, f32) {
        let (sin, cos) = sin_cos_q30(turns(angle) as u32);

        (from_q30(sin), from_q30(cos))
    }

    #[test]
    fn q16_round_matches_round_scaled() {
        // Up to 256 px a Q16 value is exact as an `f32`.
        for value in (-(1 << 24)..(1 << 24)).step_by(977) {
            for shift in [0, 4, 8] {
                assert_eq!(
                    q16_round(value, shift),
                    round_scaled(from_q16(value), shift),
                    "{value} >> {shift}"
                );
            }
        }

        // The ends of the range: 32768 px.
        assert_eq!(q16_round(i32::MAX, 4), 1 << 19);
        assert_eq!(q16_round(i32::MIN, 4), -(1 << 19));
        assert_eq!(q16_round(i32::MAX, 8), 1 << 20);
    }

    #[test]
    fn round_scaled_matches_roundf() {
        let values = [
            0.0,
            -0.0,
            0.2,
            0.5,
            -0.5,
            0.49999997,
            1.5,
            -1.5,
            2.5,
            119.96875,
            -37.03125,
            1e-30,
            -1e-30,
            4095.97,
            65535.5,
            1e9,
            -1e9,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            f32::MIN_POSITIVE,
            0.03125,
            0.031249998,
            -0.03125,
            8388607.5,
            1048575.4,
            1048576.6,
        ];

        for (name, round) in ROUND {
            for shift in [0, 4, 8] {
                let scale = (1 << shift) as f32;

                for value in values {
                    let expected = libm::roundf(
                        (value * scale).clamp(-1_048_576.0, 1_048_576.0),
                    ) as i32;

                    assert_eq!(
                        round(value, shift, 1 << 20),
                        expected,
                        "{name}: {value} << {shift}"
                    );
                }
            }

            // A sweep of ordinary coordinates.
            for i in -40_000..40_000 {
                let value = i as f32 * 0.013;

                assert_eq!(
                    round(value, 4, 1 << 20),
                    libm::roundf(value * 16.0) as i32,
                    "{name}: {value}"
                );
            }
        }
    }

    #[test]
    fn soft_and_native_agree() {
        // Every exponent and a spread of mantissas, both signs, and the
        // special values.
        let mut values =
            alloc::vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

        for exponent in 0..=0xfe_u32 {
            for mantissa in [0, 1, 0x40_0000, 0x7f_ffff, 0x12_3457, 0x7f_fffe] {
                let bits = exponent << 23 | mantissa;

                values.push(f32::from_bits(bits));
                values.push(f32::from_bits(bits | 1 << 31));
            }
        }

        for value in values {
            for (shift, limit) in
                [(0, 1 << 20), (4, 1 << 20), (8, 1 << 20), (16, 1 << 30)]
            {
                assert_eq!(
                    soft::round_clamped(value, shift, limit),
                    native::round_clamped(value, shift, limit),
                    "{value} << {shift}"
                );
            }

            assert_eq!(
                soft::unit_to_u8(value),
                native::unit_to_u8(value),
                "{value}"
            );
        }
    }

    #[test]
    fn unit_to_u8_matches_rounding() {
        for (name, convert) in UNIT {
            for i in 0..=255_u8 {
                assert_eq!(convert(f32::from(i) / 255.0), i);
            }

            for i in -2000..300_000 {
                let value = i as f32 * 0.000_005_3;

                assert_eq!(
                    convert(value),
                    libm::roundf(value * 255.0) as u8,
                    "{name}: {value}"
                );
            }

            // Halves, like the mix of two colors: 147.5 / 255 is 148.
            for i in 0..255_u8 {
                let value = (f32::from(i) + 0.5) / 255.0;

                assert_eq!(
                    convert(value),
                    libm::roundf(value * 255.0) as u8,
                    "{name}: {value}"
                );
            }

            assert_eq!(convert(0.5), 128);
            assert_eq!(convert(-0.0), 0);
            assert_eq!(convert(1.0e-30), 0);
            assert_eq!(convert(1.0e30), 255);
            assert_eq!(convert(f32::INFINITY), 255);
            assert_eq!(convert(f32::NEG_INFINITY), 0);
            assert_eq!(convert(f32::NAN), 0);
        }
    }

    #[test]
    fn q16_round_trips() {
        for value in [0.0, 0.5, -0.5, 120.25, -37.75, 1.0e-3, 16383.5] {
            let fixed = to_q16(value);

            assert!((from_q16(fixed) - value).abs() < 1.0e-5, "{value}");
        }

        assert_eq!(to_q16(1.0), 65536);
        assert_eq!(to_q16(-1.5), -98304);
        assert_eq!(to_q16(f32::NAN), 0);
        assert_eq!(to_q16(1.0e9), 1 << 30);
        assert_eq!(to_q16(f32::NEG_INFINITY), -(1 << 30));
    }

    #[test]
    fn turns_are_fractions_of_a_turn() {
        use core::f32::consts::{PI, TAU};

        assert_eq!(turns(0.0), 0);
        assert!((turns(TAU) - TURN).abs() < 1024);
        assert!((turns(-PI) + TURN / 2).abs() < 1024);
        assert!((turns(3.0 * TAU) - 3 * TURN).abs() < 4096);
        assert_eq!(turns(f32::NAN), 0);
        assert_eq!(turns(f32::INFINITY), 0);
    }

    #[test]
    fn sin_cos_matches_libm() {
        for i in -20_000..20_000 {
            let angle = i as f32 * 0.001_37;
            let (sin, cos) = sin_cos(angle);

            assert!(
                (f64::from(sin) - libm::sin(f64::from(angle))).abs() < 1e-7,
                "sin {angle}: {sin}"
            );
            assert!(
                (f64::from(cos) - libm::cos(f64::from(angle))).abs() < 1e-7,
                "cos {angle}: {cos}"
            );
        }
    }

    #[test]
    fn sin_cos_of_special_angles() {
        use core::f32::consts::{FRAC_PI_2, PI};

        assert_eq!(sin_cos(0.0), (0.0, 1.0));
        assert_eq!(sin_cos(f32::NAN), (0.0, 1.0));

        let (sin, cos) = sin_cos(FRAC_PI_2);
        assert!((sin - 1.0).abs() < 1e-7 && cos.abs() < 1e-7);

        let (sin, cos) = sin_cos(-PI);
        assert!(sin.abs() < 1e-6 && (cos + 1.0).abs() < 1e-7);

        // Large angles wrap around (and lose a little precision).
        let (sin, cos) = sin_cos(1.0e6);
        assert!((f64::from(sin) - libm::sin(1.0e6)).abs() < 1e-5);
        assert!((f64::from(cos) - libm::cos(1.0e6)).abs() < 1e-5);
    }
}
