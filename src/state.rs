// Types representing the state of the KY-023 joystick.
//
// This module exposes:
// - [`JoystickState`]: complete snapshot (axes + button)
// - [`Axis`]: X and Y axis values (raw and normalized)
// - [`ButtonState`]: SW button state

use crate::config::AdcResolution;

// ── defmt feature ─────────────────────────────────────────────────────────────

#[cfg(feature = "defmt")]
use defmt::Format;

// ── ButtonState ───────────────────────────────────────────────────────────────

/// State of the KY-023 SW push button.
///
/// The button is **active low** on the KY-023 module:
/// - Signal = GND → [`ButtonState::Pressed`]
/// - Signal = VCC → [`ButtonState::Released`]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub enum ButtonState {
    /// Button pressed (low signal, GND).
    Pressed,
    /// Button released (high signal, VCC via pull-up).
    Released,
}

impl ButtonState {
    /// Returns `true` if the button is pressed.
    #[inline]
    pub fn is_pressed(self) -> bool {
        self == ButtonState::Pressed
    }

    /// Returns `true` if the button is released.
    #[inline]
    pub fn is_released(self) -> bool {
        self == ButtonState::Released
    }
}

// ── Axis ──────────────────────────────────────────────────────────────────────

/// Joystick X and Y axis values.
///
/// Holds both raw ADC values and normalized values. Normalization maps the
/// range `[0, max]` to `[-1.0, +1.0]`, optionally applying a deadzone around
/// the center.
///
/// ## Axis conventions
///
/// | Direction | X axis | Y axis |
/// |-----------|-------|-------|
/// | Left      | -1.0  |  0.0  |
/// | Right     | +1.0  |  0.0  |
/// | Down      |  0.0  | -1.0  |
/// | Up        |  0.0  | +1.0  |
/// | Center    |  0.0  |  0.0  |
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub struct Axis {
    /// Raw ADC value for the X axis (`[0, max_resolution]`).
    pub raw_x: u16,
    /// Raw ADC value for the Y axis (`[0, max_resolution]`).
    pub raw_y: u16,
    /// Normalized X-axis value (`[-1.0, +1.0]`), with deadzone applied.
    pub x: f32,
    /// Normalized Y-axis value (`[-1.0, +1.0]`), with deadzone applied.
    pub y: f32,
}

impl Axis {
    /// Constructs an [`Axis`] from raw ADC values.
    ///
    /// Applies normalization and the deadzone using the supplied resolution.
    pub(crate) fn from_raw(
        raw_x:      u16,
        raw_y:      u16,
        resolution: AdcResolution,
        deadzone:   f32,
    ) -> Self {
        let x = normalize(raw_x, resolution, deadzone);
        let y = normalize(raw_y, resolution, deadzone);
        Self { raw_x, raw_y, x, y }
    }

    /// Returns the normalized values as an `(x, y)` tuple.
    ///
    /// Each value is in `[-1.0, +1.0]`.
    #[inline]
    pub fn normalized(self) -> (f32, f32) {
        (self.x, self.y)
    }

    /// Returns `true` if the joystick is at rest (within the deadzone).
    ///
    /// Uses an epsilon comparison instead of `== 0.0` to remain robust if the
    /// normalization logic changes.
    #[inline]
    pub fn is_centered(self) -> bool {
        self.x.abs() < f32::EPSILON && self.y.abs() < f32::EPSILON
    }

    /// Returns the magnitude of the `(x, y)` vector in `[0.0, √2]`.
    ///
    /// Useful for detecting displacement independently of direction.
    /// Delegates to [`embedded_f32_sqrt`] — Newton-Raphson, no_std, no FPU required.
    #[inline]
    pub fn magnitude(self) -> f32 {
        sqrt_f32(self.x * self.x + self.y * self.y)
    }

    /// Returns the angle in radians in `[-π, +π]` (conventional mathematical axes).
    ///
    /// Returns `0.0` if the joystick is centered.
    #[inline]
    pub fn angle_radians(self) -> f32 {
        atan2_f32(self.y, self.x)
    }
}

