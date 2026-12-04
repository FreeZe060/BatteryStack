// Pont entre React et le cœur Rust.
// Les noms des commandes correspondent aux fonctions `#[tauri::command]` de src-tauri/src/lib.rs,
// et les types aux structs Rust (en camelCase grâce à `#[serde(rename_all = "camelCase")]`).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { LanguageChoice } from "./i18n";

export type DeviceKind = "headset" | "mouse" | "keyboard" | "controller" | "other";

export type Device = {
  id: string;
  name: string;
  percent: number;
  source: string;
  kind: DeviceKind;
  /** `null` quand la source ne sait pas dire si l'appareil charge (Bluetooth). */
  charging: boolean | null;
};

export type Settings = {
  pollIntervalSecs: number;
  lowBatteryThreshold: number;
  /** Seuils propres à certains appareils : identifiant → pourcentage. */
  deviceThresholds: Record<string, number>;
  notifyLowBattery: boolean;
  notifyFullCharge: boolean;
  /** Mode jeu : notifications retenues tant qu'une appli est en plein écran. */
  quietInFullscreen: boolean;
  hiddenDevices: string[];
  /** Raccourci global du résumé, ex. « Ctrl+Alt+B ». Vide : désactivé. */
  summaryShortcut: string;
  taskbarWidget: boolean;
  /** Langue de l'interface : « auto » suit Windows (voir src/i18n.ts). */
  language: LanguageChoice;
};

/** Un point d'historique : `[horodatage Unix en s, pourcentage, 1 si en charge]`. */
export type Sample = [number, number, number];

export const getSettings = () => invoke<Settings>("get_settings");
export const saveSettings = (settings: Settings) => invoke<Settings>("save_settings", { settings });
export const getDevices = () => invoke<Device[]>("get_devices");
export const refresh = () => invoke<void>("refresh");
/** Lancement au démarrage de Windows (lu dans le registre). */
export const getAutostart = () => invoke<boolean>("get_autostart");
/** Coche ou décoche le lancement au démarrage ; renvoie l'état réel. */
export const setAutostart = (enabled: boolean) => invoke<boolean>("set_autostart", { enabled });
/** Historique des 7 derniers jours, par identifiant d'appareil. */
export const getHistory = () => invoke<Record<string, Sample[]>>("get_history");

/** Appelé après chaque lecture des batteries par le thread Rust. */
export const onDevicesUpdated = (cb: (devices: Device[]) => void): Promise<UnlistenFn> =>
  listen<Device[]>("devices-updated", (event) => cb(event.payload));
