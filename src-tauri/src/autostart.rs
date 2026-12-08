//! Lancement au démarrage de Windows.
//!
//! Windows lance au démarrage de la session chaque programme listé dans la
//! clé de registre `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! (une valeur par appli : son nom, et la ligne de commande à exécuter).
//! Le Gestionnaire des tâches (onglet « Applications de démarrage ») peut
//! désactiver une entrée sans l'effacer : il le note dans la clé voisine
//! `...\Explorer\StartupApproved\Run`.
//!
//! On écrit ces clés nous-mêmes plutôt que via le plugin `autostart` de
//! Tauri : le plugin écrivait le chemin de l'exe **sans guillemets**.
//! Si le chemin contient un espace (`C:\Users\Jean Dupont\...`), Windows
//! coupe la commande au premier espace et ne trouve pas l'exe : l'appli ne
//! se lançait pas, alors que la case restait cochée.
//!
//! À chaque lancement, `repair` réécrit l'entrée si elle ne pointe plus
//! exactement vers l'exe en cours (ancienne entrée sans guillemets, appli
//! réinstallée ailleurs…).

/// Nom de la valeur dans la clé `Run` (le Gestionnaire des tâches affiche,
/// lui, la description de l'exe).
pub const ENTRY_NAME: &str = "Voltine";

/// Nom de l'entrée jusqu'à la 0.3.x, quand l'appli s'appelait BatteryStack.
/// `repair` la remplace par `ENTRY_NAME` au premier lancement de Voltine.
pub const LEGACY_ENTRY_NAME: &str = "BatteryStack";

/// Argument ajouté quand c'est Windows qui lance l'appli au démarrage.
pub const AUTOSTART_ARG: &str = "--autostart";

/// Ligne de commande écrite dans le registre : chemin entre guillemets
/// (indispensable s'il contient un espace), puis `--autostart`.
pub fn command_line(exe: &str) -> String {
    format!("\"{exe}\" {AUTOSTART_ARG}")
}

/// Lit la valeur que le Gestionnaire des tâches range dans
/// `StartupApproved\Run` : 12 octets, dont le premier vaut 2 (ou 6) quand
/// l'entrée est active et 3 (ou 7) quand elle est désactivée. Autrement
/// dit, un premier octet impair veut dire « désactivée ». Valeur absente
/// ou trop courte : Windows considère l'entrée comme active.
pub fn approved(bytes: &[u8]) -> bool {
    bytes.first().map_or(true, |first| first & 1 == 0)
}

/// Valeur « entrée active » pour `StartupApproved\Run` (12 octets : l'état,
/// puis la date de désactivation, nulle ici).
const APPROVED_ENABLED: [u8; 12] = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

#[cfg(windows)]
mod imp {
    use super::*;
    use windows_registry::{Type, CURRENT_USER};

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED_KEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    /// Erreur d'écriture dans le registre, affichée dans les réglages.
    fn registry_error(e: impl std::fmt::Display) -> String {
        let message = crate::i18n::tr(
            "impossible d'écrire dans le registre",
            "could not write to the registry",
        );
        format!("{message} : {e}")
    }

