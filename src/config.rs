//! Configuration du driver KY-023.
//!
//! [`JoystickConfig`] regroupe tous les paramètres ajustables du driver :
//! résolution ADC, zone morte et comportement de normalisation.

use crate::error::JoystickError;

// ── Feature defmt ─────────────────────────────────────────────────────────────

#[cfg(feature = "defmt")]
use defmt::Format;

// ── Résolution ADC ────────────────────────────────────────────────────────────

/// Résolution du convertisseur ADC utilisé pour lire les axes.
///
/// Détermine la valeur maximale attendue en sortie de l'ADC et donc
/// le point central utilisé pour la normalisation.
///
/// | Variant | Bits | Valeur max | Centre théorique |
/// |---------|------|------------|-----------------|
/// | `Bits8`  | 8  | 255        | 127             |
/// | `Bits10` | 10 | 1023       | 511             |
/// | `Bits12` | 12 | 4095       | 2047            |
/// | `Bits16` | 16 | 65535      | 32767           |
///
/// Le RP2040 et le RP2350 utilisent un ADC 12 bits nativement ;
/// Embassy peut retourner des valeurs 12 bits dans un `u16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub enum AdcResolution {
    /// ADC 8 bits : valeurs dans `[0, 255]`
    Bits8,
    /// ADC 10 bits :valeurs dans `[0, 1023]`
    Bits10,
    /// ADC 12 bits :valeurs dans `[0, 4095]` (**défaut RP2040/RP2350**)
    Bits12,
    /// ADC 16 bits : valeurs dans `[0, 65535]`
    Bits16,
}

impl AdcResolution {
    /// Valeur maximale pour cette résolution.
    #[inline]
    pub const fn max_value(self) -> u16 {
        match self {
            AdcResolution::Bits8  => 255,
            AdcResolution::Bits10 => 1023,
            AdcResolution::Bits12 => 4095,
            AdcResolution::Bits16 => 65535,
        }
    }

    /// Valeur du centre théorique (midpoint) pour cette résolution.
    #[inline]
    pub const fn center(self) -> u16 {
        self.max_value() / 2
    }
}

impl Default for AdcResolution {
    /// Résolution par défaut : 12 bits (RP2040/RP2350).
    fn default() -> Self {
        AdcResolution::Bits12
    }
}

// ── Configuration principale ──────────────────────────────────────────────────

/// Configuration du driver joystick KY-023.
///
/// Utilisez [`JoystickConfig::default()`] pour les réglages standards,
/// ou construisez une configuration personnalisée avec le builder.
///
/// # Exemple
///
/// ```rust,no_run
/// use embassy_ky023_joystick::{JoystickConfig, AdcResolution};
///
/// // Configuration par défaut (12 bits, zone morte 5 %)
/// let config = JoystickConfig::default();
///
/// // Configuration personnalisée
/// let config = JoystickConfig::builder()
///     .resolution(AdcResolution::Bits12)
///     .deadzone(0.08)   // 8 % de zone morte
///     .build()
///     .expect("configuration valide");
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub struct JoystickConfig {
    /// Résolution de l'ADC utilisé pour les axes X et Y.
    pub(crate) resolution: AdcResolution,

    /// Zone morte en fraction de la plage totale `[0.0, 0.5[`.
    ///
    /// Les valeurs normalisées dont la magnitude est inférieure à ce seuil
    /// sont ramenées à `0.0` pour filtrer le bruit mécanique au repos.
    ///
    /// - `0.0` → aucune zone morte (comportement brut)
    /// - `0.05` → 5 % de zone morte (**valeur par défaut**)
    /// - `0.15` → 15 % (joysticks très imprécis)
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
    /// Retourne la résolution ADC configurée.
    #[inline]
    pub fn resolution(&self) -> AdcResolution { self.resolution }

    /// Retourne la zone morte configurée.
    #[inline]
    pub fn deadzone(&self) -> f32 { self.deadzone }
    /// Valide la configuration et retourne une erreur si un champ est hors limites.
    ///
    /// Appelé automatiquement par [`JoystickConfigBuilder::build`].
    ///
    /// # Erreurs
    ///
    /// * `deadzone` doit être dans `[0.0, 0.5[`
    pub fn validate<A>(&self) -> Result<(), JoystickError<A>> {
        if self.deadzone < 0.0 || self.deadzone >= 0.5 {
            return Err(JoystickError::InvalidConfig { field: "deadzone" });
        }
        Ok(())
    }

    /// Retourne un builder pour construire une configuration validée.
    #[inline]
    pub fn builder() -> JoystickConfigBuilder {
        JoystickConfigBuilder::default()
    }
}

// ── Builder ───────────────────────────────────────────────────────────────────

/// Builder pour [`JoystickConfig`] avec validation à la construction.
///
/// # Exemple
///
/// ```rust,no_run
/// let config = JoystickConfig::builder()
///     .resolution(AdcResolution::Bits12)
///     .deadzone(0.10)
///     .build::<embassy_rp::adc::Error>()
///     .unwrap();
/// ```
#[derive(Debug, Default)]
pub struct JoystickConfigBuilder {
    resolution: Option<AdcResolution>,
    deadzone:   Option<f32>,
}

impl JoystickConfigBuilder {
    /// Définit la résolution ADC.
    #[inline]
    pub fn resolution(mut self, r: AdcResolution) -> Self {
        self.resolution = Some(r);
        self
    }

    /// Définit la zone morte (fraction de la plage, `[0.0, 0.5[`).
    #[inline]
    pub fn deadzone(mut self, d: f32) -> Self {
        self.deadzone = Some(d);
        self
    }

    /// Construit la [`JoystickConfig`] après validation.
    ///
    /// # Erreurs
    ///
    /// Retourne [`JoystickError::InvalidConfig`] si un paramètre est invalide.
    pub fn build<A>(self) -> Result<JoystickConfig, JoystickError<A>> {
        let config = JoystickConfig {
            resolution: self.resolution.unwrap_or_default(),
            deadzone:   self.deadzone.unwrap_or(0.05),
        };
        config.validate()?;
        Ok(config)
    }
}