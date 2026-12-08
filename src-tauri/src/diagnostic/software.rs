//! Conflits de logiciels : Synapse, G HUB, iCUE… qui empêchent de lire la
//! batterie.
//!
//! Les logiciels des marques parlent au même dongle que BatteryStack. La
//! plupart cohabitent, mais certains gardent l'appareil pour eux (iCUE) ou
//! lui posent des questions en même temps, si bien que le dongle répond
//! « occupé » ou mélange les réponses (Synapse). Le signe qui ne trompe pas :
//! le dongle d'une marque est branché, aucune batterie n'en sort, et le
//! logiciel de cette marque tourne.
//!
//! On liste les processus en cours (noms des .exe seulement, rien d'autre)
//! et les dongles branchés que BatteryStack sait lire. Tout est pur ici
//! sauf [`processes`], compilé sous Windows.

use serde::Serialize;

/// Un logiciel de marque connu.
#[derive(Debug, Clone, Copy)]
pub struct App {
    /// Clé stable, utilisée par le front pour les textes propres à l'appli.
    pub key: &'static str,
    pub name: &'static str,
    /// Source de BatteryStack qui lit les appareils de cette marque.
    pub source: &'static str,
    /// Identifiants fabricant USB de la marque.
    pub vids: &'static [u16],
    /// Morceaux de nom d'exécutable (en minuscules) qui trahissent l'appli.
    pub exes: &'static [&'static str],
}

/// Les logiciels connus. Les noms d'exécutables viennent des installations
/// actuelles (Synapse 4 tourne dans `RazerAppEngine.exe`, Synapse 3 dans
/// `Razer Synapse 3.exe` et ses services).
pub const APPS: &[App] = &[
    App {
        key: "synapse",
        name: "Razer Synapse",
        source: "razer",
        vids: &[0x1532],
        exes: &[
            "razerappengine",
            "razer synapse",
            "razercentralservice",
            "rzsdkservice",
        ],
    },
    App {
        key: "ghub",
        name: "Logitech G HUB",
        source: "logitech",
        vids: &[0x046d],
        exes: &["lghub"],
    },
    App {
        key: "optionsPlus",
        name: "Logi Options+",
        source: "logitech",
        vids: &[0x046d],
        exes: &["logioptionsplus"],
    },
    App {
        key: "icue",
        name: "Corsair iCUE",
        source: "corsair",
        vids: &[0x1b1c],
        exes: &["icue", "corsair.service"],
    },
    App {
        key: "gg",
        name: "SteelSeries GG",
        source: "steelseries",
        vids: &[0x1038],
        exes: &["steelseriesgg", "steelseriesengine"],
    },
    App {
        key: "ngenuity",
        name: "HyperX NGENUITY",
        source: "hyperx",
        vids: &[0x03f0, 0x0951],
        exes: &["ngenuity"],
    },
    App {
        key: "armoury",
        name: "Armoury Crate",
        source: "asus",
        vids: &[0x0b05],
        exes: &["armourycrate"],
    },
    App {
        key: "gloriousCore",
        name: "Glorious CORE",
        source: "glorious",
        vids: &[0x258a],
        exes: &["glorious core", "gloriouscore"],
    },
    App {
        key: "swarm",
        name: "Turtle Beach Swarm",
        source: "turtle-beach",
        vids: &[0x1e7d, 0x10f5],
        exes: &["turtle beach swarm", "swarm ii"],
    },
];

/// Un dongle (ou appareil filaire) branché qu'une source de BatteryStack
/// sait lire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugged {
    pub vid: u16,
    pub pid: u16,
    pub name: String,
}

/// Les appareils branchés que BatteryStack sait lire, un par identifiant
/// produit, d'après la liste HID de Windows (`contribute::hid::entries`).
/// Le Bluetooth n'est pas concerné : ses batteries passent par Windows.
pub fn plugged(entries: &[crate::contribute::HidEntry]) -> Vec<Plugged> {
    use crate::contribute::{is_supported, Bus};
    let mut found: Vec<Plugged> = Vec::new();
    for e in entries {
        if e.bus == Bus::Bluetooth
            || found.iter().any(|p| p.vid == e.vid && p.pid == e.pid)
            || !is_supported(e.vid, e.pid, e.product.as_deref(), &[e.collection])
        {
            continue;
        }
        found.push(Plugged {
            vid: e.vid,
            pid: e.pid,
            name: e
                .product
                .clone()
                .unwrap_or_else(|| format!("{:04x}:{:04x}", e.vid, e.pid)),
        });
    }
    found
}

/// Ce que fait un logiciel en cours d'exécution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// Un appareil de la marque est branché mais aucune batterie n'en sort :
    /// le logiciel bloque sans doute la lecture (ou l'appareil est éteint).
    Blocking,
    /// La batterie est lue malgré le logiciel.
    Coexisting,
    /// Aucun appareil de la marque n'est branché : sans effet.
    NoDevice,
}

