//! Alertes collectives de firmware.
//!
//! Quand beaucoup d'utilisateurs voient l'autonomie d'un même modèle chuter
//! après une même version de firmware, chacun est prévenu, de préférence
//! avant d'installer cette version.
//!
//! ## Comment ça marche
//!
//! 1. **Mesurer version par version.** L'appli compte l'usage de chaque
//!    appareil séparément pour chaque version de firmware (pourcentages
//!    perdus et heures d'usage, mêmes règles que `health.rs`). Ainsi,
//!    l'autonomie « sur la 1.05 » ne mélange jamais l'avant et l'après.
//! 2. **Partager.** Le bouton « Partager ma mesure » du comparateur
//!    (`compare.rs`) ajoute trois lignes au bloc envoyé : la version, et
//!    l'autonomie mesurée sur cette version (voir [`ShareExtra`]).
//! 3. **Agréger.** Le workflow « Site » relit les mesures partagées
//!    (`scripts/firmware.mjs`) et publie `data/firmware.json` sur GitHub
//!    Pages : les versions après lesquelles l'autonomie d'un modèle chute.
//! 4. **Prévenir.** Une fois par jour, l'appli télécharge ce fichier public
//!    (rien n'est envoyé : c'est un simple téléchargement) et le compare
//!    aux appareils de l'utilisateur. Deux cas :
//!    - la version signalée est **plus récente** que la sienne : « attends
//!      avant de mettre à jour » ;
//!    - c'est **sa version** : « ta batterie n'y est pour rien ».
//!
//!    Une notification par modèle et par version, jamais deux fois. Le
//!    réglage « Alertes de la communauté » coupe le téléchargement.
//!
//! La version vient du registre `firmware.rs` (Razer : version exacte,
//! autres dongles : révision USB). Les appareils qui ne la donnent pas
//! (Bluetooth, Logitech…) ne reçoivent pas d'alerte.
//!
//! Tout est pur et testé sauf [`fetch`], [`load`], [`save`] et [`start`].

use crate::health::Month;
use crate::history::Sample;
use crate::known::KnownDeviceView;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

/// Le fichier publié par `scripts/firmware.mjs`.
pub const FEED_URL: &str = "https://freeze060.github.io/BatteryStack/data/firmware.json";
/// Version du format lu (v1 : on ajoute des champs, on n'en retire jamais).
const FEED_FORMAT: u32 = 1;
const FILE_NAME: &str = "firmware-alerts.json";
/// Au-delà de cet écart entre deux points, l'appareil était éteint
/// (même règle que `health.rs`).
const MAX_GAP_SECS: u64 = 2 * 3600;
/// Versions gardées par appareil : les plus récentes.
const KEEP_VERSIONS: usize = 8;
/// Le fichier public est retéléchargé au plus une fois par jour.
const FETCH_EVERY_SECS: u64 = 24 * 3600;
/// Après un échec réseau, on réessaie une heure plus tard.
const RETRY_SECS: u64 = 3600;
/// Premier passage peu après le démarrage, pour laisser l'appli s'installer.
const FIRST_TICK_SECS: u64 = 90;
/// Rythme de la boucle : relire l'historique, regarder s'il faut télécharger.
const TICK_SECS: u64 = 10 * 60;

// ---------------------------------------------------------------------------
// Versions et modèles
// ---------------------------------------------------------------------------

/// Version lisible et comparable : sans « v » devant, en minuscules. `None`
/// si ça ne ressemble pas à une version. Même règle que `normalizeVersion`
/// dans `scripts/firmware.mjs`.
pub fn normalize_version(raw: &str) -> Option<String> {
    let v = raw.trim();
    let v = match v.strip_prefix(['v', 'V']) {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => rest,
        _ => v,
    };
    let ok = (1..=24).contains(&v.len())
        && v.starts_with(|c: char| c.is_ascii_digit())
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    ok.then(|| v.to_ascii_lowercase())
}

