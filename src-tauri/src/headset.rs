//! Réglages du casque depuis la pop-up de survol : retour de voix,
//! extinction automatique, annonces vocales.
//!
//! Le casque HyperX accepte ces réglages mais ne sait pas les relire. On
//! retient donc la dernière valeur envoyée dans les réglages de l'appli
//! (`Settings::headset`), et on n'écrit au casque que ce qui a changé.

use crate::sources::hyperx::protocol::{Setting, SIDETONE_MAX};
use serde::{Deserialize, Serialize};

/// Ce que l'utilisateur a choisi pour son casque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HeadsetPrefs {
    /// S'entendre dans le casque quand on parle.
    pub sidetone: bool,
    /// Volume du retour de voix, en pourcentage (0 à 100).
    pub sidetone_level: u8,
    /// Extinction automatique après N minutes sans son (0 : jamais).
    pub auto_off_minutes: u8,
    /// Annonces vocales du casque.
    pub voice_prompts: bool,
}

impl Default for HeadsetPrefs {
    /// Réglages d'usine du Cloud Alpha Wireless : retour de voix coupé,
    /// extinction après 20 min, annonces actives.
    fn default() -> Self {
        HeadsetPrefs {
            sidetone: false,
            sidetone_level: 50,
            auto_off_minutes: 20,
            voice_prompts: true,
        }
    }
}

impl HeadsetPrefs {
    pub fn sanitized(mut self) -> Self {
        self.sidetone_level = self.sidetone_level.min(100);
        self
    }
}

/// Ce qu'il faut écrire au casque pour passer de `old` à `new`.
pub fn changes(old: &HeadsetPrefs, new: &HeadsetPrefs) -> Vec<Setting> {
    let mut out = Vec::new();
    if new.sidetone != old.sidetone {
        out.push(Setting::Sidetone(new.sidetone));
    }
    // Le volume n'a de sens que retour allumé ; on le renvoie quand on
    // rallume, pour que le casque reprenne le volume affiché.
    if new.sidetone && (new.sidetone_level != old.sidetone_level || !old.sidetone) {
        out.push(Setting::SidetoneLevel(level_to_device(new.sidetone_level)));
    }
    if new.auto_off_minutes != old.auto_off_minutes {
        out.push(Setting::AutoOff(new.auto_off_minutes));
    }
    if new.voice_prompts != old.voice_prompts {
        out.push(Setting::VoicePrompts(new.voice_prompts));
    }
    out
}

/// 0-100 % → 0-128, l'échelle du casque.
fn level_to_device(percent: u8) -> u8 {
    ((percent.min(100) as u32 * SIDETONE_MAX as u32 + 50) / 100) as u8
}

/// Écrit les changements sur le casque.
pub fn write(settings: &[Setting]) -> Result<(), String> {
    if settings.is_empty() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        crate::sources::hyperx::hid::write_settings(settings)
    }
    #[cfg(not(windows))]
    {
        Err("Windows uniquement".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rien_a_ecrire_si_rien_ne_change() {
        let p = HeadsetPrefs::default();
        assert!(changes(&p, &p).is_empty());
    }

    #[test]
    fn allumer_le_retour_envoie_aussi_le_volume() {
        let old = HeadsetPrefs::default();
        let new = HeadsetPrefs {
            sidetone: true,
            ..old
        };
        assert_eq!(
            changes(&old, &new),
            vec![Setting::Sidetone(true), Setting::SidetoneLevel(64)]
        );
    }

    #[test]
    fn le_volume_seul_ne_part_pas_si_le_retour_est_coupe() {
        let old = HeadsetPrefs::default();
        let new = HeadsetPrefs {
            sidetone_level: 80,
            ..old
        };
        assert!(changes(&old, &new).is_empty());
    }

    #[test]
    fn extinction_et_annonces() {
        let old = HeadsetPrefs::default();
        let new = HeadsetPrefs {
            auto_off_minutes: 0,
            voice_prompts: false,
            ..old
        };
        assert_eq!(
            changes(&old, &new),
            vec![Setting::AutoOff(0), Setting::VoicePrompts(false)]
        );
    }

    #[test]
    fn echelle_du_volume() {
        assert_eq!(level_to_device(0), 0);
        assert_eq!(level_to_device(100), 128);
        assert_eq!(level_to_device(250), 128);
    }
}
