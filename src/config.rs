//! KY-023 driver configuration.
//!
//! [`JoystickConfig`] contains the driver's adjustable settings: ADC
//! resolution, deadzone, and normalization behavior.

use crate::error::JoystickError;

// ── defmt feature ─────────────────────────────────────────────────────────────

#[cfg(feature = "defmt")]
use defmt::Format;

// ── ADC resolution ────────────────────────────────────────────────────────────

/// Resolution of the ADC used to read the axes.
///
/// Determines the maximum expected ADC value and the midpoint used for
/// normalization.
///
/// | Variant | Bits | Maximum value | Theoretical center |
/// |---------|------|------------|-----------------|
/// | `Bits8`  | 8  | 255        | 127             |
/// | `Bits10` | 10 | 1023       | 511             |
/// | `Bits12` | 12 | 4095       | 2047            |
/// | `Bits16` | 16 | 65535      | 32767           |
///
/// RP2040 and RP2350 use a native 12-bit ADC; the HAL returns 12-bit values
/// in a `u16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub enum AdcResolution {
    /// 8-bit ADC: values in `[0, 255]`.
    Bits8,
    /// 10-bit ADC: values in `[0, 1023]`.
    Bits10,
    /// 12-bit ADC: values in `[0, 4095]` (**RP2040/RP2350 default**).
    Bits12,
    /// 16-bit ADC: values in `[0, 65535]`.
    Bits16,
}

impl AdcResolution {
    /// Maximum value for this resolution.
    #[inline]
    pub const fn max_value(self) -> u16 {
        match self {
            AdcResolution::Bits8  => 255,
            AdcResolution::Bits10 => 1023,
            AdcResolution::Bits12 => 4095,
            AdcResolution::Bits16 => 65535,
        }
    }

    /// Theoretical center (midpoint) for this resolution.
    #[inline]
    pub const fn center(self) -> u16 {
        self.max_value() / 2
    }
}

impl Default for AdcResolution {
    /// Default resolution: 12 bits (RP2040/RP2350).
    fn default() -> Self {
        AdcResolution::Bits12
    }
}

// ── Main configuration ────────────────────────────────────────────────────────

/// KY-023 joystick driver configuration.
///
/// Use [`JoystickConfig::default()`] for standard settings, or construct a
/// custom configuration with the builder.
///
/// # Example
///
/// ```rust,no_run
/// use hazard3_ky023_joystick::{JoystickConfig, AdcResolution};
///
/// // Default configuration (12 bits, 5% deadzone)
/// let config = JoystickConfig::default();
///
/// // Custom configuration
/// let config = JoystickConfig::builder()
///     .resolution(AdcResolution::Bits12)
///     .deadzone(0.08)   // 8% deadzone
///     .build::<()>()
///     .expect("valid configuration");
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub struct JoystickConfig {
    /// Resolution of the ADC used for the X and Y axes.
    pub(crate) resolution: AdcResolution,

    /// Deadzone as a fraction of the full range, `[0.0, 0.5)`.
    ///
    /// Normalized values whose magnitude is below this threshold are set to
    /// `0.0` to filter mechanical noise at rest.
    ///
    /// - `0.0` → no deadzone (raw behavior)
    /// - `0.05` → 5% deadzone (**default**)
    /// - `0.15` → 15% (very imprecise joysticks)
    pub(crate) deadzone: f32,
}

impl Default for JoystickConfig {
    fn default() -> Self {
        Self {
            resolution: AdcResolution::default(),
            deadzone:   0.05,
        }
    }
}

impl JoystickConfig {
    /// Returns the configured ADC resolution.
    #[inline]
    pub fn resolution(&self) -> AdcResolution { self.resolution }

    /// Returns the configured deadzone.
    #[inline]
    pub fn deadzone(&self) -> f32 { self.deadzone }
    /// Validates the configuration and returns an error if a field is out of range.
    ///
    /// Called automatically by [`JoystickConfigBuilder::build`].
    ///
    /// # Errors
    ///
    /// * `deadzone` must be in `[0.0, 0.5)`.
    pub fn validate<A>(&self) -> Result<(), JoystickError<A>> {
        if self.deadzone < 0.0 || self.deadzone >= 0.5 {
            return Err(JoystickError::InvalidConfig { field: "deadzone" });
        }
        Ok(())
    }

    /// Returns a builder for a validated configuration.
    #[inline]
    pub fn builder() -> JoystickConfigBuilder {
        JoystickConfigBuilder::default()
    }
}

// ── Builder ───────────────────────────────────────────────────────────────────

/// Builder for [`JoystickConfig`] with validation at construction.
///
/// # Example
///
/// ```rust,no_run
/// use hazard3_ky023_joystick::{JoystickConfig, AdcResolution};
///
/// let config = JoystickConfig::builder()
///     .resolution(AdcResolution::Bits12)
///     .deadzone(0.10)
///     .build::<()>()
///     .unwrap();
/// ```
#[derive(Debug, Default)]
pub struct JoystickConfigBuilder {
    resolution: Option<AdcResolution>,
    deadzone:   Option<f32>,
}

impl JoystickConfigBuilder {
    /// Sets the ADC resolution.
    #[inline]
    pub fn resolution(mut self, r: AdcResolution) -> Self {
        self.resolution = Some(r);
        self
    }

    /// Sets the deadzone (fraction of the range, `[0.0, 0.5)`).
    #[inline]
    pub fn deadzone(mut self, d: f32) -> Self {
        self.deadzone = Some(d);
        self
    }

    /// Builds the [`JoystickConfig`] after validation.
    ///
    /// # Errors
    ///
    /// Returns [`JoystickError::InvalidConfig`] if a parameter is invalid.
    pub fn build<A>(self) -> Result<JoystickConfig, JoystickError<A>> {
        let config = JoystickConfig {
            resolution: self.resolution.unwrap_or_default(),
            deadzone:   self.deadzone.unwrap_or(0.05),
        };
        config.validate()?;
        Ok(config)
    }
}