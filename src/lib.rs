//! An [`embedded-graphics`] renderer for [iced-nostd], the `no_std` fork of
//! [iced] for microcontrollers.
//!
//! [`embedded-graphics`]: https://docs.rs/embedded-graphics
//! [iced-nostd]: https://crates.io/crates/iced_nostd_core
//! [iced]: https://iced.rs
#![no_std]

#[allow(unused_extern_crates)]
extern crate alloc;

pub use embedded_graphics;
pub use iced_core as core;
pub use iced_runtime as runtime;
pub use iced_widget as widget;

#[cfg(feature = "canvas")]
pub use iced_graphics as graphics;
