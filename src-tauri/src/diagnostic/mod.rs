//! Écran « Diagnostic » : pourquoi un appareil décroche ou n'est pas lu.
//!
//! - `link.rs` : qualité de connexion (décrochages, temps de réponse) ;
//! - `wifi.rs` : bande du Wi-Fi, qui partage les 2,4 GHz des dongles ;
//! - `software.rs` : logiciels des marques qui bloquent la lecture ;
//! - `placement.rs` : dongle sur un hub chargé, en façade, près d'un disque.
//!
//! Ce fichier assemble le tout et en tire des conseils. La logique est pure
//! (testée sur Linux) ; seuls `wifi::current` et [`user_active`] parlent à
//! Windows.

pub mod link;
pub mod placement;
pub mod software;
pub mod wifi;

use crate::known::KnownDeviceView;
use crate::sources::DeviceKind;
use link::{LinkView, Quality};
use placement::{Issue, PlacementView};
use serde::Serialize;
use software::{SoftwareView, Status};
use wifi::{Band, Wifi};

/// Un appareil suivi, avec son nom pour l'affichage.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkEntry {
    #[serde(flatten)]
    pub link: LinkView,
    pub name: String,
    pub kind: DeviceKind,
}

/// Un conseil. `devices` : identifiants des appareils concernés.
/// Le texte est écrit côté front (`src/i18n.ts`), dans les deux langues.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Advice {
    /// Le logiciel d'une marque tourne, son dongle est branché et aucune
    /// batterie n'en sort : le quitter pour vérifier. `app` : clé de
    /// `software::APPS`.
    Software {
        app: String,
        name: String,
        devices: Vec<String>,
    },
    /// Un dongle mal placé (voir `placement.rs`).
    Placement { dongle: String, issue: Issue },
    /// Décrochages ou lenteur, et le PC est en Wi-Fi 2,4 GHz : même bande
    /// que les dongles. Rapprocher le dongle, ou passer le Wi-Fi en 5 GHz.
    Wifi24 { channel: u32, devices: Vec<String> },
    /// Décrochages ou lenteur sans Wi-Fi 2,4 GHz en cause : distance ou
    /// obstacle entre le dongle et l'appareil.
    Closer {
        devices: Vec<String>,
        slow_only: bool,
    },
    /// Tout va bien, mais le Wi-Fi est en 2,4 GHz : à garder en tête.
    Wifi24Calm { channel: u32 },
    /// Rien à signaler.
    Stable,
    /// Pas encore assez de lectures.
    Learning,
}

/// Tout ce que l'écran affiche. Envoyé tel quel au front (`camelCase`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    /// Début des mesures (secondes Unix) : le lancement de l'appli.
    pub since: Option<u64>,
    pub interval_secs: u64,
    pub links: Vec<LinkEntry>,
    /// `None` : pas de Wi-Fi connecté (câble Ethernet) ou bande inconnue.
    pub wifi: Option<Wifi>,
    /// Verdict global : le pire des appareils connectés.
    pub overall: Quality,
    /// Logiciels des marques en cours d'exécution.
    pub software: Vec<SoftwareView>,
    /// Emplacement de chaque dongle lisible branché.
    pub placement: Vec<PlacementView>,
    pub advice: Vec<Advice>,
}

/// Assemble le diagnostic. `known` donne le nom et le type de chaque appareil.
pub fn build(
    views: Vec<LinkView>,
    known: &[KnownDeviceView],
    wifi: Option<Wifi>,
    software: Vec<SoftwareView>,
    placement: Vec<PlacementView>,
    since: Option<u64>,
    interval_secs: u64,
) -> Diagnostic {
    let links: Vec<LinkEntry> = views
        .into_iter()
        .filter_map(|link| {
            let device = &known.iter().find(|k| k.device.id == link.id)?.device;
            Some(LinkEntry {
                name: device.name.clone(),
                kind: device.kind,
                link,
            })
        })
        .collect();
    let overall = overall(&links);
    let advice = merge_advice(&software, &placement, advise(&links, wifi));
    Diagnostic {
        since,
        interval_secs,
        links,
        wifi,
        overall,
        software,
        placement,
        advice,
    }
}

/// Les conseils des logiciels qui bloquent, puis ceux des dongles mal
/// placés, passent devant ceux de la connexion. « Rien à corriger » serait
/// faux s'il y en a : on le retire alors.
fn merge_advice(
    software: &[SoftwareView],
    placement: &[PlacementView],
    connection: Vec<Advice>,
) -> Vec<Advice> {
    let mut advice: Vec<Advice> = software
        .iter()
        .filter(|s| s.status == Status::Blocking)
        .map(|s| Advice::Software {
            app: s.key.to_string(),
            name: s.name.to_string(),
            devices: s.devices.clone(),
        })
        .collect();
    for dongle in placement {
        for issue in &dongle.issues {
            advice.push(Advice::Placement {
                dongle: dongle.name.clone(),
                issue: issue.clone(),
            });
        }
    }
    let blocked = !advice.is_empty();
    advice.extend(
        connection
            .into_iter()
            .filter(|a| !(blocked && matches!(a, Advice::Stable | Advice::Learning))),
    );
    advice
}

