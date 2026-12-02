//! Décide quand prévenir l'utilisateur qu'une batterie est faible.
//!
//! Règle : on notifie une seule fois quand un appareil passe sous le seuil.
//! On ne re-notifie qu'après qu'il soit remonté nettement au-dessus
//! (seuil + `HYSTERESIS`), par exemple après une recharge. Sans cette marge,
//! une batterie qui oscille entre 20 % et 21 % déclencherait une notification
//! à chaque lecture.
//!
//! Ce module ne touche ni à Windows ni à Tauri : c'est de la logique pure,
//! facile à tester (voir les tests en bas du fichier).

use crate::sources::Device;
use std::collections::HashSet;

/// Écart au-dessus du seuil avant de pouvoir re-notifier un appareil.
pub const HYSTERESIS: u8 = 5;

#[derive(Debug, Default)]
pub struct LowBatteryAlerts {
    /// Identifiants des appareils déjà signalés comme faibles.
    alerted: HashSet<String>,
}

impl LowBatteryAlerts {
    /// Renvoie les appareils qui viennent de passer sous le seuil
    /// (ceux pour lesquels il faut envoyer une notification maintenant).
    ///
    /// La durée de vie `'a` dit au compilateur que les références renvoyées
    /// pointent dans `devices` : pas de copie, et Rust vérifie qu'on ne les
    /// utilise pas après que `devices` a disparu.
    ///
    /// `threshold_of` donne le seuil de chaque appareil (chacun peut avoir le
    /// sien). `impl Fn(&Device) -> u8` accepte n'importe quelle fonction ou
    /// fermeture de cette forme, comme un callback en JS.
    pub fn check<'a>(
        &mut self,
        devices: &'a [Device],
        threshold_of: impl Fn(&Device) -> u8,
    ) -> Vec<&'a Device> {
        let mut newly_low = Vec::new();
        for device in devices {
            let threshold = threshold_of(device);
            if device.percent <= threshold {
                // `insert` renvoie `false` si l'appareil était déjà signalé.
                if self.alerted.insert(device.id.clone()) {
                    newly_low.push(device);
                }
            } else if device.percent > threshold.saturating_add(HYSTERESIS) {
                self.alerted.remove(&device.id);
            }
        }
        newly_low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(percent: u8) -> Device {
        Device {
            id: "casque".into(),
            name: "Casque".into(),
            percent,
            source: "test",
            kind: crate::sources::DeviceKind::Other,
        }
    }

    fn alerts_for(alerts: &mut LowBatteryAlerts, percent: u8) -> usize {
        alerts.check(&[device(percent)], |_| 20).len()
    }

    #[test]
    fn chaque_appareil_a_son_propre_seuil() {
        let mut alerts = LowBatteryAlerts::default();
        let mouse = Device {
            id: "souris".into(),
            ..device(25)
        };
        let headset = device(25);
        // Souris à 15 %, casque à 30 % : à 25 %, seul le casque est faible.
        let threshold = |d: &Device| if d.id == "souris" { 15 } else { 30 };
        let devices = [mouse, headset];
        let low = alerts.check(&devices, threshold);
        assert_eq!(low.len(), 1);
        assert_eq!(low[0].id, "casque");
    }

    #[test]
    fn notifie_une_seule_fois_sous_le_seuil() {
        let mut alerts = LowBatteryAlerts::default();
        assert_eq!(alerts_for(&mut alerts, 19), 1);
        assert_eq!(alerts_for(&mut alerts, 18), 0);
        assert_eq!(alerts_for(&mut alerts, 17), 0);
    }

    #[test]
    fn ne_renotifie_pas_si_la_batterie_oscille_autour_du_seuil() {
        let mut alerts = LowBatteryAlerts::default();
        assert_eq!(alerts_for(&mut alerts, 20), 1);
        assert_eq!(alerts_for(&mut alerts, 22), 0);
        assert_eq!(alerts_for(&mut alerts, 20), 0);
    }

    #[test]
    fn renotifie_apres_une_recharge() {
        let mut alerts = LowBatteryAlerts::default();
        assert_eq!(alerts_for(&mut alerts, 15), 1);
        assert_eq!(alerts_for(&mut alerts, 80), 0);
        assert_eq!(alerts_for(&mut alerts, 15), 1);
    }
}