/// Compare deux versions normalisées morceau par morceau (« 1.10 » après
/// « 1.9 »). Même règle que `compareVersions` dans `scripts/firmware.mjs`.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let pa: Vec<&str> = a.split(['.', '_', '-']).collect();
    let pb: Vec<&str> = b.split(['.', '_', '-']).collect();
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or("");
        let y = pb.get(i).copied().unwrap_or("");
        if x == y {
            continue;
        }
        if x.is_empty() {
            return Ordering::Less;
        }
        if y.is_empty() {
            return Ordering::Greater;
        }
        let numeric = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
        if numeric(x) && numeric(y) {
            // Comparer des nombres de longueur quelconque sans risquer un
            // dépassement : sans les zéros de tête, le plus long est le plus
            // grand ; à longueur égale, l'ordre du texte suffit.
            let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
            let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
            if order != Ordering::Equal {
                return order;
            }
            continue;
        }
        return x.cmp(y);
    }
    Ordering::Equal
}

/// Clé d'un modèle : minuscules, sans accents, lettres et chiffres séparés
/// par une espace. Même règle que `modelKey` dans `scripts/autonomy.mjs`.
pub fn model_key(name: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in name.chars().flat_map(fold_accent) {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// Lettre accentuée → lettre de base (ce que fait `normalize("NFD")` puis
/// la suppression des accents en JS), pour les lettres latines courantes.
fn fold_accent(c: char) -> std::iter::Once<char> {
    let base = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
        'ç' => 'c',
        'Ç' => 'C',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'È' | 'É' | 'Ê' | 'Ë' => 'E',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
        'ý' | 'ÿ' => 'y',
        'Ý' => 'Y',
        other => other,
    };
    std::iter::once(base)
}

// ---------------------------------------------------------------------------
// Autonomie version par version
// ---------------------------------------------------------------------------

/// Ce qu'on sait du firmware d'un appareil.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceFirmware {
    /// Dernière version vue (gardée d'une session à l'autre, pour afficher
    /// une alerte même quand l'appareil est éteint).
    pub version: String,
    /// Horodatage du dernier point d'historique déjà compté.
    pub cursor: u64,
    /// Version → (pourcentages perdus, secondes d'usage).
    pub usage: BTreeMap<String, Month>,
}

impl DeviceFirmware {
    /// Prend en compte les points d'historique pas encore comptés, sous la
    /// version actuelle. Renvoie `true` si quelque chose a changé.
    pub fn ingest(&mut self, version: &str, samples: &[Sample]) -> bool {
        let mut changed = false;
        if self.version != version {
            self.version = version.to_string();
            changed = true;
        }
        for pair in samples.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if b.time() <= self.cursor {
                continue;
            }
            // Le premier point jamais vu : on démarre le compte ici, sans
            // attribuer à cette version l'usage d'avant.
            if self.cursor == 0 {
                break;
            }
            if a.time() < self.cursor {
                continue;
            }
            let dt = b.time() - a.time();
            if dt == 0 || dt > MAX_GAP_SECS || a.charging() || b.charging() {
                continue;
            }
            if b.percent() > a.percent() {
                continue;
            }
            let month = self.usage.entry(version.to_string()).or_default();
            month.0 += u32::from(a.percent() - b.percent());
            month.1 += dt;
            changed = true;
        }
        if let Some(last) = samples.last() {
            if last.time() > self.cursor {
                self.cursor = last.time();
                changed = true;
            }
        }
        // On garde les versions les plus récentes seulement.
        while self.usage.len() > KEEP_VERSIONS {
            let oldest = self
                .usage
                .keys()
                .min_by(|a, b| compare_versions(a, b))
                .cloned();
            if let Some(key) = oldest {
                self.usage.remove(&key);
            }
        }
        changed
    }

    /// Ce qu'on ajoute au partage du comparateur, si la version actuelle a
    /// assez d'usage (5 h et 20 % perdus, comme un mois de `health.rs`).
    pub fn share_extra(&self) -> Option<ShareExtra> {
        let month = self.usage.get(&self.version)?;
        let hours = month.hours_per_charge()?;
        Some(ShareExtra {
            firmware: self.version.clone(),
            hours: round1(hours),
            used_hours: round1(month.1 as f64 / 3600.0),
        })
    }
}

