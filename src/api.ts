// Pont entre React et le cœur Rust.
// Les noms des commandes correspondent aux fonctions `#[tauri::command]` de src-tauri/src/lib.rs,
// et les types aux structs Rust (en camelCase grâce à `#[serde(rename_all = "camelCase")]`).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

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
  hiddenDevices: string[];
  taskbarWidget: boolean;
};

export const getSettings = () => invoke<Settings>("get_settings");
export const saveSettings = (settings: Settings) => invoke<Settings>("save_settings", { settings });
export const getDevices = () => invoke<Device[]>("get_devices");
export const refresh = () => invoke<void>("refresh");

/** Appelé après chaque lecture des batteries par le thread Rust. */
export const onDevicesUpdated = (cb: (devices: Device[]) => void): Promise<UnlistenFn> =>
  listen<Device[]>("devices-updated", (event) => cb(event.payload));
