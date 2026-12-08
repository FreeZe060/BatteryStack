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

use serde::{Deserialize, Serialize};

pub mod asus;
pub mod bluetooth;
pub mod corsair;
pub mod demo;
pub mod glorious;
pub mod hyperx;
pub mod logitech;
pub mod playstation;
pub mod razer;
pub mod steelseries;
pub mod turtle_beach;
pub mod xbox;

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
    /// Type d'appareil, pour choisir le pictogramme de l'icône.
    pub kind: DeviceKind,
    /// L'appareil est-il en charge ? `None` quand la source ne sait pas le
    /// dire (le Bluetooth de Windows, par exemple). `Option` est l'équivalent
    /// Rust d'une valeur qui peut être `null` : le compilateur oblige à
    /// traiter les deux cas. Côté JS, `None` arrive en `null`.
    pub charging: Option<bool>,
}

impl Device {
    /// Vrai seulement si la source affirme que l'appareil charge.
    pub fn is_charging(&self) -> bool {
        self.charging == Some(true)
    }
}

/// Type d'appareil. Côté JS, il arrive en texte : `"headset"`, `"mouse"`…
/// `Deserialize` : il est aussi relu depuis `known-devices.json` (voir `known.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceKind {
    Headset,
    Mouse,
    Keyboard,
    Controller,
    /// Type inconnu : l'icône montre une batterie générique.
    Other,
}

impl DeviceKind {
    /// Devine le type d'après le nom, pour les sources qui ne le connaissent
    /// pas (le Bluetooth ne donne que le nom). Les sources de marque, elles,
    /// connaissent le type exact de chaque modèle.
    pub fn guess_from_name(name: &str) -> Self {
        let name = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if has(&[
            "headset",
            "headphone",
            "casque",
            "earbud",
            "buds",
            "airpods",
            "wh-",
            "wf-",
        ]) {
            DeviceKind::Headset
        } else if has(&[
            "controller",
            "manette",
            "gamepad",
            "xbox",
            "dualsense",
            "dualshock",
            "joy-con",
        ]) {
            DeviceKind::Controller
        } else if has(&["keyboard", "clavier", "keys"]) {
            DeviceKind::Keyboard
        } else if has(&["mouse", "souris", "mx master", "mx anywhere"]) {
            DeviceKind::Mouse
        } else {
            DeviceKind::Other
        }
    }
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
        Box::new(xbox::XboxSource::new()),
        Box::new(bluetooth::BluetoothSource::new()),
        Box::new(corsair::CorsairSource::new()),
        Box::new(turtle_beach::TurtleBeachSource::new()),
        // Sources de marque (dongles 2,4 GHz).
        Box::new(playstation::PlayStationSource::new()),
        Box::new(razer::RazerSource::new()),
        Box::new(asus::AsusSource::new()),
        Box::new(steelseries::SteelSeriesSource::new()),
        Box::new(hyperx::HyperXSource::new()),
        Box::new(logitech::LogitechSource::new()),
        Box::new(glorious::GloriousSource::new()),
    ]
}

/// Interroge toutes les sources et regroupe les résultats, triés par nom.
pub fn read_all(sources: &mut [Box<dyn BatterySource>]) -> Vec<Device> {
    read_all_timed(sources).0
}

/// Comme [`read_all`], avec en plus la durée de lecture de chaque source :
/// c'est le temps de réponse de ses appareils pour l'écran « Diagnostic »
/// (voir `diagnostic/link.rs`). Mesurer ne coûte rien de plus.
pub fn read_all_timed(
    sources: &mut [Box<dyn BatterySource>],
) -> (Vec<Device>, Vec<crate::diagnostic::link::SourceRead>) {
    let mut devices: Vec<Device> = Vec::new();
    let mut reads = Vec::with_capacity(sources.len());
    for source in sources.iter_mut() {
        let started = std::time::Instant::now();
        let found = source.read();
        reads.push(crate::diagnostic::link::SourceRead {
            source: source.name(),
            elapsed_ms: started.elapsed().as_millis().min(u32::MAX as u128) as u32,
            ids: found.iter().map(|d| d.id.clone()).collect(),
        });
        devices.extend(found);
    }
    devices.sort_by_key(|d| d.name.to_lowercase());
    (devices, reads)
}

#[cfg(test)]
mod tests {
    use super::DeviceKind;

    #[test]
    fn devine_le_type_d_apres_le_nom() {
        assert_eq!(
            DeviceKind::guess_from_name("WH-1000XM4"),
            DeviceKind::Headset
        );
        assert_eq!(
            DeviceKind::guess_from_name("Xbox Wireless Controller"),
            DeviceKind::Controller
        );
        assert_eq!(
            DeviceKind::guess_from_name("MX Master 3S"),
            DeviceKind::Mouse
        );
        assert_eq!(
            DeviceKind::guess_from_name("Clavier K380"),
            DeviceKind::Keyboard
        );
        assert_eq!(
            DeviceKind::guess_from_name("Pixel Watch"),
            DeviceKind::Other
        );
    }
}