/// Les lignes que le comparateur ajoute à son bloc (voir `compare.rs`).
#[derive(Debug, Clone, PartialEq)]
pub struct ShareExtra {
    pub firmware: String,
    pub hours: f64,
    pub used_hours: f64,
}

impl ShareExtra {
    pub fn lines(&self) -> Vec<String> {
        vec![
            format!("firmware: {}", self.firmware),
            format!("firmware_hours: {:.1}", self.hours),
            format!("firmware_used_hours: {:.1}", self.used_hours),
        ]
    }
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

// ---------------------------------------------------------------------------
// Le fichier public et les alertes qui en sortent
// ---------------------------------------------------------------------------

/// `data/firmware.json`, format v1 (`scripts/firmware.mjs`). Les champs
/// inconnus sont ignorés : le script peut en ajouter.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub version: u32,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub alerts: Vec<FeedAlert>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedAlert {
    pub key: String,
    pub name: String,
    pub firmware: String,
    #[serde(default)]
    pub before: String,
    /// Baisse de la médiane, en %.
    pub drop: u32,
    pub reports: u32,
    #[serde(default)]
    pub before_reports: u32,
    pub median: f64,
    pub before_median: f64,
    #[serde(default)]
    pub pairs: u32,
    #[serde(default)]
    pub severity: String,
}

/// Lit le fichier public sans lui faire confiance : `None` si ce n'est pas
/// du v1. Les alertes invraisemblables sont écartées.
pub fn parse_feed(json: &str) -> Option<Feed> {
    let mut feed: Feed = serde_json::from_str(json).ok()?;
    if feed.version != FEED_FORMAT {
        return None;
    }
    feed.alerts.retain_mut(|a| {
        let Some(v) = normalize_version(&a.firmware) else {
            return false;
        };
        a.firmware = v;
        a.before = normalize_version(&a.before).unwrap_or_default();
        a.name = a.name.chars().take(64).collect();
        (1..=100).contains(&a.drop) && a.reports > 0 && !a.key.is_empty()
    });
    Some(feed)
}

/// Où se situe l'utilisateur par rapport à la version signalée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stance {
    /// La version signalée est plus récente : ne pas mettre à jour tout de suite.
    Upcoming,
    /// C'est la version installée : la baisse n'est pas due à sa batterie.
    Installed,
}

/// Une alerte qui concerne un appareil de l'utilisateur, pour le front et
/// les notifications.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertView {
    pub device_id: String,
    pub device_name: String,
    pub kind: crate::sources::DeviceKind,
    pub connected: bool,
    /// Version installée sur l'appareil.
    pub installed: String,
    pub stance: Stance,
    #[serde(flatten)]
    pub alert: FeedAlert,
}

impl AlertView {
    /// Clé de notification : une seule fois par modèle et par version.
    pub fn notify_key(&self) -> String {
        format!("{}|{}", self.alert.key, self.alert.firmware)
    }
}

/// Les alertes qui concernent les appareils de l'utilisateur. Une version
/// plus ancienne que celle installée ne le concerne plus.
pub fn relevant(
    feed: &Feed,
    known: &[KnownDeviceView],
    versions: &BTreeMap<String, String>,
) -> Vec<AlertView> {
    let mut out = Vec::new();
    for view in known {
        let device = &view.device;
        let Some(installed) = versions.get(&device.id) else {
            continue;
        };
        let key = model_key(&device.name);
        for alert in feed.alerts.iter().filter(|a| a.key == key) {
            let stance = match compare_versions(&alert.firmware, installed) {
                std::cmp::Ordering::Greater => Stance::Upcoming,
                std::cmp::Ordering::Equal => Stance::Installed,
                std::cmp::Ordering::Less => continue,
            };
            out.push(AlertView {
                device_id: device.id.clone(),
                device_name: device.name.clone(),
                kind: device.kind,
                connected: view.connected,
                installed: installed.clone(),
                stance,
                alert: alert.clone(),
            });
        }
    }
    // Ta version d'abord (elle t'explique ce que tu vis), puis la plus forte baisse.
    out.sort_by(|a, b| {
        (a.stance != Stance::Installed)
            .cmp(&(b.stance != Stance::Installed))
            .then(b.alert.drop.cmp(&a.alert.drop))
    });
    out
}

