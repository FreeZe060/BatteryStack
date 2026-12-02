// Calculs sur l'historique de batterie (7 jours), pour les phrases affichées
// sous la courbe. Fonctions pures : elles ne font que lire les points.
import type { Sample } from "./api";

const HOUR = 3600;
const DAY = 24 * HOUR;

/** Un point de la courbe, avec des noms plutôt que des indices. */
export type Point = { t: number; percent: number; charging: boolean };

export const toPoints = (samples: Sample[]): Point[] =>
  samples.map(([t, percent, charging]) => ({ t, percent, charging: charging === 1 }));

/**
 * Vitesse de décharge pendant l'utilisation, en % par heure.
 * On ne compte que les baisses entre deux points proches (moins de 2 h
 * d'écart, hors charge) : les nuits où l'appareil dort ne font pas baisser
 * la moyenne.
 */
export function drainPerHour(points: Point[], from = -Infinity, to = Infinity): number | null {
  let dropped = 0;
  let seconds = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    if (a.t < from || b.t > to) continue;
    const dt = b.t - a.t;
    if (a.charging || b.charging || dt <= 0 || dt > 2 * HOUR) continue;
    if (b.percent < a.percent) {
      dropped += a.percent - b.percent;
      seconds += dt;
    }
  }
  // Trop peu de données pour une moyenne honnête.
  if (seconds < 2 * HOUR || dropped < 5) return null;
  return dropped / (seconds / HOUR);
}

/** Nombre de fois où l'appareil a été mis en charge. */
export function chargeCount(points: Point[]): number {
  let count = 0;
  for (let i = 1; i < points.length; i++) {
    if (points[i].charging && !points[i - 1].charging) count++;
  }
  return count;
}

/** Plages de temps pendant lesquelles l'appareil chargeait. */
export function chargingRanges(points: Point[]): [number, number][] {
  const ranges: [number, number][] = [];
  let start: number | null = null;
  for (const p of points) {
    if (p.charging && start === null) start = p.t;
    if (!p.charging && start !== null) {
      ranges.push([start, p.t]);
      start = null;
    }
  }
  if (start !== null && points.length) ranges.push([start, points[points.length - 1].t]);
  return ranges;
}

export type Wear = "stable" | "faster" | "slower" | "unknown";

/**
 * Compare la décharge du début et de la fin de la semaine. Une batterie qui
 * s'use se vide de plus en plus vite pour le même usage. Sur 7 jours, c'est
 * un indice, pas un diagnostic : on ne parle que d'un écart d'au moins 20 %.
 */
export function wearTrend(points: Point[], now: number): { trend: Wear; ratio: number } {
  const middle = now - 3.5 * DAY;
  const before = drainPerHour(points, -Infinity, middle);
  const after = drainPerHour(points, middle, Infinity);
  if (before === null || after === null) return { trend: "unknown", ratio: 1 };
  const ratio = after / before;
  if (ratio >= 1.2) return { trend: "faster", ratio };
  if (ratio <= 0.8) return { trend: "slower", ratio };
  return { trend: "stable", ratio };
}

/** « 14 h », « 2 j 5 h » : une durée en heures, arrondie pour être lue d'un coup d'œil. */
export function formatHours(hours: number): string {
  if (hours < 1) return "moins d'1 h";
  if (hours < 24) return `${Math.round(hours)} h`;
  const days = Math.floor(hours / 24);
  const rest = Math.round(hours - days * 24);
  return rest === 0 ? `${days} j` : `${days} j ${rest} h`;
}
