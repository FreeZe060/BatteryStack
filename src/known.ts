// Petits calculs autour des appareils déjà vus (voir src-tauri/src/known.rs).
// Fonctions pures : faciles à relire et à tester.
import type { KnownDevice } from "./api";
import type { Messages } from "./i18n";

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();

/**
 * Depuis quand on n'a plus vu l'appareil, en langage courant :
 * « à l'instant », « il y a 12 min », « il y a 3 h », « hier à 18:04 »,
 * « lundi à 09:30 », « le 2 déc. » (ou leur version anglaise).
 */
export function seenAgo(t: Messages, lastSeen: number, now: Date = new Date()): string {
  const words = t.known.seen;
  const time = new Intl.DateTimeFormat(t.locale, { hour: "2-digit", minute: "2-digit" });
  const seen = new Date(lastSeen * 1000);
  const seconds = Math.max(0, (now.getTime() - seen.getTime()) / 1000);
  if (seconds < 60) return words.now;
  if (seconds < 3600) return words.minutes(Math.floor(seconds / 60));
  const days = Math.round((startOfDay(now) - startOfDay(seen)) / 86_400_000);
  if (days === 0) return words.hours(Math.floor(seconds / 3600));
  if (days === 1) return words.yesterday(time.format(seen));
  if (days < 7) {
    const weekday = new Intl.DateTimeFormat(t.locale, { weekday: "long" });
    return words.weekday(weekday.format(seen), time.format(seen));
  }
  const sameYear = seen.getFullYear() === now.getFullYear();
  const date = new Intl.DateTimeFormat(t.locale, {
    day: "numeric",
    month: "short",
    year: sameYear ? undefined : "numeric",
  });
  return words.date(date.format(seen));
}

/** Sépare les appareils connectés des autres, sans changer leur ordre. */
export function splitByPresence(devices: KnownDevice[]) {
  return {
    connected: devices.filter((d) => d.connected),
    away: devices.filter((d) => !d.connected),
  };
}
