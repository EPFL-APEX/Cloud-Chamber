//! Driver de l'afficheur à tubes Nixie : température sur deux chiffres avec
//! signe négatif.
//!
//! # Montage
//!
//! Trois GPIO (cf. [`crate::config::wiring::PIN_NIXIE_*`]) vers :
//!
//! ```text
//!   MCU ──DATA──▶ DS   74HC595 #1 ──Q7'──▶ DS   74HC595 #2
//!   MCU ──CLOCK─▶ SHCP des deux 74HC595        │ STCP ◀──LATCH── MCU
//!                                              │
//!                     74HC595 #1 (registre proche) : bits 0-3 = dizaine, bits 4-7 = unité
//!                                                ──▶ 2× K155ID1 (BCD → 10 cathodes)
//!                     74HC595 #2 (registre lointain) : bit 0 = NE-2 (signe moins)
//! ```
//!
//! # Trame
//!
//! 16 bits envoyés MSB-first (le premier octet shifté termine dans le
//! registre le plus éloigné), puis un pulse de latch (bas → haut) qui copie
//! le registre de shift vers les sorties :
//!
//! 1. octet NE-2 (registre lointain) : bit 0 à 1 = signe moins allumé ;
//! 2. octet chiffres (registre proche) : `(unités << 4) | dizaines`, chaque
//!    nibble BCD attaque un K155ID1.
//!
//! Propriété du K155ID1 utilisée par [`NixieDisplay::blank`] : les codes BCD
//! 10–15 (0xA–0xF) éteignent toutes les cathodes du décodeur.
//!
//! # Pas de délai
//!
//! Aucun `DelayNs` : les largeurs d'impulsion minimales du 74HC595 sont de
//! l'ordre de la dizaine de nanosecondes, et un bit-bang GPIO sur RP2040
//! met déjà ~100 ns par écriture de registre — deux ordres de grandeur
//! au-dessus. Ajouter un délai ne ferait que ralentir l'affichage.
//!
//! # Plage
//!
//! Deux chiffres → **-99 à +99 °C**. [`NixieDisplay::show_temperature`]
//! arrondit à l'entier le plus proche et bride dans cette plage ; une
//! température `NaN` (capteur muet) éteint les tubes via [`NixieDisplay::blank`].

use embedded_hal::digital::OutputPin;

use crate::cloud_chamber_hal::units::Celsius;

/// Bit du registre lointain (74HC595 #2) pilotant la lampe néon NE-2.
const NEON_MINUS_BIT: u8 = 0b0000_0001;

/// Valeur absolue maximale affichable sur deux chiffres.
const MAX_ABS_C: i16 = 99;

/// Afficheur Nixie piloté par trois GPIO bit-bangés.
///
/// Générique sur les broches (`embedded_hal::digital::OutputPin`) : la logique
/// de trame est testée sur hôte avec des mocks, le matériel réel branche des
/// `Pin<_, FunctionSio<SioOutput>, _>` du HAL. Les trois broches doivent
/// partager le même type d'erreur (`Data::Error`).
pub struct NixieDisplay<Data, Clk, Latch>
where
    Data: OutputPin,
    Clk: OutputPin<Error = Data::Error>,
    Latch: OutputPin<Error = Data::Error>,
{
    data: Data,
    clk: Clk,
    latch: Latch,
}

