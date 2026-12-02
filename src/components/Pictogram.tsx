import type { ReactNode } from "react";
import type { DeviceKind } from "../api";

// Pictogrammes d'appareil au trait, repris forme pour forme de ceux des icônes
// du tray (`src-tauri/src/icon.rs`, fonction `pictogram`) : même grille de
// 24 × 24 unités, mêmes coordonnées. Si tu modifies l'un, modifie l'autre.

const SHAPES: Record<DeviceKind, ReactNode> = {
  mouse: (
    <>
      <rect x="6" y="2.5" width="12" height="19" rx="6" />
      <path d="M12 2.5v6" />
    </>
  ),
  headset: (
    <>
      <path d="M3 17v-4.5a9 9 0 0 1 18 0V17" />
      <rect x="2.5" y="13" width="5" height="8" rx="1.5" className="fill" />
      <rect x="16.5" y="13" width="5" height="8" rx="1.5" className="fill" />
    </>
  ),
  controller: (
    <>
      <rect x="2" y="6" width="20" height="13" rx="6" />
      <path d="M7.5 10.5v4M5.5 12.5h4" />
      <circle cx="15.5" cy="11.5" r="1.25" className="fill" />
      <circle cx="18" cy="14" r="1.25" className="fill" />
    </>
  ),
  keyboard: (
    <>
      <rect x="2" y="5" width="20" height="14" rx="2" />
      <circle cx="6.5" cy="9.5" r="1" className="fill" />
      <circle cx="10" cy="9.5" r="1" className="fill" />
      <circle cx="14" cy="9.5" r="1" className="fill" />
      <circle cx="17.5" cy="9.5" r="1" className="fill" />
      <path d="M8.5 14.5h7" />
    </>
  ),
  other: (
    <>
      <rect x="2" y="6" width="18" height="12" rx="2" />
      <path d="M22 10v4" />
    </>
  ),
};

type Props = { kind: DeviceKind; size?: number };

export function Pictogram({ kind, size = 24 }: Props) {
  return (
    <svg
      className="pictogram"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      aria-hidden="true"
      focusable="false"
    >
      {SHAPES[kind] ?? SHAPES.other}
    </svg>
  );
}
