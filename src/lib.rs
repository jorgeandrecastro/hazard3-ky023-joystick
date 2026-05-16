//! # embassy-ky023-joystick
//!
//! Driver asynchrone `no_std` pour le module joystick double-axe **KY-023** (compatible PS2),
//! conçu pour fonctionner avec le framework [Embassy](https://embassy.dev) sur RP2040 / RP2350.
//!
//! ## Description matérielle
//!
//! Le KY-023 expose :
//! - **VRx** : tension analogique représentant l'axe X (0 V = gauche, VCC = droite)
//! - **VRy** : tension analogique représentant l'axe Y (0 V = bas,   VCC = haut)
//! - **SW**  : bouton poussoir actif bas (appui = GND, repos = VCC via pull-up)
//!
//! ```text
//!              ┌──────────────┐
//!   GND ───────┤ GND          │
//!   VCC ───────┤ +5V          │
//!   VRx ───────┤ VRx   KY-023 │
//!   VRy ───────┤ VRy          │
//!   SW  ───────┤ SW           │
//!              └──────────────┘
//! ```
//!
//! ## Caractéristiques
//!
//! - ✅ **Asynchrone** :`embassy_rp::adc::Adc::read` pour les axes
//! - ✅ **`no_std`** : aucune allocation, zéro dépendance à `std`
//! - ✅ **Gestion d'erreurs** : enum [`JoystickError`] typé, jamais de `unwrap`
//! - ✅ **Normalisation** : valeurs brutes ou normalisées `[-1.0, +1.0]`
//! - ✅ **Zone morte configurable** : filtre le bruit mécanique au centre
//! - ✅ **defmt optionnel** : logging léger activé via feature `defmt`
//!
//! ## Câblage recommandé (Raspberry Pi Pico)
//!
//! | KY-023 | Pico         | Rôle               |
//! |--------|--------------|--------------------|
//! | GND    | GND          | Masse commune      |
//! | +5V    | 3V3(OUT)     | Alimentation 3.3 V |
//! | VRx    | GP26 (ADC0)  | Axe X analogique   |
//! | VRy    | GP27 (ADC1)  | Axe Y analogique   |
//! | SW     | GP22         | Bouton (pull-up)    |
//!
//! ## Exemple minimal
//!
//! ```rust,no_run
//! use embassy_ky023_joystick::{Joystick, JoystickConfig};
//! use embassy_rp::adc::{Adc, Channel, Config as AdcConfig};
//! use embassy_rp::gpio::{Input, Pull};
//!
//! #[embassy_executor::main]
//! async fn main(_spawner: embassy_executor::Spawner) {
//!     let p = embassy_rp::init(Default::default());
//!
//!     let adc  = Adc::new(p.ADC, embassy_rp::interrupt::ADC_IRQ_FIFO, AdcConfig::default());
//!     let ch_x = Channel::new_pin(p.PIN_26, Pull::None);
//!     let ch_y = Channel::new_pin(p.PIN_27, Pull::None);
//!     let sw   = Input::new(p.PIN_22, Pull::Up);
//!
//!     let mut joystick = Joystick::new(adc, ch_x, ch_y, sw, JoystickConfig::default());
//!
//!     loop {
//!         match joystick.read().await {
//!             Ok(state) => {
//!                 let (x, y)  = state.normalized();
//!                 let pressed = state.button_pressed();
//!             }
//!             Err(e) => { /* gérer JoystickError */ }
//!         }
//!         embassy_time::Timer::after_millis(10).await;
//!     }
//! }
//! ```

#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

// ── Modules internes ──────────────────────────────────────────────────────────

mod config;
mod error;
mod state;

// ── Ré-exports publics ────────────────────────────────────────────────────────

pub use config::{AdcResolution, JoystickConfig, JoystickConfigBuilder};
pub use error::JoystickError;
pub use state::{Axis, ButtonState, JoystickState};

// ── Imports Embassy ───────────────────────────────────────────────────────────

use embassy_rp::adc::{Adc, Async, Channel, Error as AdcError};
use embassy_rp::gpio::Input;

