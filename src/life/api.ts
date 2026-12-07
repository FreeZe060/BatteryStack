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