/// Titre et texte de la notification.
pub fn notification(view: &AlertView, french: bool) -> (String, String) {
    let a = &view.alert;
    let name = &view.device_name;
    match (view.stance, french) {
        (Stance::Upcoming, true) => (
            format!("Attends avant de mettre à jour {name}"),
            format!(
                "Après le firmware {}, l'autonomie chute de {} % chez {} utilisateurs ({} h au lieu de {} h). Tu as la {}.",
                a.firmware, a.drop, a.reports, hours(a.median), hours(a.before_median), view.installed
            ),
        ),
        (Stance::Upcoming, false) => (
            format!("Hold off updating {name}"),
            format!(
                "After firmware {}, battery life drops {}% for {} users ({} h instead of {} h). You're on {}.",
                a.firmware, a.drop, a.reports, hours(a.median), hours(a.before_median), view.installed
            ),
        ),
        (Stance::Installed, true) => (
            format!("{name} : le firmware {} écourte l'autonomie", a.firmware),
            format!(
                "{} utilisateurs perdent {} % d'autonomie depuis cette version. Ta batterie n'y est pour rien.",
                a.reports, a.drop
            ),
        ),
        (Stance::Installed, false) => (
            format!("{name}: firmware {} shortens battery life", a.firmware),
            format!(
                "{} users lose {}% of battery life since this version. It's not your battery.",
                a.reports, a.drop
            ),
        ),
    }
}

/// « 34 » ou « 7,5 » : entier au-dessus de 10 h.
fn hours(h: f64) -> String {
    if h >= 10.0 {
        format!("{h:.0}")
    } else {
        format!("{h:.1}")
    }
}

// ---------------------------------------------------------------------------
// Ce qui est gardé sur le disque
// ---------------------------------------------------------------------------

/// `firmware-alerts.json` : l'usage par version, le dernier fichier public
/// (pour afficher les alertes hors ligne) et les notifications déjà faites.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Store {
    #[serde(default)]
    pub devices: BTreeMap<String, DeviceFirmware>,
    #[serde(default)]
    pub feed: Option<Feed>,
    /// Dernier téléchargement réussi, en secondes Unix.
    #[serde(default)]
    pub fetched_at: u64,
    #[serde(default)]
    pub notified: BTreeSet<String>,
}

impl Store {
    /// Met à jour l'usage par version depuis l'historique. `versions` :
    /// versions notées pendant la session (`firmware::snapshot`).
    pub fn ingest(
        &mut self,
        history: &BTreeMap<String, Vec<Sample>>,
        versions: &BTreeMap<String, String>,
    ) -> bool {
        let mut changed = false;
        for (id, raw) in versions {
            let Some(version) = normalize_version(raw) else {
                continue;
            };
            let samples = history.get(id).map(Vec::as_slice).unwrap_or(&[]);
            changed |= self
                .devices
                .entry(id.clone())
                .or_default()
                .ingest(&version, samples);
        }
        changed
    }

    /// Dernière version connue de chaque appareil (session en cours ou fichier).
    pub fn versions(&self) -> BTreeMap<String, String> {
        self.devices
            .iter()
            .filter(|(_, d)| !d.version.is_empty())
            .map(|(id, d)| (id.clone(), d.version.clone()))
            .collect()
    }

    /// Le fichier public est-il à retélécharger ?
    pub fn fetch_due(&self, now: u64, last_attempt: u64) -> bool {
        now.saturating_sub(self.fetched_at) >= FETCH_EVERY_SECS
            && now.saturating_sub(last_attempt) >= RETRY_SECS
    }

    /// Les alertes à notifier maintenant (jamais deux fois la même).
    pub fn take_new(&mut self, alerts: &[AlertView]) -> Vec<AlertView> {
        alerts
            .iter()
            .filter(|a| self.notified.insert(a.notify_key()))
            .cloned()
            .collect()
    }

    pub fn forget(&mut self, id: &str) -> bool {
        self.devices.remove(id).is_some()
    }
}

