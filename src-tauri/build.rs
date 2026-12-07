// Script exécuté par Cargo avant la compilation.
// tauri-build lit tauri.conf.json, génère le code de configuration
// et, sous Windows, intègre l'icône et le manifeste dans le .exe.
//
// Le manifeste est le nôtre (windows-app-manifest.xml) : il ajoute à celui
// de Tauri la compatibilité Windows 8+, nécessaire au widget de la barre
// des tâches (fenêtre enfant « en couches »).
fn main() {
    println!("cargo:rerun-if-changed=windows-app-manifest.xml");
    let windows = tauri_build::WindowsAttributes::new()
        .app_manifest(include_str!("windows-app-manifest.xml"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("échec de tauri-build");
}
