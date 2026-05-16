//! Gestion des erreurs du driver KY-023.
//!
//! [`JoystickError`] encapsule les erreurs pouvant survenir lors des lectures ADC.
//! La broche GPIO (`Input` d'Embassy) est infaillible : elle n'est donc pas représentée ici.

#[cfg(feature = "defmt")]
use defmt::Format;

/// Erreurs pouvant survenir lors de l'utilisation du driver KY-023.
///
/// # Paramètre générique
///
/// * `AdcErr` : type d'erreur retourné par `embassy_rp::adc::Adc::read`
///   (concrètement `embassy_rp::adc::Error`).
///
/// # Exemple
///
/// ```rust,no_run
/// match joystick.read().await {
///     Ok(state)                          => { /* traiter */ }
///     Err(JoystickError::AdcError(e))    => { /* panne ADC */ }
///     Err(JoystickError::InvalidConfig { field }) => { /* config invalide */ }
/// }
/// ```
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(Format))]
#[non_exhaustive]
pub enum JoystickError<AdcErr> {
    /// Une conversion ADC a échoué sur l'un des axes (X ou Y).
    AdcError(AdcErr),

    /// La configuration fournie est invalide.
    ///
    /// * `field` : nom du champ de configuration invalide (ex : `"deadzone"`)
    InvalidConfig {
        /// Nom du champ invalide.
        field: &'static str,
    },
}

impl<AdcErr> JoystickError<AdcErr> {
    /// Retourne `true` si l'erreur provient de l'ADC.
    #[inline]
    pub fn is_adc_error(&self) -> bool {
        matches!(self, JoystickError::AdcError(_))
    }

    /// Retourne `true` si l'erreur est due à une configuration invalide.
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