/// L'état partagé entre la boucle et les commandes.
#[derive(Default)]
pub struct FwAlerts {
    pub store: Mutex<Store>,
    /// Mode démo : rien n'est lu ni écrit sur le disque, rien n'est téléchargé.
    demo: bool,
}

impl FwAlerts {
    /// Ce qu'on ajoute au partage d'autonomie d'un appareil.
    pub fn share_extra(&self, id: &str) -> Option<ShareExtra> {
        self.store.lock().ok()?.devices.get(id)?.share_extra()
    }

    /// Les alertes qui concernent les appareils connus.
    pub fn alerts(&self, known: &[KnownDeviceView]) -> Vec<AlertView> {
        let Ok(store) = self.store.lock() else {
            return Vec::new();
        };
        let mut versions = store.versions();
        versions.extend(normalized(crate::firmware::snapshot()));
        match &store.feed {
            Some(feed) => relevant(feed, known, &versions),
            None => Vec::new(),
        }
    }

    pub fn updated(&self) -> Option<String> {
        let store = self.store.lock().ok()?;
        store.feed.as_ref().map(|f| f.updated.clone())
    }

    /// Bouton « Oublier » d'un appareil.
    pub fn forget(&self, app: &AppHandle, id: &str) {
        let json = {
            let Ok(mut store) = self.store.lock() else {
                return;
            };
            if !store.forget(id) || self.demo {
                return;
            }
            serde_json::to_string(&*store).ok()
        };
        if let Some(json) = json {
            save(app, &json);
        }
    }
}

fn normalized(versions: BTreeMap<String, String>) -> BTreeMap<String, String> {
    versions
        .into_iter()
        .filter_map(|(id, v)| normalize_version(&v).map(|v| (id, v)))
        .collect()
}

/// Un faux fichier public pour le mode démo : la version suivante de la
/// souris de démo fait chuter l'autonomie.
pub fn demo_feed(known: &[KnownDeviceView]) -> Feed {
    let alerts = known
        .iter()
        .filter(|k| k.device.kind == crate::sources::DeviceKind::Mouse)
        .take(1)
        .map(|k| FeedAlert {
            key: model_key(&k.device.name),
            name: k.device.name.clone(),
            firmware: "1.05".into(),
            before: "1.04".into(),
            drop: 27,
            reports: 14,
            before_reports: 41,
            median: 35.0,
            before_median: 48.0,
            pairs: 6,
            severity: "medium".into(),
        })
        .collect();
    Feed {
        version: FEED_FORMAT,
        updated: "2026-12-07T04:17:00Z".into(),
        alerts,
    }
}

// ---------------------------------------------------------------------------
// Disque, réseau et boucle
// ---------------------------------------------------------------------------

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Relit le fichier ; absent ou abîmé → vide.
pub fn load(app: &AppHandle) -> Store {
    path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Écrit via un fichier temporaire (voir `history::save`).
pub fn save(app: &AppHandle, json: &str) {
    let Some(path) = path(app) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// Télécharge le fichier public avec le client HTTP de Windows (WinRT) :
/// proxy et certificats du système, aucune dépendance en plus. Appel
/// bloquant, fait sur le thread de la boucle.
#[cfg(windows)]
pub fn fetch() -> Option<String> {
    use windows::Foundation::Uri;
    use windows::Web::Http::HttpClient;
    let client = HttpClient::new().ok()?;
    let uri = Uri::CreateUri(&windows::core::HSTRING::from(FEED_URL)).ok()?;
    let text = client.GetStringAsync(&uri).ok()?.get().ok()?;
    Some(text.to_string_lossy())
}

#[cfg(not(windows))]
pub fn fetch() -> Option<String> {
    None
}

/// Crée l'état partagé (à faire avant `start`).
pub fn init(app: &AppHandle) {
    let demo = crate::sources::demo::is_enabled();
    let store = if demo { Store::default() } else { load(app) };
    app.manage(FwAlerts {
        store: Mutex::new(store),
        demo,
    });
}

/// La boucle : toutes les 10 minutes, compte l'usage par version ; une fois
/// par jour, télécharge le fichier public ; notifie ce qui est nouveau.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_attempt = 0;
        std::thread::sleep(std::time::Duration::from_secs(FIRST_TICK_SECS));
        loop {
            tick(&app, &mut last_attempt);
            std::thread::sleep(std::time::Duration::from_secs(TICK_SECS));
        }
    });
}

