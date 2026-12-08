// Logo de Voltine : un V en forme de jauge (un bras plein, un bras en
// réserve) sur un carré arrondi menthe → lagon. Dessiné en SVG pour rester
// net à toutes les tailles, sans image à charger.
import { useId } from "react";

export function BrandMark({ size = 32 }: { size?: number }) {
  // Identifiant unique : plusieurs logos sur la même page ne partagent pas
  // le même dégradé.
  const gradient = useId();
  return (
    <svg className="brand-mark" viewBox="0 0 120 120" width={size} height={size} aria-hidden="true">
      <defs>
        <linearGradient id={gradient} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#3BF0B4" />
          <stop offset="1" stopColor="#1FA8F0" />
        </linearGradient>
      </defs>
      <rect width="120" height="120" rx="30" fill={`url(#${gradient})`} />
      <line x1="38" y1="34" x2="60" y2="86" stroke="#fff" strokeOpacity=".5" strokeWidth="15" strokeLinecap="round" />
      <line x1="82" y1="34" x2="60" y2="86" stroke="#fff" strokeWidth="15" strokeLinecap="round" />
    </svg>
  );
}
