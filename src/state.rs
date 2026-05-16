// Types représentant l'état du joystick KY-023.
//
// Ce module expose :
// - [`JoystickState`] : snapshot complet (axes + bouton)
// - [`Axis`]          : valeurs des axes X et Y (brutes et normalisées)
// - [`ButtonState`]   : état du bouton SW

use crate::config::AdcResolution;

// ── Feature defmt ─────────────────────────────────────────────────────────────

#[cfg(feature = "defmt")]
use defmt::Format;

// ── ButtonState ───────────────────────────────────────────────────────────────

/// État du bouton poussoir SW du KY-023.
///
/// Le bouton est **actif bas** sur le module KY-023 :
/// - Signal = GND → [`ButtonState::Pressed`]
/// - Signal = VCC → [`ButtonState::Released`]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub enum ButtonState {
    /// Bouton enfoncé (signal bas, GND).
    Pressed,
    /// Bouton relâché (signal haut, VCC via pull-up).
    Released,
}

impl ButtonState {
    /// Retourne `true` si le bouton est enfoncé.
    #[inline]
    pub fn is_pressed(self) -> bool {
        self == ButtonState::Pressed
    }

    /// Retourne `true` si le bouton est relâché.
    #[inline]
    pub fn is_released(self) -> bool {
        self == ButtonState::Released
    }
}

// ── Axis ──────────────────────────────────────────────────────────────────────

/// Valeurs des axes X et Y du joystick.
///
/// Conserve à la fois les valeurs brutes ADC et les valeurs normalisées.
/// La normalisation mappe la plage `[0, max]` vers `[-1.0, +1.0]` avec
/// application optionnelle d'une zone morte autour du centre.
///
/// ## Conventions d'axe
///
/// | Direction | Axe X | Axe Y |
/// |-----------|-------|-------|
/// | Gauche    | -1.0  |  0.0  |
/// | Droite    | +1.0  |  0.0  |
/// | Bas       |  0.0  | -1.0  |
/// | Haut      |  0.0  | +1.0  |
/// | Centre    |  0.0  |  0.0  |
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub struct Axis {
    /// Valeur ADC brute de l'axe X (`[0, max_resolution]`).
    pub raw_x: u16,
    /// Valeur ADC brute de l'axe Y (`[0, max_resolution]`).
    pub raw_y: u16,
    /// Valeur normalisée de l'axe X (`[-1.0, +1.0]`), zone morte appliquée.
    pub x: f32,
    /// Valeur normalisée de l'axe Y (`[-1.0, +1.0]`), zone morte appliquée.
    pub y: f32,
}

impl Axis {
    /// Construit un [`Axis`] depuis les valeurs ADC brutes.
    ///
    /// Applique la normalisation et la zone morte selon la résolution fournie.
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

    /// Retourne les valeurs normalisées sous forme de tuple `(x, y)`.
    ///
    /// Chaque valeur est dans `[-1.0, +1.0]`.
    #[inline]
    pub fn normalized(self) -> (f32, f32) {
        (self.x, self.y)
    }

    /// Retourne `true` si le joystick est en position de repos (dans la zone morte).
    ///
    /// Utilise une comparaison par epsilon plutôt que `== 0.0` pour rester
    /// robuste si la logique de normalisation évolue.
    #[inline]
    pub fn is_centered(self) -> bool {
        self.x.abs() < f32::EPSILON && self.y.abs() < f32::EPSILON
    }

    /// Retourne la magnitude du vecteur `(x, y)` dans `[0.0, √2]`.
    ///
    /// Utile pour détecter l'intensité du déplacement indépendamment de la direction.
    /// Délègue à [`embedded_f32_sqrt`] — Newton-Raphson, no_std, sans FPU requise.
    #[inline]
    pub fn magnitude(self) -> f32 {
        sqrt_f32(self.x * self.x + self.y * self.y)
    }

    /// Retourne l'angle en radians dans `[-π, +π]` (axes mathématiques conventionnels).
    ///
    /// Retourne `0.0` si le joystick est centré.
    #[inline]
    pub fn angle_radians(self) -> f32 {
        atan2_f32(self.y, self.x)
    }
}

