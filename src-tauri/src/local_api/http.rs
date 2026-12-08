//! Le cœur de l'API locale, sans réseau : lecture d'une requête HTTP,
//! choix de la réponse, JSON renvoyé. Tout est pur et testé ; le serveur
//! lui-même (sockets, thread) est dans `mod.rs`.
//!
//! ## Les routes (lecture seule, `GET` uniquement)
//!
//! | Route | Réponse |
//! | --- | --- |
//! | `/` | petite page JSON qui liste les routes |
//! | `/api/v1/devices` | tous les appareils affichés (pas les masqués) |
//! | `/api/v1/devices/{clé}` | un appareil (clé courte, ou identifiant complet encodé) |
//! | `/api/v1/devices/{clé}/percent` | son pourcentage en texte brut (`82`) |
//! | `/api/v1/lowest` | l'appareil le plus bas |
//! | `/api/v1/lowest/percent` | son pourcentage en texte brut |
//!
//! Le texte brut sert aux outils qui ne savent pas lire du JSON (une touche
//! de Stream Deck, une mesure Rainmeter) : ils affichent la réponse telle
//! quelle.
//!
//! ## Sécurité
//!
//! - Rien ne s'écrit : aucune route ne modifie quoi que ce soit.
//! - Sans le réseau local, le serveur n'écoute que `127.0.0.1` et refuse
//!   toute requête dont l'en-tête `Host` n'est pas `localhost` ou
//!   `127.0.0.1` : une page web ne peut pas contourner la règle avec un
//!   nom de domaine qui pointe vers ton PC (« DNS rebinding »).
//! - Aucun en-tête CORS : un site ouvert dans ton navigateur ne peut pas
//!   lire les réponses.
//! - Avec le réseau local (Home Assistant sur un autre appareil), chaque
//!   requête doit porter le jeton : `Authorization: Bearer <jeton>` ou
//!   `?token=<jeton>`.

use crate::estimate::Estimate;
use crate::sources::{Device, DeviceKind};
use serde::Serialize;

/// Taille maximale d'une requête lue : une requête `GET` tient en quelques
/// centaines d'octets ; au-delà, on coupe.
pub const MAX_REQUEST_BYTES: usize = 8 * 1024;

/// Ce qu'on garde d'une requête.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// Chemin sans la partie `?…`, toujours encodé.
    pub path: String,
    /// Valeur du paramètre `token` de l'adresse, s'il y en a un.
    pub query_token: Option<String>,
    /// En-tête `Host`, en minuscules.
    pub host: Option<String>,
    /// Jeton de l'en-tête `Authorization: Bearer …`.
    pub bearer: Option<String>,
}

/// Lit la ligne de requête et les en-têtes. `None` : ce n'est pas du HTTP.
pub fn parse_request(raw: &str) -> Option<Request> {
    let mut lines = raw.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?;
    if !first.next()?.starts_with("HTTP/1.") {
        return None;
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query_token = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(k, _)| *k == "token")
        .map(|(_, v)| percent_decode(v));
    let mut request = Request {
        method,
        path: path.to_string(),
        query_token,
        ..Default::default()
    };
    // Les en-têtes s'arrêtent à la première ligne vide.
    for line in lines.take_while(|l| !l.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "host" => request.host = Some(value.to_ascii_lowercase()),
            "authorization" => {
                if let Some((scheme, token)) = value.split_once(' ') {
                    if scheme.eq_ignore_ascii_case("bearer") {
                        request.bearer = Some(token.trim().to_string());
                    }
                }
            }
            _ => {}
        }
    }
    Some(request)
}

/// Décode `%3A` → `:` et `+` → espace. Une séquence invalide reste telle quelle.
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Clé courte et stable d'un appareil, pour les adresses : les identifiants
/// Bluetooth contiennent des `\` et des `&`, pénibles à taper dans une URL.
/// Hachage FNV-1a 32 bits de l'identifiant, en 8 caractères hexadécimaux :
/// toujours le même d'un lancement à l'autre.
pub fn device_key(id: &str) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in id.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

