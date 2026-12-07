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
/** « bienvenue » et « recap » : découverte au premier lancement (src/Onboarding.tsx). */
export type View = "reglages" | "appareils" | "bienvenue" | "recap";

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
  /** Prévenir quand un appareil se vide bien plus vite que d'habitude. */
  notifyAnomaly: boolean;
  /** Date d'achat et garantie de certains appareils : identifiant → achat. */
  purchases: Record<string, Purchase>;
};

/** Achat d'un appareil (voir src-tauri/src/warranty.rs). */
export type Purchase = {
  /** « 2025-11-28 ». */
  date: string;
  warrantyMonths: number;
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
  /** Prévision de fin de vie ; null avant trois mois mesurés. */
  forecast: HealthForecast | null;
};

/** Tendance de l'autonomie prolongée jusqu'à 70 % de la meilleure. */
export type HealthForecast = {
  /** Points de santé perdus par an à ce rythme (0 : elle ne s'use pas). */
  lossPerYear: number;
  /** « 2028-03 » : mois du passage sous 70 % ; null si pas d'usure ou pas avant 10 ans. */
  belowMonth: string | null;
  alreadyBelow: boolean;
};

export const getHealth = () => invoke<Record<string, HealthView>>("get_health");

/** État de la garantie d'un appareil dont on connaît la date d'achat. */
export type WarrantyView = {
  /** Dernier jour de garantie, « 2027-11-28 ». */
  endDate: string;
  /** Jours restants ; négatif quand elle est terminée. */
  daysLeft: number;
  expectedHealth: number;
  health: number | null;
  /** Usure anormale pour l'âge ; null tant que la santé est inconnue. */
  abnormal: boolean | null;
  /** Dans les 60 derniers jours avec une usure anormale. */
  actNow: boolean;
};

export const getWarranties = () => invoke<Record<string, WarrantyView>>("get_warranties");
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

/** Cause probable d'une décharge inhabituelle (voir src-tauri/src/anomaly.rs). */
export type AnomalyCause = "usage" | "software" | "battery";

/** Un appareil qui se vide bien plus vite que d'habitude. */
export type Anomaly = {
  /** Combien de fois plus vite que d'habitude (« 2,5 »). */
  ratio: number;
  /** Vitesses en % par heure. */
  recentRate: number;
  usualRate: number;
  cause: AnomalyCause;
};

/** Décharges inhabituelles des appareils connectés, par identifiant. */
export const getAnomalies = () => invoke<Record<string, Anomaly>>("get_anomalies");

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

/** Récap d'un appareil après l'observation (voir src-tauri/src/onboarding.rs). */
export type DeviceRecap = {
  id: string;
  name: string;
  kind: DeviceKind;
  /** Heures allumé par jour, en moyenne. */
  hoursPerDay: number;
  /** Durée de la session type, en minutes arrondies ; null avant deux sessions. */
  sessionMinutes: number | null;
  /** Ce que coûte une session type, en %. */
  sessionCost: number | null;
  /** Vitesse de décharge, en % par heure. */
  drainPerHour: number | null;
  sessions: number;
  /** Seuil proposé ; null sans assez de mesures. */
  suggested: number | null;
  /** Le seuil proposé a été posé (l'appareil n'avait pas le sien). */
  applied: boolean;
  /** Seuil que l'utilisateur avait déjà choisi, laissé tel quel. */
  kept: number | null;
  reason: "sessions" | "pace" | "notEnoughData";
};

/** Découverte : bienvenue, observation de 3 jours, récap. */
export type Onboarding = {
  stage: "learning" | "ready" | "done";
  /** Secondes Unix. */
  startedAt: number;
  endsAt: number;
  readyAt: number | null;
  welcomed: boolean;
  learnDays: number;
  recap: DeviceRecap[];
};

export const getOnboarding = () => invoke<Onboarding>("get_onboarding");
/** Écran de bienvenue lu ; `skip` arrête la découverte (seuils réglés à la main). */
export const onboardingWelcome = (skip: boolean) =>
  invoke<Onboarding>("onboarding_welcome", { skip });
/** Récap lu : découverte terminée. */
export const onboardingFinish = () => invoke<Onboarding>("onboarding_finish");
/** Relance la découverte sur l'historique déjà là. */
export const onboardingRestart = () => invoke<Onboarding>("onboarding_restart");
/** La découverte a changé d'étape (récap prêt). */
export const onOnboardingUpdated = (cb: () => void): Promise<UnlistenFn> =>
  listen("onboarding-updated", () => cb());

/** Une appli qui a ouvert le micro (voir src-tauri/src/mic.rs). */
export type MicApp = {
  /** Nom de l'exécutable en minuscules : « discord ». */
  key: string;
  name: string;
  /** Enregistre en ce moment. */
  active: boolean;
  muted: boolean;
};

export type MicStatus = {
  available: boolean;
  /** Micro par défaut de Windows. */
  device: string | null;
  /** Tous les micros coupés. */
  muted: boolean;
  apps: MicApp[];
};

export const getMicStatus = () => invoke<MicStatus>("mic_status");
/** Coupe ou rétablit tous les micros ; renvoie l'état à jour. */
export const setMicMuted = (muted: boolean) => invoke<MicStatus>("mic_set_all", { muted });
/** Coupe ou rétablit le micro d'une seule appli. */
export const setAppMicMuted = (key: string, muted: boolean) =>
  invoke<MicStatus>("mic_set_app", { key, muted });

/** Appareil montré par la pop-up de survol (voir src-tauri/src/peek.rs). */
export const getPeekDevice = () => invoke<string | null>("peek_device");
/** La pop-up survole un autre appareil. */
export const onPeekDevice = (cb: (id: string) => void): Promise<UnlistenFn> =>
  listen<string>("peek-device", (event) => cb(event.payload));
/** La pop-up vient d'être cachée (la souris est partie). */
export const onPeekHidden = (cb: () => void): Promise<UnlistenFn> =>
  listen<null>("peek-hidden", () => cb());
/** Hauteur du contenu, pour que Rust ajuste la fenêtre. */
export const fitPeek = (height: number) => invoke<void>("peek_fit", { height });
