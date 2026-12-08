// Petites icônes au trait des écrans (même grille 16 px que « Actualiser »).

export function ChevronIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="m6 3 5 5-5 5" />
    </svg>
  );
}

export function BackIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M10 3 5 8l5 5" />
    </svg>
  );
}

export function RefreshIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9" />
      <path d="M12.5 1.8v2.6H9.9" />
    </svg>
  );
}

/** Curseurs de réglage : l'entrée « Réglages de l'appli ». */
export function SettingsIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M2.5 4h6M12.5 4h1M2.5 8h2M8.5 8h5M2.5 12h7M13.5 12h0" />
      <circle cx="10.5" cy="4" r="1.6" />
      <circle cx="6.5" cy="8" r="1.6" />
      <circle cx="11.5" cy="12" r="1.6" />
    </svg>
  );
}

/** Courbe qui monte en flèche : décharge inhabituelle. */
export function TrendIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="m2 11.5 3.5-3.5 2.5 2 5.5-5.5" />
      <path d="M10 4.5h3.5V8" />
    </svg>
  );
}
