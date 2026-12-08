// Logo de Voltine : une gélule-pile qui se remplit (une petite pile, une
// pilule) sur un carré arrondi mandarine → grenadine. Dessiné en SVG pour
// rester net à toutes les tailles, sans image à charger.
import { useId } from "react";

export function BrandMark({ size = 32 }: { size?: number }) {
  // Identifiant unique : plusieurs logos sur la même page ne partagent pas
  // le même dégradé.
  const gradient = useId();
  return (
    <svg className="brand-mark" viewBox="0 0 120 120" width={size} height={size} aria-hidden="true">
      <defs>
        <linearGradient id={gradient} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#FF9A4D" />
          <stop offset="1" stopColor="#FF5E7A" />
        </linearGradient>
      </defs>
      <rect width="120" height="120" rx="30" fill={`url(#${gradient})`} />
      <rect x="20" y="40" width="72" height="40" rx="20" fill="none" stroke="#fff" strokeWidth="7" />
      <rect x="96" y="52" width="8" height="16" rx="4" fill="#fff" />
      <rect x="29" y="49" width="42" height="22" rx="11" fill="#fff" />
    </svg>
  );
}
