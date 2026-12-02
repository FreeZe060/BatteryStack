// En release, on compile une appli « fenêtrée » : pas de console noire au lancement.
// En debug (`npm run tauri dev`), on garde la console pour voir les logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    battery_stack_lib::run()
}
