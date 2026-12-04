//! Error handling for the KY-023 driver.
//!
//! [`JoystickError`] wraps errors that can occur during ADC reads.
//! GPIO input reads are infallible and are therefore not represented here.

#[cfg(feature = "defmt")]
use defmt::Format;

/// Errors that can occur when using the KY-023 driver.
///
/// # Generic parameter
///
/// * `AdcErr`: ADC error type from the selected HAL.
///
/// # Example
///
/// ```rust,ignore
/// match joystick.read().await {
///     Ok(state)                          => { /* handle state */ }
///     Err(JoystickError::AdcError(e))    => { /* ADC failure */ }
///     Err(JoystickError::InvalidConfig { field }) => { /* invalid configuration */ }
/// }
/// ```
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(Format))]
#[non_exhaustive]
pub enum JoystickError<AdcErr> {
    /// An ADC conversion failed for one of the axes (X or Y).
    AdcError(AdcErr),

    /// The supplied configuration is invalid.
    ///
    /// * `field`: name of the invalid configuration field (e.g. `"deadzone"`).
    InvalidConfig {
        /// Name of the invalid field.
        field: &'static str,
    },
}

impl<AdcErr> JoystickError<AdcErr> {
    /// Returns `true` if the error originated from the ADC.
    #[inline]
    pub fn is_adc_error(&self) -> bool {
        matches!(self, JoystickError::AdcError(_))
    }

    /// Returns `true` if the error is due to an invalid configuration.
    #[inline]
    pub fn is_config_error(&self) -> bool {
        matches!(self, JoystickError::InvalidConfig { .. })
    }
}

impl<AdcErr: core::fmt::Debug> core::fmt::Display for JoystickError<AdcErr> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            JoystickError::AdcError(e) =>
                write!(f, "KY-023 ADC error: {:?}", e),
            JoystickError::InvalidConfig { field } =>
                write!(f, "KY-023 invalid config field: {}", field),
        }
    }
}