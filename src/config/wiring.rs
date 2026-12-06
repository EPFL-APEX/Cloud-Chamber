//! Construction physique de la machine : sur quelle broche/adresse chaque
//! capteur/actionneur est branché sur cette installation précise.
//!
//! Les compteurs (`NUMBER_OF_TEMP_SENSOR`...) et les index de rôle
//! (`PLATE_MID_IDX`...) restent dans
//! [`crate::cloud_chamber_hal::config`] plutôt qu'ici : le code générique du
//! HAL (`Sensors<Tmp, Prs>`, `RingBuffer<T, N>`...) en a besoin comme
//! paramètres de type, et le HAL ne doit pas dépendre de `crate::config`
//! (sens de dépendance inverse). Ce fichier assume cette forme et y branche
//! le câblage concret.
//!
//! # Organisation des GPIO (PCB désigné)
//!
//! - **GP2–5** : sorties relais **230 V** (optocoupleurs MOC3043, rail secteur)
//! - **GP6–9** : sorties relais **12 V et basses tensions**
//! - **GP13–15** : driver des tubes Nixie — cf. [`crate::drivers::nixie`]
//! - **GP16–20** : écran ILI9341 (SPI0 sur SCK/MOSI, CS/DC/RESET en GPIO)
//! - **GP22** : bus 1-Wire des DS18B20
//! - **GP23** : bouton-poussoir de l'encodeur rotatif
//! - **GP26–27** : I²C0, capteur de pression BME280
//! - **GP28–29** : voies B/A de l'encodeur rotatif

use crate::cloud_chamber_hal::config::NUMBER_OF_TEMP_SENSOR;

// ─── Relais 230 V (GP2–5) ────────────────────────────────────────────────────
//
// Ces quatre sorties coupent le secteur : ne rien brancher d'autre sur cette
// rangée au bring-up.

/// Relais de sécurité haute tension.
pub const PIN_HV_RELAY: u8 = 2;
/// Relais du compresseur frigorifique.
pub const PIN_COMPRESSOR_RELAY: u8 = 3;
/// Chauffage de l'isopropanol.
pub const PIN_ISO_HEATER_RELAY: u8 = 4;
/// Chauffage anti-buée de la vitre supérieure.
pub const PIN_WINDOW_HEATER_RELAY: u8 = 5;

// ─── Relais 12 V et basses tensions (GP6–9) ──────────────────────────────────

/// Pompe de circulation de l'isopropanol (12 V).
pub const PIN_PUMP_RELAY: u8 = 6;
/// Éclairage de la chambre (deux ampoules sur le même circuit).
pub const PIN_LIGHTS_RELAY: u8 = 7;
/// Ventilateurs du radiateur (actif à l'état haut).
pub const PIN_FANS_RELAY: u8 = 8;
/// Bande LED du compartiment machine (MOSFET actif haut), pour voir la
/// mécanique fonctionner. Commande opérateur uniquement depuis le menu —
/// hors du cycle automatique, contrairement à `PIN_LIGHTS_RELAY` (éclairage
/// de la chambre). Pas dans `safe_panic::POWER_OUTPUT_PINS` : voir
/// `drivers::relay::LedStrip` pour le pourquoi.
pub const PIN_LED_STRIP: u8 = 9;

// ─── Tubes Nixie (GP13–15) ───────────────────────────────────────────────────
//
// Trois fils vers les deux 74HC595 en cascade — cf. `drivers::nixie`.

/// Ligne de données série (DS du premier 74HC595).
pub const PIN_NIXIE_DATA: u8 = 13;
/// Horloge série (SHCP des deux 74HC595).
pub const PIN_NIXIE_CLK: u8 = 14;
/// Verrouillage (STCP des deux 74HC595).
pub const PIN_NIXIE_LATCH: u8 = 15;

// ─── Écran SPI (ILI9341, 320x240) — GP16–20 ──────────────────────────────────
//
// SCK/MOSI passent par le périphérique SPI0 matériel (broches valides pour
// ce rôle d'après la table RP2040, vérifiées par `ValidatedPinSck`/`Tx`) ;
// CS/DC/RESET sont de simples GPIO pilotés en logiciel.

/// Écran — Data/Command.
pub const PIN_SCREEN_DC: u8 = 16;
/// Écran — reset actif bas.
pub const PIN_SCREEN_RESET: u8 = 17;
/// Écran — horloge SPI0.
pub const PIN_SCREEN_SCK: u8 = 18;
/// Écran — données SPI0 (MOSI).
pub const PIN_SCREEN_MOSI: u8 = 19;
/// Écran — sélection (chip select, logiciel).
pub const PIN_SCREEN_CS: u8 = 20;

