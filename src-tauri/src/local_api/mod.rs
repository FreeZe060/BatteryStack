//! API locale : un tout petit serveur HTTP, en lecture seule, que d'autres
//! outils peuvent interroger (Rainmeter, Stream Deck, Home Assistant, un
//! script…). Désactivée par défaut, elle s'allume dans les réglages
//! (section « Intégrations »).
//!
//! Pas de dépendance en plus : `std::net::TcpListener` suffit pour quelques
//! requêtes `GET` par minute. Un seul thread, qui dort dans `accept()` tant
//! que personne n'appelle : l'API ne coûte rien au repos.
//!
//! Les routes, le format et les règles de sécurité sont dans `http.rs`
//! (pur et testé) ; la doc pour les utilisateurs dans `docs/local-api.md`.

pub mod http;

use crate::history;
use crate::settings::Settings;
use crate::state::AppState;
use http::{Access, ApiDevice, Snapshot};
use serde::Serialize;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Port par défaut : « BATT0 » sur un clavier de téléphone (2-2-8-8-0).
pub const DEFAULT_PORT: u16 = 22880;

/// Temps laissé à un client pour envoyer sa requête ou lire la réponse.
const IO_TIMEOUT: Duration = Duration::from_secs(2);

/// Ce que les réglages affichent : le serveur tourne-t-il, à quelle
/// adresse, et sinon pourquoi.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiStatus {
    pub running: bool,
    /// Adresse à copier dans les autres outils (`http://127.0.0.1:22880`).
    pub url: Option<String>,
    /// Adresse vue depuis le réseau local, si l'option est active.
    pub lan_url: Option<String>,
    /// Port déjà pris, par exemple.
    pub error: Option<String>,
}

/// Le serveur en cours : sa configuration et son thread.
struct Running {
    port: u16,
    lan: bool,
    token: String,
    thread: JoinHandle<()>,
}

/// Change à chaque arrêt : le thread qui voit un numéro différent du sien
/// sait qu'il doit s'arrêter.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static SERVER: Mutex<Option<Running>> = Mutex::new(None);
static STATUS: Mutex<ApiStatus> = Mutex::new(ApiStatus {
    running: false,
    url: None,
    lan_url: None,
    error: None,
});

pub fn status() -> ApiStatus {
    STATUS.lock().unwrap().clone()
}

fn set_status(status: ApiStatus) {
    *STATUS.lock().unwrap() = status;
}

/// Allume, éteint ou redémarre le serveur pour suivre les réglages.
/// Ne fait rien si rien n'a changé. Appelé au démarrage et à chaque
/// enregistrement des réglages.
pub fn apply(app: &AppHandle, settings: &Settings) {
    let mut server = SERVER.lock().unwrap();
    let wanted = settings.local_api.then(|| {
        (
            settings.local_api_port,
            settings.local_api_lan,
            settings.local_api_token.clone(),
        )
    });
    let current = server.as_ref().map(|r| (r.port, r.lan, r.token.clone()));
    // Même configuration : rien à faire (un échec précédent, lui, est
    // retenté : `current` est alors vide).
    if wanted == current {
        return;
    }
    if let Some(running) = server.take() {
        stop(running);
    }
    let Some((port, lan, token)) = wanted else {
        set_status(ApiStatus::default());
        return;
    };
    match start(app.clone(), port, lan, token.clone()) {
        Ok(thread) => {
            set_status(ApiStatus {
                running: true,
                url: Some(format!("http://127.0.0.1:{port}")),
                lan_url: lan
                    .then(lan_address)
                    .flatten()
                    .map(|ip| format!("http://{ip}:{port}")),
                error: None,
            });
            *server = Some(Running {
                port,
                lan,
                token,
                thread,
            });
        }
        Err(error) => set_status(ApiStatus {
            error: Some(error),
            ..Default::default()
        }),
    }
}

/// Ouvre le port et lance le thread qui répond.
fn start(app: AppHandle, port: u16, lan: bool, token: String) -> Result<JoinHandle<()>, String> {
    let ip = if lan {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    };
    let listener = TcpListener::bind(SocketAddr::from((ip, port))).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AddrInUse {
            crate::i18n::tr(
                "ce port est déjà utilisé par une autre appli",
                "this port is already used by another app",
            )
            .to_string()
        } else {
            e.to_string()
        }
    })?;
    let generation = GENERATION.load(Ordering::SeqCst);
    let thread = std::thread::spawn(move || {
        for stream in listener.incoming() {
            // Réveillé par `stop` : on lâche le port.
            if GENERATION.load(Ordering::SeqCst) != generation {
                break;
            }
            if let Ok(stream) = stream {
                serve(&app, stream, &Access { lan, token: &token });
            }
        }
    });
    Ok(thread)
}

/// Arrête le serveur : on change de génération, puis on se connecte
/// soi-même au port pour sortir le thread de son `accept()`.
fn stop(running: Running) {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let _ = TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, running.port)),
        IO_TIMEOUT,
    );
    // Au pire la fin d'une requête en cours (quelques secondes) : le port
    // est libre au retour, on peut le rouvrir tout de suite.
    let _ = running.thread.join();
}

/// Répond à une connexion : une requête, une réponse, on ferme.
fn serve(app: &AppHandle, mut stream: TcpStream, access: &Access) {
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    // On lit jusqu'à la fin des en-têtes (ligne vide), sans dépasser la limite.
    while !buffer.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
        }
        if buffer.len() > http::MAX_REQUEST_BYTES {
            return;
        }
    }
    let raw = String::from_utf8_lossy(&buffer);
    let response = match http::parse_request(&raw) {
        Some(request) => http::respond(&request, access, &snapshot(app)),
        None => return,
    };
    let _ = stream.write_all(&response.to_http());
}

/// Les appareils affichés (comme le tray : pas les masqués), avec leur
/// seuil et leur temps restant.
fn snapshot(app: &AppHandle) -> Snapshot {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let now = history::now();
    let visible: Vec<_> = state
        .devices()
        .into_iter()
        .filter(|d| !settings.is_hidden(&d.id))
        .collect();
    let estimates = state.estimates(&visible, now);
    Snapshot {
        version: env!("CARGO_PKG_VERSION"),
        now,
        devices: visible
            .iter()
            .zip(estimates)
            .map(|(d, e)| ApiDevice::new(d, settings.threshold_for(&d.id), e))
            .collect(),
    }
}

/// Adresse IPv4 du PC sur le réseau local, à afficher dans les réglages.
/// Une socket UDP « connectée » ne fait que choisir la bonne carte réseau :
/// aucun paquet ne part.
fn lan_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Nouveau jeton aléatoire, 32 caractères hexadécimaux (128 bits).
///
/// Sans dépendance : `RandomState` de la bibliothèque standard est
/// initialisé avec des octets aléatoires de Windows, et chaque nouvel état
/// en donne d'autres. Largement suffisant pour protéger une API en lecture
/// seule sur le réseau de la maison.
pub fn new_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut token = String::with_capacity(32);
    for salt in 0..2u64 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(salt);
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default(),
        );
        token.push_str(&format!("{:016x}", hasher.finish()));
    }
    token
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deux_jetons_ne_se_ressemblent_pas() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}