// ── Driver principal ──────────────────────────────────────────────────────────

/// Driver principal pour le module joystick KY-023.
///
/// Utilise les types concrets d'Embassy RP2040 :
/// - [`Adc<'d, Async>`](embassy_rp::adc::Adc) pour les conversions asynchrones
/// - [`Channel<'d>`](embassy_rp::adc::Channel) pour chaque axe (VRx, VRy)
/// - [`Input<'d>`](embassy_rp::gpio::Input) pour le bouton SW (infaillible)
///
/// # Durée de vie `'d`
///
/// Liée aux périphériques Embassy (`p.ADC`, `p.PIN_xx`) issus de
/// `embassy_rp::init()`. Le driver ne peut pas survivre à ces périphériques.
pub struct Joystick<'d> {
    adc:    Adc<'d, Async>,
    ch_x:   Channel<'d>,
    ch_y:   Channel<'d>,
    sw:     Input<'d>,
    config: JoystickConfig,
}

impl<'d> Joystick<'d> {
    /// Crée une nouvelle instance du driver.
    ///
    /// # Arguments
    ///
    /// * `adc`    :`Adc<'d, Async>` Embassy déjà initialisé
    /// * `ch_x`   : `Channel` pour l'axe X (ex : `Channel::new_pin(p.PIN_26, Pull::None)`)
    /// * `ch_y`   : `Channel` pour l'axe Y (ex : `Channel::new_pin(p.PIN_27, Pull::None)`)
    /// * `sw`     : `Input` GPIO pour SW  (ex : `Input::new(p.PIN_22, Pull::Up)`)
    /// * `config` : configuration du driver (voir [`JoystickConfig`])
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

    /// Lit l'état complet du joystick (axes X/Y + bouton) en une seule opération.
    ///
    /// Effectue deux conversions ADC asynchrones successives puis lit SW de façon
    /// synchrone (lecture GPIO instantanée et infaillible sur Embassy RP2040).
    ///
    /// # Erreurs
    ///
    /// Retourne [`JoystickError::AdcError`] si une conversion ADC échoue.
    ///
    /// # Exemple
    ///
    /// ```rust,no_run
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

    /// Lit uniquement les axes X et Y, sans lire le bouton.
    ///
    /// Utile lorsque SW n'est pas câblé ou non utilisé.
    ///
    /// # Erreurs
    ///
    /// Retourne [`JoystickError::AdcError`] si une conversion ADC échoue.
    pub async fn read_axes(&mut self) -> Result<Axis, JoystickError<AdcError>> {
        let raw_x = self.adc.read(&mut self.ch_x).await
            .map_err(JoystickError::AdcError)?;

        let raw_y = self.adc.read(&mut self.ch_y).await
            .map_err(JoystickError::AdcError)?;

        Ok(Axis::from_raw(raw_x, raw_y, self.config.resolution, self.config.deadzone))
    }

    /// Lit uniquement l'état du bouton SW (synchrone, infaillible).
    ///
    /// Retourne [`ButtonState::Pressed`] si SW est bas (bouton enfoncé),
    /// [`ButtonState::Released`] sinon.
    pub fn read_button(&mut self) -> ButtonState {
        if self.sw.is_low() { ButtonState::Pressed } else { ButtonState::Released }
    }

    /// Retourne une référence à la configuration active.
    #[inline]
    pub fn config(&self) -> &JoystickConfig {
        &self.config
    }

    /// Met à jour la configuration à la volée (zone morte, résolution).
    #[inline]
    pub fn set_config(&mut self, config: JoystickConfig) {
        self.config = config;
    }

    /// Consomme le driver et retourne les périphériques sous-jacents.
    ///
    /// Utile pour récupérer l'ADC, les canaux ou la broche si le driver doit
    /// être désalloué ou réutilisé.
    #[inline]
    pub fn release(self) -> (Adc<'d, Async>, Channel<'d>, Channel<'d>, Input<'d>) {
        (self.adc, self.ch_x, self.ch_y, self.sw)
    }
}