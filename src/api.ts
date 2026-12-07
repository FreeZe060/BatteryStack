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

/**
 * Un appareil déjà vu, connecté ou non (voir src-tauri/src/known.rs).
 * Pour un appareil déconnecté, `percent` et `charging` sont ceux de la
 * dernière lecture, faite à `lastSeen`.
 */
export type KnownDevice = Device & {
  /** Secondes Unix. */
  firstSeen: number;
  lastSeen: number;
  connected: boolean;
};

/** Écrans de la fenêtre de réglages. */
export type View = "reglages" | "appareils" | "diagnostic";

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
  /** Notification du dimanche soir qui résume la semaine. */
  weeklyReport: boolean;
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

/** Un mois du registre de santé (voir src-tauri/src/health.rs). */
export type HealthMonth = {
  /** « 2026-12 ». */
  month: string;
  /** Autonomie par charge complète, en heures ; null si peu d'usage ce mois-là. */
  hoursPerCharge: number | null;
  usedHours: number;
};

/** Santé de la batterie d'un appareil, mois après mois. */
export type HealthView = {
  /** Du plus ancien au plus récent. */
  months: HealthMonth[];
  /** Santé en % (dernier mois mesuré ÷ meilleur) ; null avant deux mois mesurés. */
  health: number | null;
  bestHours: number | null;
  latestHours: number | null;
};

export const getHealth = () => invoke<Record<string, HealthView>>("get_health");
/** Un mois du bilan énergie (voir src-tauri/src/energy.rs). */
export type EnergyMonth = {
  /** « 2026-12 ». */
  month: string;
  charges: number;
  /** Électricité tirée de la prise, en Wh (estimation). */
  wh: number;
};

/** Bilan énergie d'un appareil : recharges, électricité, habitudes de charge. */
export type EnergyView = {
  /** Du plus ancien au plus récent. */
  months: EnergyMonth[];
  /** Capacité typique retenue pour ce type d'appareil, en Wh. */
  capacityWh: number;
  /** Moyennes des 3 derniers mois ; null avant une semaine observée. */
  chargesPerMonth: number | null;
  cyclesPerMonth: number | null;
  /** Part des recharges faites à 10 % ou moins (0 à 1). */
  deepShare: number | null;
  /** Heures branché à 100 %, en moyenne par recharge. */
  fullHoursPerCharge: number | null;
  /** Durée de vie estimée à ce rythme, en années : avec tes habitudes, puis sans les mauvaises. */
  lifeYears: number | null;
  idealLifeYears: number | null;
};

export const getEnergy = () => invoke<Record<string, EnergyView>>("get_energy");

/** Temps restant appris sur l'historique (voir src-tauri/src/estimate.rs), en minutes arrondies. */
export type Estimate = {
  /** Avant 0 %, à ton rythme ; absent en charge ou sans assez de mesures. */
  minutesLeft: number | null;
  /** Avant 100 %, pendant la charge. */
  minutesToFull: number | null;
};

/** Temps restant des appareils connectés ; un appareil sans estimation n'y est pas. */
export const getEstimates = () => invoke<Record<string, Estimate>>("get_estimates");

/** La semaine d'un appareil (voir src-tauri/src/report.rs). */
export type DeviceWeek = {
  id: string;
  /** Heures où l'appareil était allumé. */
  usedHours: number;
  /** Jours (du calendrier) qu'une charge complète a tenu ; null sans assez de mesures. */
  daysPerCharge: number | null;
  charges: number;
};

/** Les appareils qui ont servi cette semaine, du plus utilisé au moins utilisé. */
export const getWeekReport = () => invoke<DeviceWeek[]>("get_week_report");

/** Tous les appareils déjà vus, connectés d'abord. */
export const getKnownDevices = () => invoke<KnownDevice[]>("get_known_devices");
/** Oublie un appareil déconnecté ; renvoie la liste à jour. */
export const forgetDevice = (id: string) => invoke<KnownDevice[]>("forget_device", { id });

/** Le menu du tray demande un écran précis alors que la fenêtre est déjà ouverte. */
export const onShowView = (cb: (view: View) => void): Promise<UnlistenFn> =>
  listen<View>("show-view", (event) => cb(event.payload));

/** Appelé après chaque lecture des batteries par le thread Rust. */
export const onDevicesUpdated = (cb: (devices: Device[]) => void): Promise<UnlistenFn> =>
  listen<Device[]>("devices-updated", (event) => cb(event.payload));

/**
 * Un appareil branché que BatteryStack ne sait pas encore lire (voir
 * src-tauri/src/contribute.rs). `report` est le texte exact envoyé dans
 * l'issue GitHub, montré avant l'envoi.
 */
export type UnknownDevice = {
  /** « 1532:00c1 » (VID:PID). */
  key: string;
  name: string;
  manufacturer: string | null;
  kind: DeviceKind;
  /** Probablement un casque, une souris ou une manette sans fil : montré d'office. */
  likely: boolean;
  report: string;
  issueUrl: string;
};

/** Liste les appareils branchés non reconnus. Rien n'est envoyé. */
export const scanUnknownDevices = () => invoke<UnknownDevice[]>("scan_unknown_devices");
/** Ouvre l'issue préremplie dans le navigateur (seulement sur le dépôt). */
export const openDeviceReport = (url: string) => invoke<void>("open_device_report", { url });

// ---------------------------------------------------------------------------
// Diagnostic (src-tauri/src/diagnostic/)
// ---------------------------------------------------------------------------

/** Verdict sur la connexion : `learning` tant qu'il y a trop peu de lectures. */
export type Quality = "learning" | "good" | "fair" | "poor";

/** Qualité de connexion d'un appareil, mesurée depuis le lancement de l'appli. */
export type LinkEntry = {
  id: string;
  name: string;
  kind: DeviceKind;
  connected: boolean;
  /** Faux pour le Bluetooth et les manettes Xbox, lus dans Windows. */
  timed: boolean;
  medianMs: number | null;
  p90Ms: number | null;
  bestMs: number | null;
  /** Derniers temps de réponse, du plus ancien au plus récent. */
  recentMs: number[];
  /** Décrochages des dernières 24 h. */
  drops: number;
  /** Secondes Unix. */
  lastDrop: number | null;
  misses: number;
  reads: number;
  slow: boolean;
  jittery: boolean;
  quality: Quality;
};

export type Wifi = { channel: number; band: "ghz24" | "ghz5" | "unknown" };

/** Un conseil ; le texte est dans src/i18n.ts (`diagnostic.advice`). */
export type Advice =
  | { code: "wifi24"; channel: number; devices: string[] }
  | { code: "closer"; devices: string[]; slowOnly: boolean }
  | { code: "wifi24Calm"; channel: number }
  | { code: "stable" }
  | { code: "learning" };

export type Diagnostic = {
  /** Début des mesures (secondes Unix). */
  since: number | null;
  intervalSecs: number;
  links: LinkEntry[];
  /** `null` : pas de Wi-Fi connecté (câble Ethernet). */
  wifi: Wifi | null;
  overall: Quality;
  advice: Advice[];
};

export const getDiagnostic = () => invoke<Diagnostic>("get_diagnostic");
