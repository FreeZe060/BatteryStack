//! Outil de diagnostic : liste les appareils Bluetooth avec batterie,
//! connectés ou non, sans lancer l'appli.
//!
//! Lancement (dans `src-tauri/`) :
//!     cargo run --example scan
//!
//! Utile pour vérifier ce que Windows remonte pour tes appareils.

use battery_stack_lib::sources::bluetooth::BluetoothSource;

fn main() {
    let devices = BluetoothSource::new().scan();
    if devices.is_empty() {
        println!("Aucun appareil Bluetooth avec batterie trouvé.");
        println!("Vérifie que l'appareil est connecté et que sa batterie apparaît");
        println!("dans Paramètres > Bluetooth et appareils.");
        return;
    }
    for d in devices {
        println!(
            "{:>3} %  {:<12}  {}\n        id : {}",
            d.device.percent,
            if d.connected {
                "connecté"
            } else {
                "déconnecté"
            },
            d.device.name,
            d.device.id
        );
    }
}