// ─── Bus 1-Wire (GP22) ───────────────────────────────────────────────────────

/// Bus 1-Wire pour les DS18B20 (avec pull-up 4.7 kΩ externe).
pub const PIN_ONEWIRE: u8 = 22;

// ─── Encodeur rotatif de l'UI (quadrature) — GP23, GP28–29 ───────────────────
// cf. `drivers::encoder`.

/// Bouton-poussoir intégré à l'encodeur.
pub const PIN_ENCODER_SW: u8 = 23;
/// Voie B de la quadrature.
pub const PIN_ENCODER_B: u8 = 28;
/// Voie A de la quadrature.
pub const PIN_ENCODER_A: u8 = 29;

// ─── I²C0 — capteur de pression (GP26–27) ────────────────────────────────────

/// I²C SDA pour les capteurs (BME280, adresse 0x76).
pub const PIN_I2C_SDA: u8 = 26;
/// I²C SCL pour les capteurs.
pub const PIN_I2C_SCL: u8 = 27;

// ─── Contrôle d'unicité ──────────────────────────────────────────────────────

/// Toutes les broches attribuées ci-dessus, avec le rôle qui les réclame.
///
/// Sert uniquement au contrôle d'unicité juste en dessous — deux rôles sur
/// la même broche ne peuvent pas fonctionner, et rien dans le typage ne
/// l'empêche : `gpio::new_pin` prend un numéro, pas un jeton unique.
/// Ce tableau doit rester en phase avec les constantes ; une broche ajoutée
/// et oubliée ici n'est simplement pas vérifiée.
const ASSIGNED_PINS: [(&str, u8); 22] = [
    ("PIN_HV_RELAY", PIN_HV_RELAY),
    ("PIN_COMPRESSOR_RELAY", PIN_COMPRESSOR_RELAY),
    ("PIN_ISO_HEATER_RELAY", PIN_ISO_HEATER_RELAY),
    ("PIN_WINDOW_HEATER_RELAY", PIN_WINDOW_HEATER_RELAY),
    ("PIN_PUMP_RELAY", PIN_PUMP_RELAY),
    ("PIN_LIGHTS_RELAY", PIN_LIGHTS_RELAY),
    ("PIN_FANS_RELAY", PIN_FANS_RELAY),
    ("PIN_LED_STRIP", PIN_LED_STRIP),
    ("PIN_NIXIE_DATA", PIN_NIXIE_DATA),
    ("PIN_NIXIE_CLK", PIN_NIXIE_CLK),
    ("PIN_NIXIE_LATCH", PIN_NIXIE_LATCH),
    ("PIN_SCREEN_DC", PIN_SCREEN_DC),
    ("PIN_SCREEN_RESET", PIN_SCREEN_RESET),
    ("PIN_SCREEN_SCK", PIN_SCREEN_SCK),
    ("PIN_SCREEN_MOSI", PIN_SCREEN_MOSI),
    ("PIN_SCREEN_CS", PIN_SCREEN_CS),
    ("PIN_ONEWIRE", PIN_ONEWIRE),
    ("PIN_ENCODER_SW", PIN_ENCODER_SW),
    ("PIN_ENCODER_B", PIN_ENCODER_B),
    ("PIN_ENCODER_A", PIN_ENCODER_A),
    ("PIN_I2C_SDA", PIN_I2C_SDA),
    ("PIN_I2C_SCL", PIN_I2C_SCL),
];

/// Échoue **à la compilation** si deux rôles se partagent une broche.
///
/// A rattrapé un vrai conflit : `PIN_WINDOW_HEATER_RELAY` valait 21, comme
/// `PIN_I2C_SCL`. Configurer la broche en sortie relais aurait coupé le bus
/// I²C — donc le capteur de pression, donc la surveillance de sécurité HP —
/// et ça ne se serait vu qu'au bring-up, sous forme d'un I²C muet.
const _: () = {
    let mut i = 0;
    while i < ASSIGNED_PINS.len() {
        let mut j = i + 1;
        while j < ASSIGNED_PINS.len() {
            if ASSIGNED_PINS[i].1 == ASSIGNED_PINS[j].1 {
                panic!("deux roles sont cables sur la meme broche GPIO");
            }
            j += 1;
        }
        i += 1;
    }
};

// ─── Labels des capteurs de température ──────────────────────────────────────

pub const TEMP_LABELS: [&str; NUMBER_OF_TEMP_SENSOR] = [
    "sortie radiateur",
    "chauffage ipa",
    "entree radiateur",
    "milieu plaque",
    "compresseur",
    "sortie plaque",
    "entree compresseur",
    "entree plaque",
];