// ── JoystickState ─────────────────────────────────────────────────────────────

/// Complete snapshot of the KY-023 joystick state at a point in time.
///
/// Combines the X/Y axes and SW button state in an immutable structure.
///
/// # Example
///
/// ```rust,ignore
/// let state = joystick.read().await?;
///
/// // Normalized values
/// let (x, y) = state.normalized();
///
/// // Button
/// if state.button_pressed() {
///     // Handle the button
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub struct JoystickState {
    /// X and Y axes with their raw and normalized values.
    pub axis: Axis,
    /// SW button state.
    pub button: ButtonState,
}

impl JoystickState {
    /// Constructs a [`JoystickState`] from raw data.
    pub(crate) fn new(
        raw_x:      u16,
        raw_y:      u16,
        sw_pressed: bool,
        resolution: AdcResolution,
        deadzone:   f32,
    ) -> Self {
        Self {
            axis:   Axis::from_raw(raw_x, raw_y, resolution, deadzone),
            button: if sw_pressed { ButtonState::Pressed } else { ButtonState::Released },
        }
    }

    /// Returns the normalized axis values `(x, y)` in `[-1.0, +1.0]`.
    #[inline]
    pub fn normalized(self) -> (f32, f32) {
        self.axis.normalized()
    }

    /// Returns `true` if the SW button is pressed.
    #[inline]
    pub fn button_pressed(self) -> bool {
        self.button.is_pressed()
    }

    /// Returns `true` if the joystick is at rest and the button is released.
    #[inline]
    pub fn is_idle(self) -> bool {
        self.axis.is_centered() && self.button.is_released()
    }
}

// ── no_std math utilities ────────────────────────────────────────────────────

/// Normalizes a raw ADC value to `[-1.0, +1.0]` with a deadzone.
///
/// ## Symmetry
///
/// The 12-bit ADC returns `[0, 4095]`, with theoretical center `2047` (integer division).
/// The positive (`2048` steps) and negative (`2047` steps) ranges differ by one LSB.
/// A single divisor, `half = max / 2.0` (floating point), is used for both sides,
/// ensuring identical slopes and `normalize(0) == -1.0`, `normalize(max) == +1.0`.
///
/// ## Deadzone
///
/// Values whose normalized magnitude is less than `deadzone` are set to `0.0`.
/// The remaining range is rescaled so that `±1.0` remains reachable. If
/// `deadzone` is close to `1.0`, the divisor is protected against division by
/// zero or a near-zero value.
fn normalize(raw: u16, resolution: AdcResolution, deadzone: f32) -> f32 {
    let max  = resolution.max_value() as f32;
    let half = max * 0.5; // symmetric divisor for both sides

    // Symmetric linear mapping to [-1.0, +1.0]
    let norm = ((raw as f32 - half) / half).max(-1.0).min(1.0);

    // Apply the deadzone and rescale
    if norm.abs() < deadzone {
        0.0
    } else {
        let sign  = if norm >= 0.0 { 1.0_f32 } else { -1.0_f32 };
        // Protect against a pathological deadzone
        let scale = (1.0 - deadzone).max(f32::EPSILON);
        sign * ((norm.abs() - deadzone) / scale).min(1.0)
    }
}

/// Delegates to `embedded_f32_sqrt::sqrt`.
/// Returns `0.0` for negative or NaN inputs (which cannot occur here because
/// `magnitude()` always passes `x² + y² ≥ 0`).
#[inline]
fn sqrt_f32(x: f32) -> f32 {
    // sqrt(x) is defined for x ≥ 0; errors are impossible here.
    embedded_f32_sqrt::sqrt(x).unwrap_or(0.0)
}

/// Delegates to `embedded_trig_f32::atan2`.
/// Returns `0.0` if the point is at the origin (`Undefined`) or not finite.
#[inline]
fn atan2_f32(y: f32, x: f32) -> f32 {
    embedded_trig_f32::atan2(y, x).unwrap_or(0.0)
}