/// Un appareil tel que l'API le décrit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiDevice {
    /// Clé courte pour les adresses (voir [`device_key`]).
    pub key: String,
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub source: &'static str,
    pub percent: u8,
    /// `null` quand la source ne sait pas le dire (Bluetooth).
    pub charging: Option<bool>,
    /// Seuil d'alerte de l'appareil (réglages).
    pub threshold: u8,
    /// Sous le seuil et pas en charge.
    pub low: bool,
    /// Temps restant à ton rythme, en minutes (voir `estimate.rs`).
    pub minutes_left: Option<u32>,
    /// Temps avant 100 %, pendant la charge.
    pub minutes_to_full: Option<u32>,
}

impl ApiDevice {
    pub fn new(device: &Device, threshold: u8, estimate: Estimate) -> Self {
        ApiDevice {
            key: device_key(&device.id),
            id: device.id.clone(),
            name: device.name.clone(),
            kind: device.kind,
            source: device.source,
            percent: device.percent,
            charging: device.charging,
            threshold,
            low: device.percent <= threshold && !device.is_charging(),
            minutes_left: estimate.minutes_left,
            minutes_to_full: estimate.minutes_to_full,
        }
    }
}

/// Ce que le serveur sait au moment de répondre.
pub struct Snapshot {
    pub version: &'static str,
    /// Secondes Unix de la réponse.
    pub now: u64,
    pub devices: Vec<ApiDevice>,
}

/// Règles d'accès du serveur en cours.
pub struct Access<'a> {
    /// Écoute aussi le réseau local : le jeton est alors obligatoire.
    pub lan: bool,
    pub token: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: String,
}

impl Response {
    fn json(status: u16, value: &impl Serialize) -> Self {
        Response {
            status,
            content_type: "application/json; charset=utf-8",
            body: serde_json::to_string_pretty(value).unwrap_or_default(),
        }
    }

    fn text(body: String) -> Self {
        Response {
            status: 200,
            content_type: "text/plain; charset=utf-8",
            body,
        }
    }

    fn error(status: u16, message: &str) -> Self {
        Self::json(status, &serde_json::json!({ "error": message }))
    }

    /// La réponse complète, prête à écrire sur la socket.
    pub fn to_http(&self) -> Vec<u8> {
        let reason = match self.status {
            200 => "OK",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            405 => "Method Not Allowed",
            _ => "Error",
        };
        let mut head = format!(
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
            self.status,
            self.content_type,
            self.body.len()
        );
        if self.status == 401 {
            head.push_str("WWW-Authenticate: Bearer realm=\"BatteryStack\"\r\n");
        }
        if self.status == 405 {
            head.push_str("Allow: GET\r\n");
        }
        head.push_str("\r\n");
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(self.body.as_bytes());
        bytes
    }
}

/// `Host` accepté quand on n'écoute que la machine : `localhost`,
/// `127.0.0.1` ou `[::1]`, avec ou sans port.
fn is_local_host(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    matches!(name, "localhost" | "127.0.0.1" | "::1")
}

/// Compare deux jetons sans s'arrêter au premier caractère différent
/// (le temps de réponse ne dit rien sur le jeton).
fn same_token(given: &str, expected: &str) -> bool {
    if given.len() != expected.len() || expected.is_empty() {
        return false;
    }
    given
        .bytes()
        .zip(expected.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Vérifie l'accès, puis choisit la réponse.
pub fn respond(request: &Request, access: &Access, snapshot: &Snapshot) -> Response {
    if access.lan {
        let token = request.bearer.as_deref().or(request.query_token.as_deref());
        if !token.is_some_and(|t| same_token(t, access.token)) {
            return Response::error(401, "missing or wrong token");
        }
    } else if !request.host.as_deref().is_some_and(is_local_host) {
        return Response::error(403, "only localhost is allowed");
    }
    if request.method != "GET" {
        return Response::error(405, "read-only API: use GET");
    }
    route(&request.path, snapshot)
}

fn route(path: &str, snapshot: &Snapshot) -> Response {
    let parts: Vec<&str> = path
        .trim_start_matches('/')
        .trim_end_matches('/')
        .split('/')
        .collect();
    match parts.as_slice() {
        [""] => Response::json(200, &index(snapshot)),
        ["api", "v1", "devices"] => Response::json(
            200,
            &serde_json::json!({
                "version": snapshot.version,
                "time": snapshot.now,
                "devices": snapshot.devices,
            }),
        ),
        ["api", "v1", "devices", key] => match find(snapshot, key) {
            Some(device) => Response::json(200, device),
            None => Response::error(404, "unknown device"),
        },
        ["api", "v1", "devices", key, "percent"] => match find(snapshot, key) {
            Some(device) => Response::text(device.percent.to_string()),
            None => Response::error(404, "unknown device"),
        },
        ["api", "v1", "lowest"] => match lowest(snapshot) {
            Some(device) => Response::json(200, device),
            None => Response::error(404, "no device connected"),
        },
        ["api", "v1", "lowest", "percent"] => match lowest(snapshot) {
            Some(device) => Response::text(device.percent.to_string()),
            None => Response::error(404, "no device connected"),
        },
        _ => Response::error(404, "unknown route, see /"),
    }
}

/// Un appareil par sa clé courte ou son identifiant complet (encodé).
fn find<'a>(snapshot: &'a Snapshot, key: &str) -> Option<&'a ApiDevice> {
    let decoded = percent_decode(key);
    snapshot
        .devices
        .iter()
        .find(|d| d.key == decoded || d.id == decoded)
}

