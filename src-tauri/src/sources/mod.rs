//! Les « sources » de batterie.
//!
//! Une source sait lire la batterie d'une famille d'appareils :
//! le Bluetooth de Windows, puis plus tard les dongles d'une marque
//! (Logitech, Razer…). Chaque source implémente le trait [`BatterySource`].
//!
//! Pour ajouter une marque :
//! 1. crée un fichier `sources/ma_marque.rs` avec une struct qui implémente `BatterySource` ;
//! 2. déclare le module ci-dessous (`mod ma_marque;`) ;
//! 3. ajoute-la dans [`all_sources`].
//!
//! Le reste de l'appli (tray, infobulle, réglages) ne change pas.

use serde::Serialize;

pub mod bluetooth;
pub mod demo;
pub mod hyperx;
pub mod razer;

/// Un appareil dont on connaît la batterie.
///
/// `#[derive(Serialize)]` permet de l'envoyer tel quel au front React en JSON.
/// `rename_all = "camelCase"` transforme `is_connected` en `isConnected` côté JS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    /// Identifiant stable, utilisé pour masquer un appareil dans les réglages.
    /// Il est préfixé par le nom de la source (ex. `bluetooth:...`) pour éviter
    /// les collisions entre sources.
    pub id: String,
    /// Nom affiché (celui que Windows connaît, ex. « WH-1000XM4 »).
    pub name: String,
    /// Niveau de batterie entre 0 et 100.
    pub percent: u8,
    /// Nom de la source qui a trouvé l'appareil (ex. « bluetooth »).
    pub source: &'static str,
}

/// Ce qu'une source doit savoir faire.
///
/// `Send` est requis car les sources vivent dans le thread de polling,
/// pas dans le thread principal.
pub trait BatterySource: Send {
    /// Nom court de la source, sert de préfixe aux identifiants.
    fn name(&self) -> &'static str;

    /// Lit la batterie de tous les appareils connus de cette source.
    ///
    /// `&mut self` permet à une source de garder un état entre deux lectures
    /// (par exemple un handle HID ouvert). Une source qui échoue renvoie une
    /// liste vide plutôt que de faire planter l'appli : un appareil absent
    /// n'est pas une erreur.
    fn read(&mut self) -> Vec<Device>;
}

/// Toutes les sources actives, dans l'ordre où on les interroge.
/// En mode démo, seulement la source factice.
pub fn all_sources() -> Vec<Box<dyn BatterySource>> {
    // Mode démo : uniquement des appareils factices (voir `demo.rs`).
    if demo::is_enabled() {
        return vec![Box::new(demo::DemoSource::new())];
    }
    vec![
        Box::new(bluetooth::BluetoothSource::new()),
        // Sources de marque (dongles 2,4 GHz).
        Box::new(razer::RazerSource::new()),
        Box::new(hyperx::HyperXSource::new()),
    ]
}

/// Interroge toutes les sources et regroupe les résultats, triés par nom.
pub fn read_all(sources: &mut [Box<dyn BatterySource>]) -> Vec<Device> {
    let mut devices: Vec<Device> = sources.iter_mut().flat_map(|s| s.read()).collect();
    devices.sort_by_key(|d| d.name.to_lowercase());
    devices
}
