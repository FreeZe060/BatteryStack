import { type CSSProperties, useState } from "react";

/** Limites du seuil : en dessous de 5 % l'alerte arrive trop tard, au-delà de 60 % elle ne sert plus à rien. */
const MIN = 5;
const MAX = 60;

type Props = {
  /** Nom de l'appareil, pour les libellés accessibles. */
  name: string;
  /** Niveau actuel de la batterie, affiché comme remplissage de la jauge. */
  percent: number;
  /** Seuil propre à l'appareil, ou `undefined` s'il suit le seuil par défaut. */
  own: number | undefined;
  /** Seuil par défaut (réglage « Alertes »). */
  fallback: number;
  /** Enregistre un seuil propre (nombre) ou revient au seuil par défaut (`undefined`). */
  onChange: (threshold: number | undefined) => void;
};

/**
 * Seuil d'alerte d'un appareil, réglé directement sur une jauge de batterie :
 * le remplissage montre le niveau actuel, la zone rouge à gauche montre où
 * l'alerte se déclenchera, et on fait glisser la limite entre les deux.
 */
export default function DeviceThreshold({ name, percent, own, fallback, onChange }: Props) {
  // Valeur pendant le glissement : on n'enregistre qu'au relâchement.
  const [draft, setDraft] = useState<number | null>(null);
  const value = draft ?? own ?? fallback;
  const custom = own !== undefined;

  const commit = () => {
    if (draft === null) return;
    if (draft !== (own ?? fallback)) onChange(draft);
    setDraft(null);
  };

  const status =
    percent <= value
      ? "Déjà sous ce seuil : l'alerte partira à la prochaine lecture."
      : `Encore ${percent - value} points avant l'alerte.`;

  // Même code couleur que la pastille de niveau.
  const tone = percent <= value ? "low" : percent <= 50 ? "mid" : "ok";

  return (
    <div className="threshold">
      <div className="threshold-head">
        <span>
          Me prévenir sous <strong>{value} %</strong>
        </span>
        {custom ? (
          <button type="button" className="link" onClick={() => onChange(undefined)}>
            Remettre {fallback} % (par défaut)
          </button>
        ) : (
          <span className="muted">Seuil par défaut</span>
        )}
      </div>

      <div
        className={`gauge ${tone}`}
        style={
          {
            "--level": `${percent}%`,
            "--threshold": `${value}%`,
          } as CSSProperties
        }
      >
        <div className="gauge-fill" />
        <div className="gauge-danger" />
        <div className="gauge-mark" />
        <input
          type="range"
          // Le curseur couvre toute la jauge (0-100) pour que le pouce soit
          // aligné sur la graduation, mais la valeur reste entre MIN et MAX.
          min={0}
          max={100}
          step={5}
          value={value}
          aria-label={`Seuil d'alerte de ${name}`}
          aria-valuetext={`${value} %`}
          onChange={(e) => setDraft(Math.min(MAX, Math.max(MIN, Number(e.target.value))))}
          onPointerUp={commit}
          onKeyUp={commit}
          onBlur={commit}
        />
      </div>
      <p className="threshold-status muted">{status}</p>
    </div>
  );
}
