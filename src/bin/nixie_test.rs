//! Sanity check de bring-up : défilement de -40 à +40 sur les tubes Nixie,
//! 1 s par valeur, en boucle — pour vérifier le câblage des trois fils
//! (DATA/CLOCK/LATCH) et l'ordre des deux 74HC595 en cascade, indépendamment
//! du reste du firmware.
//!
//! Broches tirées directement de `config::wiring` (`PIN_NIXIE_DATA`,
//! `PIN_NIXIE_CLK`, `PIN_NIXIE_LATCH`), configurées par
//! `board::configure_output_pin` — simples GPIO, pas de force de commande
//! relevée (entrées CMOS du 74HC595, comme CS/DC/RESET de l'écran).
//!
//! RP2040 uniquement pour l'instant, même limite que `relay_test`.
//! Derrière la feature `bin-nixie-test` (désactivée par défaut) pour ne pas
//! être construit par les jobs CI `cargo check` sur les autres cibles :
//!
//! ```text
//! cargo run --target thumbv6m-none-eabi --features bin-nixie-test \
//!     --bin nixie_test
//! ```
#![no_std]
#![no_main]

use defmt_rtt as _;
use panic_probe as _;

use embedded_hal::delay::DelayNs;
use rp2040_hal as hal;

use cloud_chamber_firmware::board;
use cloud_chamber_firmware::cloud_chamber_hal::units::Celsius;
use cloud_chamber_firmware::config::wiring::{PIN_NIXIE_CLK, PIN_NIXIE_DATA, PIN_NIXIE_LATCH};
use cloud_chamber_firmware::drivers::nixie::NixieDisplay;

#[hal::entry]
fn main() -> ! {
    let mut board = board::init();

    let mut nixie = NixieDisplay::new(
        board::configure_output_pin(PIN_NIXIE_DATA),
        board::configure_output_pin(PIN_NIXIE_CLK),
        board::configure_output_pin(PIN_NIXIE_LATCH),
    );
    let _ = nixie.blank();

    defmt::info!(
        "nixie_test demarre — DATA=GP{} CLK=GP{} LATCH=GP{}, defilement -40..+40 a 1 s/valeur",
        PIN_NIXIE_DATA,
        PIN_NIXIE_CLK,
        PIN_NIXIE_LATCH
    );

    loop {
        for t in -40..=40i16 {
            let _ = nixie.show_temperature(Celsius::new(t as f32));
            defmt::info!("nixie = {} C", t);
            board.timer.delay_ms(1_000);
        }
    }
}