impl<Data, Clk, Latch> NixieDisplay<Data, Clk, Latch>
where
    Data: OutputPin,
    Clk: OutputPin<Error = Data::Error>,
    Latch: OutputPin<Error = Data::Error>,
{
    /// Construit l'afficheur et force les trois broches à l'état bas — état
    /// de repos du 74HC595 (latch bas = sorties inchangées, clock bas).
    ///
    /// Comme [`crate::drivers::relay::Relay::new`], l'erreur d'écriture est
    /// ignorée ici : `new` ne peut pas rendre de `Result` sans contaminer le
    /// point de composition, et une broche qui refuse déjà d'être écrite au
    /// démarrage se signalera au premier affichage.
    ///
    /// **N'éteint pas les tubes** : le power-on reset du 74HC595 ne garantit
    /// pas l'état des sorties — appeler [`blank`](Self::blank) après `new`.
    pub fn new(mut data: Data, mut clk: Clk, mut latch: Latch) -> Self {
        let _ = data.set_low();
        let _ = clk.set_low();
        let _ = latch.set_low();
        Self { data, clk, latch }
    }

    /// Affiche une température en °C : arrondie à l'entier, bridée à
    /// ±99, signe moins sur la NE-2 si négative.
    ///
    /// `NaN` (capteur muet) éteint les tubes plutôt que d'afficher une
    /// valeur fausse — cf. doc de module.
    pub fn show_temperature(&mut self, temp: Celsius) -> Result<(), Data::Error> {
        if temp.is_nan() {
            return self.blank();
        }
        // `libm::roundf` : `f32::round` n'existe pas en `core` (no_std) —
        // même sémantique (à distance égale, hors de zéro).
        let clamped = libm::roundf(temp.0).clamp(-(MAX_ABS_C as f32), MAX_ABS_C as f32);
        let value = clamped as i16;
        let abs = value.unsigned_abs();
        self.show_digits(value < 0, (abs / 10) as u8, (abs % 10) as u8)
    }

    /// Affiche deux chiffres BCD et l'état du signe, brut.
    ///
    /// `tens`/`units` au-delà de 9 envoient un code invalide au K155ID1, qui
    /// éteint le chiffre correspondant — pratique pour un digit éteint.
    pub fn show_digits(&mut self, negative: bool, tens: u8, units: u8) -> Result<(), Data::Error> {
        let neon = if negative { NEON_MINUS_BIT } else { 0x00 };
        let digits = (units << 4) | tens;
        self.latch.set_low()?;
        self.shift_byte(neon)?;
        self.shift_byte(digits)?;
        self.latch.set_high()?;
        Ok(())
    }

    /// Éteint tous les tubes et la NE-2 : NE-2 à 0, deux nibbles à 0xF
    /// (code invalide K155ID1 = toutes cathodes éteintes).
    pub fn blank(&mut self) -> Result<(), Data::Error> {
        self.latch.set_low()?;
        self.shift_byte(0x00)?;
        self.shift_byte(0xFF)?;
        self.latch.set_high()?;
        Ok(())
    }

    /// Envoie un octet MSB-first : donnée posée, puis front montant sur
    /// l'horloge (c'est lui que le 74HC595 échantillonne).
    fn shift_byte(&mut self, byte: u8) -> Result<(), Data::Error> {
        for i in (0..8).rev() {
            if byte & (1 << i) != 0 {
                self.data.set_high()?;
            } else {
                self.data.set_low()?;
            }
            self.clk.set_high()?;
            self.clk.set_low()?;
        }
        Ok(())
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use core::convert::Infallible;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::vec::Vec;

    /// Événement enregistré sur une broche mock.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Ev {
        Data(bool),
        Clk(bool),
        Latch(bool),
    }

    type SharedLog = Rc<RefCell<Vec<Ev>>>;

    struct MockPin {
        ev: fn(bool) -> Ev,
        log: SharedLog,
    }

    impl MockPin {
        fn new(ev: fn(bool) -> Ev, log: &SharedLog) -> Self {
            Self { ev, log: log.clone() }
        }
    }

    impl embedded_hal::digital::ErrorType for MockPin {
        type Error = Infallible;
    }

    impl OutputPin for MockPin {
        fn set_high(&mut self) -> Result<(), Self::Error> {
            self.log.borrow_mut().push((self.ev)(true));
            Ok(())
        }
        fn set_low(&mut self) -> Result<(), Self::Error> {
            self.log.borrow_mut().push((self.ev)(false));
            Ok(())
        }
    }

    fn make_display() -> (NixieDisplay<MockPin, MockPin, MockPin>, SharedLog) {
        let log: SharedLog = Rc::new(RefCell::new(Vec::new()));
        let d = NixieDisplay::new(
            MockPin::new(Ev::Data, &log),
            MockPin::new(Ev::Clk, &log),
            MockPin::new(Ev::Latch, &log),
        );
        (d, log)
    }

    /// Reconstruit les octets reçus : un bit est échantillonné à chaque front
    /// montant de clock (dernier `Data` écrit avant), regroupés par 8,
    /// MSB first. Rend aussi la séquence d'états du latch.
    fn decode(log: &[Ev]) -> (Vec<u8>, Vec<bool>) {
        let mut bits: Vec<bool> = Vec::new();
        let mut last_data = false;
        let mut latch_states = Vec::new();
        for ev in log {
            match *ev {
                Ev::Data(b) => last_data = b,
                Ev::Clk(true) => bits.push(last_data),
                Ev::Clk(false) => {}
                Ev::Latch(b) => latch_states.push(b),
            }
        }
        let bytes = bits
            .chunks(8)
            .map(|chunk| chunk.iter().fold(0u8, |acc, &b| (acc << 1) | b as u8))
            .collect();
        (bytes, latch_states)
    }

    #[test]
    fn new_forces_all_pins_low() {
        let (_d, log) = make_display();
        assert_eq!(
            *log.borrow(),
            vec![Ev::Data(false), Ev::Clk(false), Ev::Latch(false)]
        );
    }

    #[test]
    fn positive_temperature_7() {
        let (mut d, log) = make_display();
        log.borrow_mut().clear();
        d.show_temperature(Celsius::new(7.0)).unwrap();
        let (bytes, latch) = decode(&log.borrow());
        // néon éteint, (7 << 4) | 0
        assert_eq!(bytes, vec![0x00, 0x70]);
        assert_eq!(latch, vec![false, true]);
        assert_eq!(log.borrow().iter().filter(|e| **e == Ev::Clk(true)).count(), 16);
    }

    #[test]
    fn negative_temperature_12() {
        let (mut d, log) = make_display();
        log.borrow_mut().clear();
        d.show_temperature(Celsius::new(-12.0)).unwrap();
        let (bytes, _latch) = decode(&log.borrow());
        // NE-2 allumée, (2 << 4) | 1
        assert_eq!(bytes, vec![0x01, 0x21]);
    }

    #[test]
    fn temperature_is_rounded_to_nearest_integer() {
        let (mut d, log) = make_display();
        d.show_temperature(Celsius::new(6.6)).unwrap();
        assert_eq!(decode(&log.borrow()).0, vec![0x00, 0x70]);
        log.borrow_mut().clear();
        d.show_temperature(Celsius::new(-6.6)).unwrap();
        assert_eq!(decode(&log.borrow()).0, vec![0x01, 0x70]);
    }

    #[test]
    fn temperature_is_clamped_to_two_digits() {
        let (mut d, log) = make_display();
        d.show_temperature(Celsius::new(123.0)).unwrap();
        assert_eq!(decode(&log.borrow()).0, vec![0x00, 0x99]);
        log.borrow_mut().clear();
        d.show_temperature(Celsius::new(-123.0)).unwrap();
        assert_eq!(decode(&log.borrow()).0, vec![0x01, 0x99]);
    }

    #[test]
    fn nan_blanks_the_display() {
        let (mut d, log) = make_display();
        log.borrow_mut().clear();
        d.show_temperature(Celsius::new(f32::NAN)).unwrap();
        let (bytes, latch) = decode(&log.borrow());
        assert_eq!(bytes, vec![0x00, 0xFF]);
        assert_eq!(latch, vec![false, true]);
    }

    #[test]
    fn blank_sends_neon_off_and_both_digits_invalid() {
        let (mut d, log) = make_display();
        log.borrow_mut().clear();
        d.blank().unwrap();
        assert_eq!(decode(&log.borrow()).0, vec![0x00, 0xFF]);
    }

    #[test]
    fn bits_are_shifted_msb_first() {
        let (mut d, log) = make_display();
        log.borrow_mut().clear();
        // dizaine = 8 → nibble bas = 0b1000 → octet 0x08, bits MSB-first :
        // 0,0,0,0,1,0,0,0 (et non 0,0,0,1,0,0,0,0 qui serait LSB-first)
        d.show_digits(false, 8, 0).unwrap();
        let log = log.borrow();
        let mut bits = Vec::new();
        let mut last_data = false;
        for ev in log.iter() {
            match *ev {
                Ev::Data(b) => last_data = b,
                Ev::Clk(true) => bits.push(last_data),
                _ => {}
            }
        }
        assert_eq!(bits[8..16], [false, false, false, false, true, false, false, false]);
    }

    #[test]
    fn latch_pulses_low_before_and_high_after_the_16_bits() {
        let (mut d, log) = make_display();
        log.borrow_mut().clear();
        d.show_digits(true, 4, 2).unwrap();
        let log = log.borrow();
        let first_latch = log.iter().position(|e| matches!(e, Ev::Latch(_))).expect("latch ecrit");
        let last_latch = log.iter().rposition(|e| matches!(e, Ev::Latch(_))).expect("latch ecrit");
        assert_eq!(log[first_latch], Ev::Latch(false));
        assert_eq!(log[last_latch], Ev::Latch(true));
        // 16 fronts montants d'horloge strictement entre les deux
        let clocks_between = log[first_latch + 1..last_latch]
            .iter()
            .filter(|e| **e == Ev::Clk(true))
            .count();
        assert_eq!(clocks_between, 16);
    }
}