/// L'appareil le plus bas, hors appareils en charge s'il y en a d'autres.
fn lowest(snapshot: &Snapshot) -> Option<&ApiDevice> {
    snapshot
        .devices
        .iter()
        .min_by_key(|d| (d.charging == Some(true), d.percent))
}

fn index(snapshot: &Snapshot) -> serde_json::Value {
    serde_json::json!({
        "name": "BatteryStack local API",
        "version": snapshot.version,
        "docs": "https://github.com/FreeZe060/BatteryStack/blob/main/docs/local-api.md",
        "routes": [
            "/api/v1/devices",
            "/api/v1/devices/{key}",
            "/api/v1/devices/{key}/percent",
            "/api/v1/lowest",
            "/api/v1/lowest/percent",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, percent: u8, charging: Option<bool>) -> Device {
        Device {
            id: id.into(),
            name: id.to_uppercase(),
            percent,
            source: "demo",
            kind: DeviceKind::Mouse,
            charging,
        }
    }

    fn snapshot() -> Snapshot {
        let devices = [
            device("demo:souris", 15, Some(false)),
            device("demo:casque", 64, None),
            device("bluetooth:BTHENUM\\{0000}&1", 5, Some(true)),
        ];
        Snapshot {
            version: "0.0.0",
            now: 1_700_000_000,
            devices: devices
                .iter()
                .map(|d| ApiDevice::new(d, 20, Estimate::default()))
                .collect(),
        }
    }

    fn local() -> Access<'static> {
        Access {
            lan: false,
            token: "secret",
        }
    }

    fn get(path: &str) -> Request {
        parse_request(&format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:22880\r\n\r\n"
        ))
        .unwrap()
    }

    #[test]
    fn lit_une_requete_get() {
        let r = parse_request(
            "GET /api/v1/devices?x=1&token=a%2Bb HTTP/1.1\r\nHost: LocalHost:22880\r\n\
             Authorization: Bearer abc\r\n\r\n",
        )
        .unwrap();
        assert_eq!(r.method, "GET");
        assert_eq!(r.path, "/api/v1/devices");
        assert_eq!(r.query_token.as_deref(), Some("a+b"));
        assert_eq!(r.host.as_deref(), Some("localhost:22880"));
        assert_eq!(r.bearer.as_deref(), Some("abc"));
    }

    #[test]
    fn refuse_ce_qui_n_est_pas_du_http() {
        assert_eq!(parse_request("bonjour"), None);
        assert_eq!(parse_request("GET / SSH-2.0\r\n\r\n"), None);
    }

    #[test]
    fn decode_les_adresses() {
        assert_eq!(percent_decode("demo%3Asouris"), "demo:souris");
        assert_eq!(percent_decode("a%5Cb%26c"), "a\\b&c");
        assert_eq!(percent_decode("cent%"), "cent%");
        assert_eq!(percent_decode("%zz"), "%zz");
    }

    #[test]
    fn la_cle_est_courte_et_stable() {
        let key = device_key("bluetooth:BTHENUM\\{0000}&1");
        assert_eq!(key.len(), 8);
        assert_eq!(key, device_key("bluetooth:BTHENUM\\{0000}&1"));
        assert_ne!(key, device_key("demo:souris"));
    }

    #[test]
    fn liste_les_appareils() {
        let r = respond(&get("/api/v1/devices"), &local(), &snapshot());
        assert_eq!(r.status, 200);
        let json: serde_json::Value = serde_json::from_str(&r.body).unwrap();
        assert_eq!(json["devices"].as_array().unwrap().len(), 3);
        assert_eq!(json["devices"][0]["percent"], 15);
        assert_eq!(json["devices"][0]["low"], true);
        assert_eq!(json["devices"][1]["charging"], serde_json::Value::Null);
        assert_eq!(json["devices"][1]["minutesLeft"], serde_json::Value::Null);
    }

    #[test]
    fn un_appareil_en_charge_n_est_pas_faible() {
        let s = snapshot();
        assert!(!s.devices[2].low);
    }

    #[test]
    fn un_appareil_par_cle_ou_par_identifiant() {
        let key = device_key("demo:casque");
        let r = respond(
            &get(&format!("/api/v1/devices/{key}")),
            &local(),
            &snapshot(),
        );
        assert!(r.body.contains("\"DEMO:CASQUE\""));
        let r = respond(
            &get("/api/v1/devices/demo%3Acasque/percent"),
            &local(),
            &snapshot(),
        );
        assert_eq!((r.status, r.body.as_str()), (200, "64"));
        let r = respond(&get("/api/v1/devices/inconnu"), &local(), &snapshot());
        assert_eq!(r.status, 404);
    }

    #[test]
    fn le_plus_bas_ignore_ceux_qui_chargent() {
        let r = respond(&get("/api/v1/lowest/percent"), &local(), &snapshot());
        assert_eq!(r.body, "15");
        let empty = Snapshot {
            devices: vec![],
            ..snapshot()
        };
        assert_eq!(
            respond(&get("/api/v1/lowest"), &local(), &empty).status,
            404
        );
    }

    #[test]
    fn en_local_seul_localhost_est_accepte() {
        let evil =
            parse_request("GET /api/v1/devices HTTP/1.1\r\nHost: evil.example:22880\r\n\r\n")
                .unwrap();
        assert_eq!(respond(&evil, &local(), &snapshot()).status, 403);
        let no_host = parse_request("GET / HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(respond(&no_host, &local(), &snapshot()).status, 403);
        let v6 = parse_request("GET / HTTP/1.1\r\nHost: [::1]:22880\r\n\r\n").unwrap();
        assert_eq!(respond(&v6, &local(), &snapshot()).status, 200);
    }

    #[test]
    fn sur_le_reseau_le_jeton_est_obligatoire() {
        let lan = Access {
            lan: true,
            token: "secret",
        };
        let raw = |extra: &str, path: &str| {
            parse_request(&format!(
                "GET {path} HTTP/1.1\r\nHost: 192.168.1.20:22880\r\n{extra}\r\n"
            ))
            .unwrap()
        };
        assert_eq!(respond(&raw("", "/"), &lan, &snapshot()).status, 401);
        assert_eq!(
            respond(
                &raw("Authorization: Bearer faux\r\n", "/"),
                &lan,
                &snapshot()
            )
            .status,
            401
        );
        assert_eq!(
            respond(
                &raw("Authorization: Bearer secret\r\n", "/"),
                &lan,
                &snapshot()
            )
            .status,
            200
        );
        assert_eq!(
            respond(&raw("", "/?token=secret"), &lan, &snapshot()).status,
            200
        );
    }

    #[test]
    fn lecture_seule() {
        let post =
            parse_request("POST /api/v1/devices HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let r = respond(&post, &local(), &snapshot());
        assert_eq!(r.status, 405);
        assert!(String::from_utf8(r.to_http())
            .unwrap()
            .contains("Allow: GET"));
    }

    #[test]
    fn la_reponse_http_est_complete() {
        let r = respond(&get("/api/v1/lowest/percent"), &local(), &snapshot());
        let http = String::from_utf8(r.to_http()).unwrap();
        assert!(http.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(http.contains("Content-Length: 2\r\n"));
        assert!(http.contains("Connection: close\r\n"));
        assert!(!http.contains("Access-Control-Allow-Origin"));
        assert!(http.ends_with("\r\n\r\n15"));
    }
}
