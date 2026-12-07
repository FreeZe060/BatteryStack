// Comparateur d'autonomie : la synthèse des mesures partagées par les
// utilisateurs (voir scripts/autonomy.mjs et src-tauri/src/compare.rs).
//
// La synthèse est un fichier statique publié avec le site sur GitHub Pages.
// On ne le télécharge que quand l'écran « Comparer » s'ouvre, et on le garde
// en cache pour l'afficher hors ligne. Fonctions pures sauf `loadAutonomy`.
import type { DeviceKind, HealthView } from "./api";

export const AUTONOMY_URL = "https://freeze060.github.io/BatteryStack/data/autonomy.json";
/** En dessous, la médiane d'un modèle est encore fragile : on le dit. */
export const FEW_REPORTS = 3;

const CACHE_KEY = "autonomy-cache";
/** Une synthèse plus récente que ça n'est pas retéléchargée. */
const FRESH_MS = 60 * 60 * 1000;
const POOLED_MONTHS = 3;

/** Un modèle de la synthèse (format v1 de scripts/autonomy.mjs). */
export type ModelStats = {
  key: string;
  name: string;
  kind: DeviceKind;
  /** Nombre d'utilisateurs qui l'ont mesuré. */
  reports: number;
  /** Heures par charge complète. */
  median: number;
  p25: number;
  p75: number;
  min: number;
  max: number;
  /** Santé médiane en %, si connue. */
  health: number | null;
  usedHours: number;
};

export type AutonomyData = {
  version: number;
  /** ISO 8601. */
  updated: string;
  contributors: number;
  models: ModelStats[];
};

export type Loaded = {
  data: AutonomyData;
  /** Synthèse tirée du cache parce que le réseau a échoué. */
  offline: boolean;
};

/**
 * Clé d'un modèle : minuscules, sans accents, lettres et chiffres séparés
 * par une espace. Même règle que `modelKey` dans scripts/autonomy.mjs.
 */
export function modelKey(name: string): string {
  return name
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

/**
 * Autonomie par charge sur les trois derniers mois mesurés, additionnés
 * comme le fait `compare::share_for` côté Rust : c'est le chiffre partagé.
 */
export function myHours(view: HealthView | undefined): number | null {
  if (!view) return null;
  const measured = view.months.filter((m) => m.hoursPerCharge !== null).slice(-POOLED_MONTHS);
  if (measured.length === 0) return null;
  const used = measured.reduce((sum, m) => sum + m.usedHours, 0);
  const charges = measured.reduce((sum, m) => sum + m.usedHours / m.hoursPerCharge!, 0);
  return charges > 0 ? used / charges : null;
}

/** Garde ce qui ressemble à une synthèse v1, sans faire confiance au réseau. */
export function parseAutonomy(json: unknown): AutonomyData | null {
  if (!json || typeof json !== "object") return null;
  const data = json as Partial<AutonomyData>;
  if (data.version !== 1 || !Array.isArray(data.models)) return null;
  const models = data.models.filter(
    (m): m is ModelStats =>
      !!m &&
      typeof m.key === "string" &&
      typeof m.name === "string" &&
      typeof m.median === "number" &&
      typeof m.p25 === "number" &&
      typeof m.p75 === "number" &&
      typeof m.reports === "number",
  );
  return {
    version: 1,
    updated: typeof data.updated === "string" ? data.updated : "",
    contributors: typeof data.contributors === "number" ? data.contributors : 0,
    models,
  };
}

/** Les modèles d'un type (ou tous), filtrés par la recherche, les plus endurants d'abord. */
export function rank(models: ModelStats[], kind: DeviceKind | "all", query: string): ModelStats[] {
  const words = modelKey(query).split(" ").filter(Boolean);
  return models
    .filter((m) => kind === "all" || m.kind === kind)
    .filter((m) => words.every((w) => m.key.includes(w)))
    .sort((a, b) => b.median - a.median || b.reports - a.reports || a.name.localeCompare(b.name));
}

/** Position en % sur une échelle de 0 à `top` heures. */
export const along = (hours: number, top: number) =>
  Math.max(0, Math.min(100, (hours / Math.max(top, 1)) * 100));

/** Haut d'échelle commun à une liste : un peu au-delà du plus grand p75, arrondi. */
export function scaleTop(models: ModelStats[], mine: (number | null)[] = []): number {
  const top = Math.max(1, ...models.map((m) => m.p75), ...mine.filter((h): h is number => h !== null));
  const step = top > 100 ? 50 : top > 40 ? 10 : 5;
  return Math.ceil((top * 1.08) / step) * step;
}

type Cached = { at: number; data: AutonomyData };

function readCache(): Cached | null {
  try {
    const raw = localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const cached = JSON.parse(raw) as Cached;
    const data = parseAutonomy(cached.data);
    return data && typeof cached.at === "number" ? { at: cached.at, data } : null;
  } catch {
    return null;
  }
}

/**
 * Télécharge la synthèse (ou la reprend du cache si elle a moins d'une heure).
 * Réseau en échec : la dernière synthèse en cache, marquée hors ligne ;
 * sans cache, l'erreur remonte.
 */
export async function loadAutonomy(force = false): Promise<Loaded> {
  const cached = readCache();
  if (!force && cached && Date.now() - cached.at < FRESH_MS) {
    return { data: cached.data, offline: false };
  }
  try {
    const response = await fetch(AUTONOMY_URL, { cache: "no-cache" });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const data = parseAutonomy(await response.json());
    if (!data) throw new Error("format inconnu");
    try {
      localStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), data }));
    } catch {
      // Stockage plein ou interdit : tant pis pour le cache.
    }
    return { data, offline: false };
  } catch (error) {
    if (cached) return { data: cached.data, offline: true };
    throw error;
  }
}

const SHARED_KEY = "autonomy-shared";

/** Appareils déjà partagés depuis cette fenêtre : identifiant → date (ms). */
export function sharedOn(): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(SHARED_KEY) ?? "{}") as Record<string, number>;
  } catch {
    return {};
  }
}

export function rememberShared(id: string) {
  try {
    localStorage.setItem(SHARED_KEY, JSON.stringify({ ...sharedOn(), [id]: Date.now() }));
  } catch {
    // Sans stockage, le bouton reste simplement « Partager ».
  }
}
