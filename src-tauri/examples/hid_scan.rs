//! Outil de diagnostic HID : liste les périphériques USB HID (dongles,
//! souris, casques…) et essaie la commande batterie Razer sur chaque
//! périphérique Razer trouvé.
//!
//! Lancement (dans `src-tauri/`) :
//!     cargo run --example hid_scan
//!
//! Copie la sortie quand un appareil n'est pas détecté : elle donne
//! l'identifiant fabricant (VID), produit (PID) et la collection qui répond.

#[cfg(windows)]
fn main() {
    use battery_stack_lib::sources::razer::{hid, model_for, protocol, RAZER_VID};
    use hidapi::HidApi;

    let api = match HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            eprintln!("Impossible d'initialiser le HID : {e}");
            return;
        }
    };

    println!("Périphériques HID (VID:PID  usage_page:usage  interface  nom) :\n");
    let mut seen = std::collections::HashSet::new();
    for info in api.device_list() {
        let line = format!(
            "{:04x}:{:04x}  {:04x}:{:04x}  if {:>2}  {} {}",
            info.vendor_id(),
            info.product_id(),
            info.usage_page(),
            info.usage(),
            info.interface_number(),
            info.manufacturer_string().unwrap_or("?"),
            info.product_string().unwrap_or("?"),
        );
        if seen.insert(line.clone()) {
            println!("{line}");
        }
    }

    println!("\nTest de la commande batterie Razer :\n");
    let razer: Vec<_> = api
        .device_list()
        .filter(|i| i.vendor_id() == RAZER_VID)
        .collect();
    if razer.is_empty() {
        println!("Aucun périphérique Razer (VID 1532) trouvé.");
        return;
    }
    for info in razer {
        let known = model_for(info.product_id())
            .map(|m| m.name)
            .unwrap_or("modèle inconnu");
        let Ok(handle) = api.open_path(info.path()) else {
            println!(
                "{:04x} if {} usage {:04x}:{:04x} ({known}) : ouverture refusée",
                info.product_id(),
                info.interface_number(),
                info.usage_page(),
                info.usage()
            );
            continue;
        };
        // On essaie les identifiants de transaction courants chez Razer.
        for transaction_id in [0x1f, 0x3f, 0xff] {
            let result = hid::query(&handle, transaction_id, protocol::GET_BATTERY);
            println!(
                "{:04x} if {} usage {:04x}:{:04x} ({known}) transaction {:#04x} : {}",
                info.product_id(),
                info.interface_number(),
                info.usage_page(),
                info.usage(),
                transaction_id,
                match result {
                    Some(args) => format!(
                        "OK, {} % (octet brut {})",
                        protocol::battery_percent(&args),
                        args[1]
                    ),
                    None => "pas de réponse valide".to_string(),
                }
            );
        }
    }
}

#[cfg(not(windows))]
fn main() {
    println!("Cet outil ne fonctionne que sous Windows.");
}
