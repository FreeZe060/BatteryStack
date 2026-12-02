// Script exécuté par Cargo avant la compilation.
// tauri-build lit tauri.conf.json, génère le code de configuration
// et, sous Windows, intègre l'icône et le manifeste dans le .exe.
fn main() {
    tauri_build::build()
}