/// Un logiciel de marque qui tourne, tel que l'écran l'affiche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoftwareView {
    pub key: &'static str,
    pub name: &'static str,
    pub status: Status,
    /// Noms des appareils de la marque branchés.
    pub devices: Vec<String>,
}

/// Le logiciel tourne-t-il ? `exes` : noms des processus en cours.
fn is_running(app: &App, exes: &[String]) -> bool {
    exes.iter().any(|exe| {
        let exe = exe.to_lowercase();
        app.exes.iter().any(|part| exe.contains(part))
    })
}

/// Les logiciels de marque en cours d'exécution et leur effet.
/// `read_sources` : sources qui ont rendu au moins une batterie.
pub fn detect(exes: &[String], plugged: &[Plugged], read_sources: &[&str]) -> Vec<SoftwareView> {
    let mut views: Vec<SoftwareView> = APPS
        .iter()
        .filter(|app| is_running(app, exes))
        .map(|app| {
            let mut devices: Vec<String> = plugged
                .iter()
                .filter(|p| app.vids.contains(&p.vid))
                .map(|p| p.name.clone())
                .collect();
            devices.dedup();
            let status = if read_sources.contains(&app.source) {
                Status::Coexisting
            } else if devices.is_empty() {
                Status::NoDevice
            } else {
                Status::Blocking
            };
            SoftwareView {
                key: app.key,
                name: app.name,
                status,
                devices,
            }
        })
        .collect();
    // Ceux qui bloquent d'abord.
    views.sort_by_key(|v| v.status != Status::Blocking);
    views
}

/// Noms des exécutables en cours (`Synapse.exe`…), sans chemin ni
/// argument. Une liste vide si Windows refuse la capture.
#[cfg(windows)]
pub fn processes() -> Vec<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut names = Vec::new();
    // SAFETY : `entry` est initialisée avec sa taille, comme l'exige l'API,
    // et la capture est fermée sur tous les chemins.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return names;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snapshot, &mut entry).is_ok();
        while ok {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            names.push(String::from_utf16_lossy(&entry.szExeFile[..len]));
            ok = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    names
}

#[cfg(not(windows))]
pub fn processes() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exes(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    fn naga() -> Plugged {
        Plugged {
            vid: 0x1532,
            pid: 0x00e8,
            name: "Razer Naga V3 Pro".into(),
        }
    }

    #[test]
    fn synapse_qui_bloque() {
        let found = detect(
            &exes(&["explorer.exe", "RazerAppEngine.exe"]),
            &[naga()],
            &[],
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].key, "synapse");
        assert_eq!(found[0].status, Status::Blocking);
        assert_eq!(found[0].devices, vec!["Razer Naga V3 Pro".to_string()]);
    }

    #[test]
    fn synapse_qui_cohabite() {
        let found = detect(&exes(&["RazerAppEngine.exe"]), &[naga()], &["razer"]);
        assert_eq!(found[0].status, Status::Coexisting);
    }

    #[test]
    fn logiciel_sans_appareil() {
        let found = detect(&exes(&["lghub_agent.exe", "lghub.exe"]), &[naga()], &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].key, "ghub");
        assert_eq!(found[0].status, Status::NoDevice);
        assert!(found[0].devices.is_empty());
    }

    #[test]
    fn rien_ne_tourne() {
        assert!(detect(&exes(&["explorer.exe", "steam.exe"]), &[naga()], &[]).is_empty());
    }

    #[test]
    fn noms_d_executables_sans_tenir_compte_de_la_casse() {
        let all = exes(&[
            "Razer Synapse 3.exe",
            "iCUE.exe",
            "SteelSeriesGG.exe",
            "NGenuity2.exe",
            "ArmouryCrate.exe",
            "Glorious Core.exe",
            "LogiOptionsPlus_Agent.exe",
        ]);
        let keys: Vec<&str> = detect(&all, &[], &[]).iter().map(|v| v.key).collect();
        for key in [
            "synapse",
            "icue",
            "gg",
            "ngenuity",
            "armoury",
            "gloriousCore",
            "optionsPlus",
        ] {
            assert!(keys.contains(&key), "{key} manquant");
        }
    }

    #[test]
    fn ceux_qui_bloquent_passent_devant() {
        let void = Plugged {
            vid: 0x1b1c,
            pid: 0x0a14,
            name: "Corsair Void".into(),
        };
        let found = detect(
            &exes(&["RazerAppEngine.exe", "iCUE.exe"]),
            &[naga(), void],
            &["razer"],
        );
        assert_eq!(found[0].key, "icue");
        assert_eq!(found[0].status, Status::Blocking);
        assert_eq!(found[1].status, Status::Coexisting);
    }

    #[test]
    fn chaque_logiciel_vise_une_source_existante() {
        let sources = [
            "razer",
            "logitech",
            "corsair",
            "steelseries",
            "hyperx",
            "asus",
            "glorious",
            "turtle-beach",
        ];
        for app in APPS {
            assert!(sources.contains(&app.source), "{}", app.key);
        }
    }
}