// ── JoystickState ─────────────────────────────────────────────────────────────

/// Snapshot complet de l'état du joystick KY-023 à un instant T.
///
/// Combine les axes X/Y et l'état du bouton SW dans une structure immuable.
///
/// # Exemple
///
/// ```rust,no_run
/// let state = joystick.read().await?;
///
/// // Valeurs normalisées
/// let (x, y) = state.normalized();
///
/// // Bouton
/// if state.button_pressed() {
///     // action bouton
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "defmt", derive(Format))]
pub struct JoystickState {
    /// Axes X et Y avec leurs valeurs brutes et normalisées.
    pub axis: Axis,
    /// État du bouton SW.
    pub button: ButtonState,
}

impl JoystickState {
    /// Construit un [`JoystickState`] depuis les données brutes.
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

    /// Retourne les valeurs normalisées des axes `(x, y)` dans `[-1.0, +1.0]`.
    #[inline]
    pub fn normalized(self) -> (f32, f32) {
        self.axis.normalized()
    }

    /// Retourne `true` si le bouton SW est enfoncé.
    #[inline]
    pub fn button_pressed(self) -> bool {
        self.button.is_pressed()
    }

    /// Retourne `true` si le joystick est en position de repos et le bouton relâché.
    #[inline]
    pub fn is_idle(self) -> bool {
        self.axis.is_centered() && self.button.is_released()
    }
}

// ── Utilitaires mathématiques no_std ─────────────────────────────────────────

/// Normalise une valeur ADC brute vers `[-1.0, +1.0]` avec zone morte.
///
/// ## Symétrie
///
/// L'ADC 12 bits retourne `[0, 4095]`, centre théorique = `2047` (division entière).
/// La plage positive (`2048` pas) et négative (`2047` pas) diffèrent d'un LSB.
/// On utilise un seul diviseur `half = max / 2.0` (flottant) pour les deux côtés,
/// ce qui garantit une pente identique et `normalize(0) == -1.0`, `normalize(max) == +1.0`.
///
/// ## Zone morte
///
/// Les valeurs dont la magnitude normalisée est inférieure à `deadzone` sont
/// ramenées à `0.0`. La plage restante est re-normalisée pour que `±1.0`
/// reste atteignable. Si `deadzone` est proche de `1.0` (configuration invalide
/// passée directement via les champs publics), le diviseur est protégé contre
/// une division par zéro ou quasi-zéro.
fn normalize(raw: u16, resolution: AdcResolution, deadzone: f32) -> f32 {
    let max  = resolution.max_value() as f32;
    let half = max * 0.5; // diviseur symétrique pour les deux côtés

    // Mappage linéaire symétrique vers [-1.0, +1.0]
    let norm = ((raw as f32 - half) / half).max(-1.0).min(1.0);

    // Application de la zone morte avec re-normalisation
    if norm.abs() < deadzone {
        0.0
    } else {
        let sign  = if norm >= 0.0 { 1.0_f32 } else { -1.0_f32 };
        // Protection contre deadzone pathologique (champs publics non validés)
        let scale = (1.0 - deadzone).max(f32::EPSILON);
        sign * ((norm.abs() - deadzone) / scale).min(1.0)
    }
}

/// Délègue à `embedded_f32_sqrt::sqrt`.
/// Retourne `0.0` pour les entrées négatives ou NaN (ne peut pas survenir
/// ici car `magnitude()` passe toujours `x² + y² ≥ 0`).
#[inline]
fn sqrt_f32(x: f32) -> f32 {
    // sqrt(x) est défini pour x ≥ 0 ; les erreurs sont impossibles ici.
    embedded_f32_sqrt::sqrt(x).unwrap_or(0.0)
}

/// Délègue à `embedded_trig_f32::atan2`.
/// Retourne `0.0` si le point est à l'origine (`Undefined`) ou non fini.
#[inline]
fn atan2_f32(y: f32, x: f32) -> f32 {
    embedded_trig_f32::atan2(y, x).unwrap_or(0.0)
}