//! Mode jeu : pas de notification quand une appli est en plein écran.
//!
//! Windows sait déjà si l'utilisateur est « occupé » : jeu en plein écran
//! (Direct3D), vidéo ou présentation. C'est ce qu'il utilise lui-même pour
//! retenir ses notifications. On lui pose la même question avec
//! `SHQueryUserNotificationState`, un simple appel de fonction : aucun
//! processus, aucune surveillance en tâche de fond.
//!
//! Les notifications retenues ne sont pas perdues : elles attendent dans une
//! file, et partent à la sortie du plein écran. S'il y en a plusieurs, elles
//! sont regroupées en une seule (« Pendant ta partie »), pour ne pas
//! accueillir le joueur avec une rafale de bulles.
//!
//! La file est de la logique pure, testée en bas du fichier.

/// Une notification en attente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    /// Sert à ne garder que la dernière notification d'un même sujet
    /// (ex. `low:razer:naga-v3-pro`).
    pub key: String,
    pub title: String,
    pub body: String,
    /// La ligne qui la représente dans un résumé, ex. « Casque : batterie
    /// faible (14 %) ».
    pub line: String,
}

/// Au-delà, les plus anciennes sont oubliées (une très longue partie).
const MAX_PENDING: usize = 8;

#[derive(Debug, Default)]
pub struct PendingQueue {
    items: Vec<Pending>,
}

impl PendingQueue {
    /// Met une notification de côté. Une notification sur le même sujet
    /// remplace la précédente : seule la plus récente compte.
    pub fn push(&mut self, item: Pending) {
        self.items.retain(|p| p.key != item.key);
        self.items.push(item);
        if self.items.len() > MAX_PENDING {
            self.items.remove(0);
        }
    }

    /// Vide la file et renvoie ce qu'il faut afficher : la notification
    /// telle quelle s'il n'y en a qu'une, sinon un résumé.
    pub fn flush(&mut self) -> Option<(String, String)> {
        // `std::mem::take` vide `self.items` et nous rend son contenu :
        // on devient propriétaire de la liste sans la copier.
        let items = std::mem::take(&mut self.items);
        match items.as_slice() {
            [] => None,
            [single] => Some((single.title.clone(), single.body.clone())),
            many => Some((
                crate::i18n::tr("Pendant ta partie", "While you were playing").to_string(),
                many.iter()
                    .map(|p| p.line.clone())
                    .collect::<Vec<_>>()
                    .join("\n"),
            )),
        }
    }
}

/// Une appli est-elle en plein écran (jeu, vidéo, présentation) ?
#[cfg(windows)]
pub fn user_is_busy() -> bool {
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    // SAFETY : la fonction ne prend aucun pointeur et renvoie une simple
    // valeur ; `unsafe` est exigé pour tout appel à l'API Windows.
    unsafe {
        matches!(
            SHQueryUserNotificationState(),
            Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
        )
    }
}

/// Hors Windows (tests sous Linux), personne n'est jamais « occupé ».
#[cfg(not(windows))]
pub fn user_is_busy() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, title: &str, body: &str) -> Pending {
        Pending {
            key: key.into(),
            title: title.into(),
            body: body.into(),
            line: format!("{title} | {body}"),
        }
    }

    #[test]
    fn une_seule_notification_part_telle_quelle() {
        let mut q = PendingQueue::default();
        q.push(item("low:casque", "Batterie faible", "Casque : 14 %"));
        assert_eq!(
            q.flush(),
            Some(("Batterie faible".into(), "Casque : 14 %".into()))
        );
        assert!(q.items.is_empty());
        assert_eq!(q.flush(), None);
    }

    #[test]
    fn plusieurs_notifications_sont_regroupees() {
        let mut q = PendingQueue::default();
        q.push(item("low:casque", "Batterie faible", "Casque : 14 %"));
        q.push(item("full:souris", "Charge terminée", "Souris chargée"));
        let (title, body) = q.flush().unwrap();
        assert_eq!(title, "Pendant ta partie");
        assert_eq!(
            body,
            "Batterie faible | Casque : 14 %\nCharge terminée | Souris chargée"
        );
    }

    #[test]
    fn le_meme_sujet_garde_seulement_le_plus_recent() {
        let mut q = PendingQueue::default();
        q.push(item("low:casque", "Batterie faible", "Casque : 14 %"));
        q.push(item("low:casque", "Batterie faible", "Casque : 9 %"));
        assert_eq!(
            q.flush(),
            Some(("Batterie faible".into(), "Casque : 9 %".into()))
        );
    }

    #[test]
    fn la_file_est_bornee() {
        let mut q = PendingQueue::default();
        for i in 0..20 {
            q.push(item(&format!("k{i}"), "t", "b"));
        }
        assert_eq!(q.items.len(), MAX_PENDING);
        assert_eq!(q.items[0].key, "k12");
    }
}
