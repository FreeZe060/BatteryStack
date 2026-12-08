// Données lues par App.tsx et partagées par tous les écrans de la fenêtre.
import type {
  Anomaly,
  Device,
  DeviceWeek,
  EnergyView,
  Estimate,
  HealthView,
  KnownDevice,
  RecordsReport,
  Sample,
  Settings,
  WarrantyView,
} from "../api";

export type AppData = {
  /** Appareils lus à la dernière lecture (connectés). */
  devices: Device[];
  /** Tous les appareils déjà vus, connectés d'abord. */
  known: KnownDevice[];
  settings: Settings;
  history: Record<string, Sample[]>;
  health: Record<string, HealthView>;
  warranties: Record<string, WarrantyView>;
  energy: Record<string, EnergyView>;
  estimates: Record<string, Estimate>;
  anomalies: Record<string, Anomaly>;
  weeks: DeviceWeek[];
  records: RecordsReport;
  /** Heure de référence des « vu il y a… », avancée chaque minute. */
  now: Date;
};

/** Seuil d'alerte qui s'applique à un appareil (le sien, sinon le général). */
export const thresholdOf = (settings: Settings, id: string) =>
  settings.deviceThresholds[id] ?? settings.lowBatteryThreshold;
