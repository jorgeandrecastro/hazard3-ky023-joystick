//! # hazard3-ky023-joystick
//!
//! Async `no_std` driver for the two-axis KY-023 joystick.
//!
//! The default features select the Hazard3 HAL on RP235xa. The upstream
//! Embassy HAL is also supported on RP2040 and RP235x. Select exactly one HAL
//! and one chip, and use that HAL's ADC and GPIO types in the application.
//!
//! The driver reads both analog axes asynchronously and the active-low button
//! synchronously. See the [README](https://github.com/jorgeandrecastro/hazard3-ky023-joystick)
//! for wiring, setup, and examples.
//!

#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

// ── Internal modules ──────────────────────────────────────────────────────────

mod config;
mod error;
mod state;

// ── Public re-exports ─────────────────────────────────────────────────────────

pub use config::{AdcResolution, JoystickConfig, JoystickConfigBuilder};
pub use error::JoystickError;
pub use state::{Axis, ButtonState, JoystickState};

#[cfg(all(feature = "hal-hazard3", feature = "hal-upstream"))]
compile_error!("Select exactly one HAL: hal-hazard3 or hal-upstream.");
#[cfg(not(any(feature = "hal-hazard3", feature = "hal-upstream")))]
compile_error!("Select a HAL: hal-hazard3 or hal-upstream.");
#[cfg(all(feature = "hal-hazard3", feature = "rp2040"))]
compile_error!("The Hazard3 HAL does not support RP2040.");
#[cfg(not(any(feature = "rp2040", feature = "rp235xa", feature = "rp235xb")))]
compile_error!("Select a chip: rp2040, rp235xa, or rp235xb.");
#[cfg(any(
    all(feature = "rp2040", feature = "rp235xa"),
    all(feature = "rp2040", feature = "rp235xb"),
    all(feature = "rp235xa", feature = "rp235xb")
))]
compile_error!("Select exactly one chip: rp2040, rp235xa, or rp235xb.");

#[cfg(feature = "hal-hazard3")]
use hazard3_rp_backend as selected_hal;
#[cfg(all(feature = "hal-upstream", not(feature = "hal-hazard3")))]
use embassy_rp as selected_hal;

use selected_hal::adc::{Adc, Channel, Error as AdcError};
#[cfg(feature = "hal-hazard3")]
use selected_hal::mode::Async;
#[cfg(all(feature = "hal-upstream", not(feature = "hal-hazard3")))]
use selected_hal::adc::Async;
use selected_hal::gpio::Input;

// ── Main driver ───────────────────────────────────────────────────────────────

/// Main driver for the KY-023 joystick module.
///
/// Uses ADC, channel, and input types from the selected HAL. Types from the
/// Hazard3 and upstream Embassy HALs cannot be mixed.
///
/// # Lifetime `'d`
///
/// Tied to the peripherals returned by the selected HAL's initialization.
pub struct Joystick<'d> {
    adc:    Adc<'d, Async>,
    ch_x:   Channel<'d>,
    ch_y:   Channel<'d>,
    sw:     Input<'d>,
    config: JoystickConfig,
}

impl<'d> Joystick<'d> {
    /// Creates a new driver instance.
    ///
    /// # Arguments
    ///
    /// * `adc`: initialized `Adc<'d, Async>` from the selected HAL
    /// * `ch_x`: `Channel` for the X axis (e.g. `Channel::new_pin(p.PIN_26, Pull::None)`)
    /// * `ch_y`: `Channel` for the Y axis (e.g. `Channel::new_pin(p.PIN_27, Pull::None)`)
    /// * `sw`: GPIO `Input` for SW (e.g. `Input::new(p.PIN_22, Pull::Up)`)
    /// * `config`: driver configuration (see [`JoystickConfig`])
    #[inline]
    pub fn new(
        adc:    Adc<'d, Async>,
        ch_x:   Channel<'d>,
        ch_y:   Channel<'d>,
        sw:     Input<'d>,
        config: JoystickConfig,
    ) -> Self {
        Self { adc, ch_x, ch_y, sw, config }
    }

    /// Reads the complete joystick state (X/Y axes and button) in one operation.
    ///
    /// Performs two successive asynchronous ADC conversions, then reads SW
    /// synchronously (an instantaneous, infallible GPIO read).
    ///
    /// # Errors
    ///
    /// Returns [`JoystickError::AdcError`] if an ADC conversion fails.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let state = joystick.read().await?;
    /// let (x, y) = state.normalized();
    /// ```
    pub async fn read(&mut self) -> Result<JoystickState, JoystickError<AdcError>> {
        let raw_x = self.adc.read(&mut self.ch_x).await
            .map_err(JoystickError::AdcError)?;

        let raw_y = self.adc.read(&mut self.ch_y).await
            .map_err(JoystickError::AdcError)?;

        let sw_pressed = self.sw.is_low();

        Ok(JoystickState::new(
            raw_x,
            raw_y,
            sw_pressed,
            self.config.resolution,
            self.config.deadzone,
        ))
    }

    /// Reads only the X and Y axes, without reading the button.
    ///
    /// Useful when SW is not wired or is unused.
    ///
    /// # Errors
    ///
    /// Returns [`JoystickError::AdcError`] if an ADC conversion fails.
    pub async fn read_axes(&mut self) -> Result<Axis, JoystickError<AdcError>> {
        let raw_x = self.adc.read(&mut self.ch_x).await
            .map_err(JoystickError::AdcError)?;

        let raw_y = self.adc.read(&mut self.ch_y).await
            .map_err(JoystickError::AdcError)?;

        Ok(Axis::from_raw(raw_x, raw_y, self.config.resolution, self.config.deadzone))
    }

    /// Reads only the SW button state (synchronous and infallible).
    ///
    /// Returns [`ButtonState::Pressed`] if SW is low (button pressed),
    /// [`ButtonState::Released`] otherwise.
    pub fn read_button(&mut self) -> ButtonState {
        if self.sw.is_low() { ButtonState::Pressed } else { ButtonState::Released }
    }

    /// Returns a reference to the active configuration.
    #[inline]
    pub fn config(&self) -> &JoystickConfig {
        &self.config
    }

    /// Updates the configuration at runtime (deadzone, resolution).
    #[inline]
    pub fn set_config(&mut self, config: JoystickConfig) {
        self.config = config;
    }

    /// Consumes the driver and returns the underlying peripherals.
    ///
    /// Useful for recovering the ADC, channels, or pin when the driver is
    /// no longer needed or the peripherals must be reused.
    #[inline]
    pub fn release(self) -> (Adc<'d, Async>, Channel<'d>, Channel<'d>, Input<'d>) {
        (self.adc, self.ch_x, self.ch_y, self.sw)
    }
}