/// Le pire verdict des appareils connectés. Un seul appareil qui apprend
/// encore ne cache pas un autre qui décroche.
fn overall(links: &[LinkEntry]) -> Quality {
    let connected: Vec<Quality> = links
        .iter()
        .filter(|l| l.link.connected)
        .map(|l| l.link.quality)
        .collect();
    if connected.is_empty() {
        return Quality::Learning;
    }
    let worst = connected.iter().copied().max().unwrap_or(Quality::Learning);
    if worst == Quality::Learning && connected.contains(&Quality::Good) {
        Quality::Good
    } else {
        worst
    }
}

/// Les conseils, du plus utile au moins utile.
pub fn advise(links: &[LinkEntry], wifi: Option<Wifi>) -> Vec<Advice> {
    let unstable: Vec<&LinkEntry> = links
        .iter()
        .filter(|l| l.link.quality.is_unstable())
        .collect();
    let channel_24 = wifi.filter(|w| w.band == Band::Ghz24).map(|w| w.channel);
    let mut advice = Vec::new();
    if !unstable.is_empty() {
        // Le Wi-Fi ne gêne que les liaisons radio 2,4 GHz : dongles et
        // Bluetooth. Tous les appareils suivis en sont.
        let devices: Vec<String> = unstable.iter().map(|l| l.link.id.clone()).collect();
        match channel_24 {
            Some(channel) => advice.push(Advice::Wifi24 { channel, devices }),
            None => advice.push(Advice::Closer {
                slow_only: unstable.iter().all(|l| l.link.drops == 0),
                devices,
            }),
        }
        return advice;
    }
    let connected = links.iter().filter(|l| l.link.connected).count();
    if connected == 0 || links.iter().all(|l| l.link.quality == Quality::Learning) {
        advice.push(Advice::Learning);
        return advice;
    }
    advice.push(Advice::Stable);
    if let Some(channel) = channel_24 {
        advice.push(Advice::Wifi24Calm { channel });
    }
    advice
}

/// Le clavier ou la souris ont-ils servi dans les 30 dernières secondes ?
/// Sert à distinguer un décrochage (tu utilises le PC, l'appareil ne répond
/// plus) d'une mise en veille (tu es parti).
#[cfg(windows)]
pub fn user_active() -> bool {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY : `info` est une structure valide dont la taille est renseignée.
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return false;
    }
    // Les deux compteurs bouclent tous les 49 jours : la soustraction
    // « enveloppée » reste juste.
    let idle_ms = unsafe { GetTickCount() }.wrapping_sub(info.dwTime);
    idle_ms <= 30_000
}

#[cfg(not(windows))]
pub fn user_active() -> bool {
    false
}