    fn current_command() -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(command_line(&exe.display().to_string()))
    }

    fn run_entry() -> Option<String> {
        CURRENT_USER
            .open(RUN_KEY)
            .and_then(|key| key.get_string(ENTRY_NAME))
            .ok()
    }

    pub fn is_enabled() -> bool {
        if run_entry().is_none() {
            return false;
        }
        CURRENT_USER
            .open(APPROVED_KEY)
            .and_then(|key| key.get_value(ENTRY_NAME))
            .map(|value| approved(&value))
            // Pas de clé ou pas de valeur : Windows lance l'entrée.
            .unwrap_or(true)
    }

    pub fn enable() -> Result<(), String> {
        let command = current_command()?;
        CURRENT_USER
            .create(RUN_KEY)
            .and_then(|key| key.set_string(ENTRY_NAME, &command))
            .map_err(registry_error)?;
        // Si l'entrée avait été désactivée dans le Gestionnaire des tâches,
        // cocher la case doit la réactiver, sinon Windows l'ignorerait.
        CURRENT_USER
            .create(APPROVED_KEY)
            .and_then(|key| key.set_bytes(ENTRY_NAME, Type::Bytes, &APPROVED_ENABLED))
            .map_err(registry_error)
    }

    pub fn disable() -> Result<(), String> {
        // `options().write()` : il faut le droit d'écriture pour effacer.
        if let Ok(key) = CURRENT_USER.options().write().open(RUN_KEY) {
            // Valeur déjà absente : rien à faire, ce n'est pas une erreur.
            if key.get_string(ENTRY_NAME).is_ok() {
                key.remove_value(ENTRY_NAME).map_err(registry_error)?;
            }
        }
        if let Ok(key) = CURRENT_USER.options().write().open(APPROVED_KEY) {
            let _ = key.remove_value(ENTRY_NAME);
        }
        Ok(())
    }

    /// Reprend l'entrée « BatteryStack » laissée par la 0.3.x : l'installateur
    /// de Voltine désinstalle l'ancienne version en gardant cette entrée,
    /// mais elle pointe vers l'ancien exe, supprimé. On écrit la nouvelle
    /// entrée (avec l'état coché/décoché du Gestionnaire des tâches) et on
    /// efface l'ancienne.
    fn migrate_legacy_entry() {
        let Ok(run) = CURRENT_USER.options().read().write().open(RUN_KEY) else {
            return;
        };
        if run.get_string(LEGACY_ENTRY_NAME).is_err() {
            return;
        }
        if run_entry().is_none() {
            if let Ok(command) = current_command() {
                let _ = run.set_string(ENTRY_NAME, &command);
            }
        }
        let _ = run.remove_value(LEGACY_ENTRY_NAME);
        if let Ok(approved_key) = CURRENT_USER.options().read().write().open(APPROVED_KEY) {
            if let Ok(value) = approved_key.get_value(LEGACY_ENTRY_NAME) {
                let _ = approved_key.set_bytes(ENTRY_NAME, Type::Bytes, &value);
                let _ = approved_key.remove_value(LEGACY_ENTRY_NAME);
            }
        }
    }

    pub fn repair() {
        migrate_legacy_entry();
        let (Some(entry), Ok(command)) = (run_entry(), current_command()) else {
            return;
        };
        if entry != command {
            if let Ok(key) = CURRENT_USER.create(RUN_KEY) {
                let _ = key.set_string(ENTRY_NAME, &command);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_enabled() -> bool {
        false
    }
    pub fn enable() -> Result<(), String> {
        Err(crate::i18n::tr(
            "le lancement au démarrage n'existe que sous Windows",
            "launch at startup only exists on Windows",
        )
        .into())
    }
    pub fn disable() -> Result<(), String> {
        Ok(())
    }
    pub fn repair() {}
}

pub use imp::{disable, enable, is_enabled, repair};

/// `true` si l'appli a été lancée par Windows au démarrage de la session.
pub fn launched_at_startup<S: AsRef<str>>(args: &[S]) -> bool {
    args.iter().any(|arg| arg.as_ref() == AUTOSTART_ARG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_chemin_est_entre_guillemets() {
        assert_eq!(
            command_line(r"C:\Users\Jean Dupont\AppData\Local\Voltine\voltine.exe"),
            r#""C:\Users\Jean Dupont\AppData\Local\Voltine\voltine.exe" --autostart"#
        );
    }

    #[test]
    fn etat_du_gestionnaire_des_taches() {
        assert!(approved(&APPROVED_ENABLED));
        assert!(approved(&[6, 0, 0, 0]));
        assert!(!approved(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]));
        assert!(!approved(&[7]));
        // Pas de valeur : Windows lance l'entrée.
        assert!(approved(&[]));
    }

    #[test]
    fn reconnait_le_lancement_par_windows() {
        assert!(launched_at_startup(&["exe", "--autostart"]));
        assert!(!launched_at_startup(&["exe"]));
    }
}