fn tick(app: &AppHandle, last_attempt: &mut u64) {
    use crate::state::AppState;
    let state = app.state::<AppState>();
    let alerts_state = app.state::<FwAlerts>();
    let settings = state.settings();
    let now = crate::history::now();
    let known = state.known_devices();

    if alerts_state.demo {
        if let Ok(mut store) = alerts_state.store.lock() {
            store.ingest(&state.history(), &crate::firmware::snapshot());
            store.feed = Some(demo_feed(&known));
        }
        return;
    }

    // Téléchargement hors du verrou : il peut prendre quelques secondes.
    let due = settings.community_alerts
        && alerts_state
            .store
            .lock()
            .map(|s| s.fetch_due(now, *last_attempt))
            .unwrap_or(false);
    let downloaded = if due {
        *last_attempt = now;
        fetch().as_deref().and_then(parse_feed)
    } else {
        None
    };

    let (json, fresh) = {
        let Ok(mut store) = alerts_state.store.lock() else {
            return;
        };
        let mut changed = store.ingest(&state.history(), &crate::firmware::snapshot());
        if let Some(feed) = downloaded {
            store.feed = Some(feed);
            store.fetched_at = now;
            changed = true;
        }
        let mut fresh = Vec::new();
        if settings.community_alerts {
            if let Some(feed) = store.feed.clone() {
                let mut versions = store.versions();
                versions.extend(normalized(crate::firmware::snapshot()));
                let visible: Vec<_> = known
                    .iter()
                    .filter(|k| !settings.is_hidden(&k.device.id))
                    .cloned()
                    .collect();
                fresh = store.take_new(&relevant(&feed, &visible, &versions));
                changed |= !fresh.is_empty();
            }
        }
        let json = changed
            .then(|| serde_json::to_string(&*store).ok())
            .flatten();
        (json, fresh)
    };
    if let Some(json) = json {
        save(app, &json);
    }
    // Mode jeu : on attend la sortie du plein écran plutôt que d'interrompre.
    // L'alerte a déjà été notée : elle reste visible dans « Comparer ».
    let busy = settings.quiet_in_fullscreen && crate::game_mode::user_is_busy();
    if busy {
        return;
    }
    use tauri_plugin_notification::NotificationExt;
    for view in fresh.iter().take(2) {
        let (title, body) = notification(view, crate::i18n::is_french());
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::KnownDevice;
    use crate::sources::DeviceKind;
    use std::cmp::Ordering;

    const H: u64 = 3600;

    #[test]
    fn versions_normalisees() {
        assert_eq!(normalize_version("v1.04").as_deref(), Some("1.04"));
        assert_eq!(normalize_version(" 1.23 ").as_deref(), Some("1.23"));
        assert_eq!(normalize_version("V2.0.1-B").as_deref(), Some("2.0.1-b"));
        assert_eq!(normalize_version("latest"), None);
        assert_eq!(normalize_version(""), None);
        assert_eq!(normalize_version(&"1".repeat(30)), None);
    }

    #[test]
    fn versions_comparees_comme_le_script() {
        assert_eq!(compare_versions("1.10", "1.9"), Ordering::Greater);
        assert_eq!(compare_versions("1.04", "1.05"), Ordering::Less);
        assert_eq!(compare_versions("2.0.1", "2.0"), Ordering::Greater);
        assert_eq!(compare_versions("1.2", "1.2"), Ordering::Equal);
        assert_eq!(compare_versions("1.02", "1.2"), Ordering::Equal);
        let mut list = vec!["1.10", "1.2", "1.9", "0.99"];
        list.sort_by(|a, b| compare_versions(a, b));
        assert_eq!(list, ["0.99", "1.2", "1.9", "1.10"]);
    }

    #[test]
    fn cle_de_modele_comme_le_script() {
        assert_eq!(model_key("Razer Naga V3 Pro"), "razer naga v3 pro");
        assert_eq!(model_key("  razer  naga-v3 pro "), "razer naga v3 pro");
        assert_eq!(model_key("Souris démo"), "souris demo");
        assert_eq!(model_key("Écouteurs (2)"), "ecouteurs 2");
    }

    fn s(t: u64, p: u8, c: u8) -> Sample {
        Sample(t, p, c)
    }

    #[test]
    fn l_usage_est_compte_version_par_version() {
        let mut d = DeviceFirmware::default();
        // Premier passage : on démarre le compte, sans rien attribuer.
        let first = [s(0, 100, 0), s(H, 95, 0)];
        assert!(d.ingest("1.04", &first));
        assert!(d.usage.is_empty());
        assert_eq!(d.cursor, H);
        // 10 h et 50 % sous la 1.04.
        let mut samples = first.to_vec();
        for i in 1..=10 {
            samples.push(s(H + i * H, 95 - 5 * i as u8, 0));
        }
        d.ingest("1.04", &samples);
        assert_eq!(d.usage["1.04"], Month(50, 10 * H));
        // Rejouer les mêmes points ne compte rien deux fois.
        assert!(!d.ingest("1.04", &samples));
        // Mise à jour : la suite va à la 1.05.
        samples.push(s(12 * H, 40, 0));
        samples.push(s(13 * H, 30, 0));
        d.ingest("1.05", &samples);
        assert_eq!(d.usage["1.04"], Month(50, 10 * H));
        assert_eq!(d.usage["1.05"], Month(15, 2 * H));
        assert_eq!(d.version, "1.05");
    }

    #[test]
    fn charge_trous_et_hausses_ignores() {
        let mut d = DeviceFirmware {
            cursor: 1,
            ..Default::default()
        };
        let samples = [
            s(1, 80, 0),
            s(1 + H, 75, 1),     // en charge
            s(1 + 2 * H, 90, 0), // hausse
            s(1 + 6 * H, 70, 0), // trou de 4 h
            s(1 + 7 * H, 65, 0), // compté : 5 %, 1 h
        ];
        d.ingest("1.0", &samples);
        assert_eq!(d.usage["1.0"], Month(5, H));
    }

    #[test]
    fn le_partage_exige_assez_d_usage() {
        let mut d = DeviceFirmware {
            version: "1.05".into(),
            ..Default::default()
        };
        d.usage.insert("1.05".into(), Month(10, 3 * H));
        assert_eq!(d.share_extra(), None);
        d.usage.insert("1.05".into(), Month(50, 20 * H));
        let extra = d.share_extra().unwrap();
        assert_eq!(extra.hours, 40.0);
        assert_eq!(
            extra.lines(),
            [
                "firmware: 1.05",
                "firmware_hours: 40.0",
                "firmware_used_hours: 20.0"
            ]
        );
    }

    #[test]
    fn on_garde_les_versions_recentes() {
        let mut d = DeviceFirmware::default();
        for i in 1..=10 {
            d.usage.insert(format!("1.{i}"), Month(1, 1));
        }
        d.ingest("1.10", &[]);
        assert_eq!(d.usage.len(), KEEP_VERSIONS);
        assert!(!d.usage.contains_key("1.1"));
        assert!(d.usage.contains_key("1.10"));
    }

    const FEED: &str = r#"{
        "version": 1,
        "updated": "2026-12-07T04:17:00Z",
        "alerts": [
            {"key": "razer naga v3 pro", "name": "Razer Naga V3 Pro", "firmware": "1.05",
             "before": "1.04", "drop": 27, "severity": "medium", "reports": 14,
             "beforeReports": 41, "median": 35, "beforeMedian": 48, "pairs": 6,
             "pairedDrop": 25, "nouveauChamp": true},
            {"key": "razer naga v3 pro", "name": "x", "firmware": "n'importe quoi",
             "drop": 30, "reports": 3, "median": 1, "beforeMedian": 2},
            {"key": "x", "name": "x", "firmware": "1.0", "drop": 0, "reports": 3,
             "median": 1, "beforeMedian": 2}
        ],
        "models": []
    }"#;

    #[test]
    fn le_fichier_public_est_lu_sans_confiance() {
        let feed = parse_feed(FEED).unwrap();
        assert_eq!(feed.alerts.len(), 1);
        assert_eq!(feed.alerts[0].before_reports, 41);
        assert!(parse_feed(r#"{"version": 2, "alerts": []}"#).is_none());
        assert!(parse_feed("<html>").is_none());
    }

    fn known(id: &str, name: &str) -> KnownDeviceView {
        KnownDeviceView {
            device: KnownDevice {
                id: id.into(),
                name: name.into(),
                source: "razer".into(),
                kind: DeviceKind::Mouse,
                percent: 50,
                charging: None,
                first_seen: 0,
                last_seen: 0,
            },
            connected: true,
        }
    }

    fn versions(list: &[(&str, &str)]) -> BTreeMap<String, String> {
        list.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn alerte_avant_la_mise_a_jour_ou_sur_sa_version() {
        let feed = parse_feed(FEED).unwrap();
        let mine = [known("razer:naga", "Razer Naga V3 Pro")];
        let before = relevant(&feed, &mine, &versions(&[("razer:naga", "1.04")]));
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].stance, Stance::Upcoming);
        let on = relevant(&feed, &mine, &versions(&[("razer:naga", "1.05")]));
        assert_eq!(on[0].stance, Stance::Installed);
        // Déjà plus loin : plus concerné.
        assert!(relevant(&feed, &mine, &versions(&[("razer:naga", "1.06")])).is_empty());
        // Version inconnue : pas d'alerte.
        assert!(relevant(&feed, &mine, &BTreeMap::new()).is_empty());
        // Autre modèle : pas d'alerte.
        let other = [known("razer:x", "Razer Viper V3 Pro")];
        assert!(relevant(&feed, &other, &versions(&[("razer:x", "1.04")])).is_empty());
    }

    #[test]
    fn une_seule_notification_par_modele_et_version() {
        let feed = parse_feed(FEED).unwrap();
        let mine = [
            known("razer:naga", "Razer Naga V3 Pro"),
            known("razer:naga2", "Razer Naga V3 Pro"),
        ];
        let v = versions(&[("razer:naga", "1.04"), ("razer:naga2", "1.04")]);
        let mut store = Store::default();
        let alerts = relevant(&feed, &mine, &v);
        assert_eq!(alerts.len(), 2);
        assert_eq!(store.take_new(&alerts).len(), 1);
        assert!(store.take_new(&alerts).is_empty());
    }

    #[test]
    fn textes_des_notifications() {
        let feed = parse_feed(FEED).unwrap();
        let mine = [known("razer:naga", "Razer Naga V3 Pro")];
        let a = &relevant(&feed, &mine, &versions(&[("razer:naga", "1.04")]))[0];
        let (title, body) = notification(a, true);
        assert_eq!(title, "Attends avant de mettre à jour Razer Naga V3 Pro");
        assert!(body.contains("chute de 27 % chez 14 utilisateurs (35 h au lieu de 48 h)"));
        let (title, _) = notification(a, false);
        assert_eq!(title, "Hold off updating Razer Naga V3 Pro");
    }

    #[test]
    fn telechargement_une_fois_par_jour() {
        let mut store = Store::default();
        assert!(store.fetch_due(100_000, 0));
        store.fetched_at = 100_000;
        assert!(!store.fetch_due(100_000 + 3600, 0));
        assert!(store.fetch_due(100_000 + FETCH_EVERY_SECS, 0));
        // Échec réseau récent : on attend une heure.
        assert!(!store.fetch_due(100_000 + FETCH_EVERY_SECS, 100_000 + FETCH_EVERY_SECS - 60));
    }

    #[test]
    fn le_store_suit_les_versions_de_la_session() {
        let mut store = Store::default();
        let history: BTreeMap<String, Vec<Sample>> =
            [("razer:naga".to_string(), vec![s(10, 90, 0)])].into();
        assert!(store.ingest(&history, &versions(&[("razer:naga", "v1.04"), ("x", "?")])));
        assert_eq!(store.versions(), versions(&[("razer:naga", "1.04")]));
    }
}
