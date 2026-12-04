// Petits calculs autour des appareils déjà vus (voir src-tauri/src/known.rs).
// Fonctions pures : faciles à relire et à tester.
import type { KnownDevice } from "./api";

const time = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit" });
const weekday = new Intl.DateTimeFormat("fr-FR", { weekday: "long" });
const day = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short" });
const dayYear = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short", year: "numeric" });

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();

/**
 * Depuis quand on n'a plus vu l'appareil, en français courant :
 * « à l'instant », « il y a 12 min », « il y a 3 h », « hier à 18:04 »,
 * « lundi à 09:30 », « le 2 déc. ».
 */
export function seenAgo(lastSeen: number, now: Date = new Date()): string {
  const seen = new Date(lastSeen * 1000);
  const seconds = Math.max(0, (now.getTime() - seen.getTime()) / 1000);
  if (seconds < 60) return "à l'instant";
  if (seconds < 3600) return `il y a ${Math.floor(seconds / 60)} min`;
  const days = Math.round((startOfDay(now) - startOfDay(seen)) / 86_400_000);
  if (days === 0) return `il y a ${Math.floor(seconds / 3600)} h`;
  if (days === 1) return `hier à ${time.format(seen)}`;
  if (days < 7) return `${weekday.format(seen)} à ${time.format(seen)}`;
  const format = seen.getFullYear() === now.getFullYear() ? day : dayYear;
  return `le ${format.format(seen)}`;
}

/** Sépare les appareils connectés des autres, sans changer leur ordre. */
export function splitByPresence(devices: KnownDevice[]) {
  return {
    connected: devices.filter((d) => d.connected),
    away: devices.filter((d) => !d.connected),
  };
}

/** « 2 connectés, 3 non connectés » sous le titre de l'écran. */
export function presenceSummary(connected: number, away: number): string {
  const c = connected === 0 ? "Aucun connecté" : connected === 1 ? "1 connecté" : `${connected} connectés`;
  if (away === 0) return c;
  return `${c}, ${away} non connecté${away > 1 ? "s" : ""}`;
}
