// Pont vers les commandes Rust de la fiche d'un appareil (voir
// src-tauri/src/journal.rs). À part de src/api.ts pour que les fonctions
// de la fiche restent regroupées.
import { invoke } from "@tauri-apps/api/core";

/** Une entrée du journal : une date (secondes Unix) et ce qui est arrivé. */
export type JournalEntry = { at: number } & (
  | { type: "added"; name: string; firmware: string | null }
  | { type: "renamed"; from: string; to: string }
  | { type: "firmware"; from: string; to: string }
  | { type: "returned"; days: number }
  /** Déduite de la santé de la batterie : autonomie par charge avant et après. */
  | { type: "batteryReplaced"; beforeHours: number; afterHours: number }
);

/** Journal de chaque appareil, du plus récent au plus ancien. */
export const getJournal = () => invoke<Record<string, JournalEntry[]>>("get_journal");

/** Batterie de rechange d'un appareil (voir src-tauri/src/parts.rs). */
export type PartsView = {
  replace: "removable" | "diy" | "service" | "unknown";
  reference: string | null;
  spec: string | null;
  effort: string | null;
  hasGuide: boolean;
  hasPart: boolean;
  note: string;
  /** Faits du catalogue ; sinon, conseils par type d'appareil. */
  knownModel: boolean;
};

export const getParts = (id: string) => invoke<PartsView | null>("get_parts", { id });
/** Ouvre le guide, la pièce ou une recherche iFixit (adresse construite côté Rust). */
export const openPartLink = (id: string, which: "guide" | "part" | "search") =>
  invoke<void>("open_part_link", { id, which });