/// Un diagnostic inventé pour le mode démo : une souris stable, un casque
/// qui a décroché deux fois, un Wi-Fi en 2,4 GHz, Synapse qui cohabite et
/// iCUE qui bloque un casque Corsair.
pub fn demo(known: &[KnownDeviceView], now: u64) -> Diagnostic {
    let mut tracker = link::LinkTracker::default();
    let start = now - 50 * 60;
    for i in 0..50u64 {
        let t = start + i * 60;
        let wobble = [0u32, 6, 3, 11, 2, 8, 4][(i % 7) as usize];
        let mut reads = vec![link::SourceRead {
            source: "razer",
            elapsed_ms: 104 + wobble,
            ids: vec!["demo:souris".into()],
        }];
        // Le casque ralentit puis ne répond plus, deux fois.
        let headset_gone = i == 31 || i == 42;
        if !headset_gone {
            let slow = if (28..34).contains(&i) || (40..45).contains(&i) {
                120
            } else {
                0
            };
            reads.push(link::SourceRead {
                source: "hyperx",
                elapsed_ms: 62 + wobble * 2 + slow,
                ids: vec!["demo:casque".into()],
            });
        }
        reads.push(link::SourceRead {
            source: "bluetooth",
            elapsed_ms: 30,
            ids: vec!["demo:manette".into()],
        });
        tracker.observe(&reads, t, 60, true);
    }
    build(
        tracker.views(),
        known,
        Some(Wifi {
            channel: 6,
            band: Band::Ghz24,
        }),
        software::detect(
            &["RazerAppEngine.exe".into(), "iCUE.exe".into()],
            &[
                software::Plugged {
                    vid: 0x1532,
                    pid: 0x00e8,
                    name: "Razer Naga V3 Pro".into(),
                },
                software::Plugged {
                    vid: 0x1b1c,
                    pid: 0x0a14,
                    name: "Corsair Void RGB Elite".into(),
                },
            ],
            &["razer"],
        ),
        placement::demo(),
        Some(start),
        60,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use link::{LinkTracker, SourceRead};

    fn entry(id: &str, quality: Quality, drops: u32, connected: bool) -> LinkEntry {
        let mut t = LinkTracker::default();
        t.observe(
            &[SourceRead {
                source: "razer",
                elapsed_ms: 100,
                ids: vec![id.to_string()],
            }],
            1_000,
            60,
            true,
        );
        let mut link = t.views().remove(0);
        link.quality = quality;
        link.drops = drops;
        link.connected = connected;
        LinkEntry {
            link,
            name: id.to_string(),
            kind: DeviceKind::Mouse,
        }
    }

    const WIFI_24: Option<Wifi> = Some(Wifi {
        channel: 6,
        band: Band::Ghz24,
    });
    const WIFI_5: Option<Wifi> = Some(Wifi {
        channel: 36,
        band: Band::Ghz5,
    });

    #[test]
    fn wifi_2_4_ghz_et_decrochages() {
        let links = [
            entry("a", Quality::Poor, 3, true),
            entry("b", Quality::Good, 0, true),
        ];
        assert_eq!(
            advise(&links, WIFI_24),
            vec![Advice::Wifi24 {
                channel: 6,
                devices: vec!["a".into()]
            }]
        );
    }

    #[test]
    fn decrochages_sans_wifi_en_cause() {
        let links = [entry("a", Quality::Fair, 1, true)];
        assert_eq!(
            advise(&links, WIFI_5),
            vec![Advice::Closer {
                devices: vec!["a".into()],
                slow_only: false
            }]
        );
        let slow = [entry("a", Quality::Fair, 0, true)];
        assert_eq!(
            advise(&slow, None),
            vec![Advice::Closer {
                devices: vec!["a".into()],
                slow_only: true
            }]
        );
    }

    #[test]
    fn tout_va_bien() {
        let links = [entry("a", Quality::Good, 0, true)];
        assert_eq!(advise(&links, WIFI_5), vec![Advice::Stable]);
        assert_eq!(
            advise(&links, WIFI_24),
            vec![Advice::Stable, Advice::Wifi24Calm { channel: 6 }]
        );
    }

    #[test]
    fn rien_a_juger() {
        assert_eq!(advise(&[], WIFI_24), vec![Advice::Learning]);
        let links = [entry("a", Quality::Learning, 0, true)];
        assert_eq!(advise(&links, None), vec![Advice::Learning]);
    }

    #[test]
    fn verdict_global() {
        let links = [
            entry("a", Quality::Good, 0, true),
            entry("b", Quality::Learning, 0, true),
        ];
        assert_eq!(overall(&links), Quality::Good);
        let links = [
            entry("a", Quality::Good, 0, true),
            entry("b", Quality::Fair, 1, true),
        ];
        assert_eq!(overall(&links), Quality::Fair);
        // Un appareil éteint ne compte pas.
        let links = [
            entry("a", Quality::Good, 0, true),
            entry("b", Quality::Poor, 3, false),
        ];
        assert_eq!(overall(&links), Quality::Good);
        assert_eq!(overall(&[]), Quality::Learning);
    }

    #[test]
    fn conseils_en_json() {
        let json = serde_json::to_string(&Advice::Closer {
            devices: vec!["a".into()],
            slow_only: true,
        })
        .unwrap();
        assert_eq!(json, r#"{"code":"closer","devices":["a"],"slowOnly":true}"#);
        let json = serde_json::to_string(&Advice::Wifi24Calm { channel: 1 }).unwrap();
        assert_eq!(json, r#"{"code":"wifi24Calm","channel":1}"#);
    }

    fn blocking_synapse() -> Vec<SoftwareView> {
        software::detect(
            &["RazerAppEngine.exe".into()],
            &[software::Plugged {
                vid: 0x1532,
                pid: 0x00e8,
                name: "Razer Naga V3 Pro".into(),
            }],
            &[],
        )
    }

    #[test]
    fn un_logiciel_qui_bloque_passe_en_premier() {
        let d = build(
            Vec::new(),
            &[],
            WIFI_24,
            blocking_synapse(),
            Vec::new(),
            None,
            60,
        );
        assert_eq!(
            d.advice,
            vec![Advice::Software {
                app: "synapse".into(),
                name: "Razer Synapse".into(),
                devices: vec!["Razer Naga V3 Pro".into()],
            }]
        );
    }

    #[test]
    fn pas_de_rien_a_corriger_quand_un_logiciel_bloque() {
        let advice = merge_advice(
            &blocking_synapse(),
            &[],
            vec![Advice::Stable, Advice::Wifi24Calm { channel: 6 }],
        );
        assert_eq!(advice.len(), 2);
        assert!(matches!(advice[0], Advice::Software { .. }));
        assert_eq!(advice[1], Advice::Wifi24Calm { channel: 6 });
        // Sans logiciel qui bloque, rien ne change.
        assert_eq!(
            merge_advice(&[], &[], vec![Advice::Stable]),
            vec![Advice::Stable]
        );
    }
}
