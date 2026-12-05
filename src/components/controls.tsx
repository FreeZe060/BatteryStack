// Contrôles de base du design system, dessinés comme ceux de Windows 11
// (Paramètres, WinUI 3). Chacun s'appuie sur un vrai élément HTML
// (`<input type="checkbox">`, `<input type="range">`, `<select>`, `<button>`),
// pour garder gratuitement le clavier, le focus et les lecteurs d'écran.
// Les styles sont dans `styles.css`, section « Contrôles ».
import type { CSSProperties, ReactNode } from "react";

/** Interrupteur on/off (ToggleSwitch de WinUI). */
export function Switch(props: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <input
      type="checkbox"
      role="switch"
      className="switch"
      aria-label={props.label}
      checked={props.checked}
      disabled={props.disabled}
      onChange={(e) => props.onChange(e.target.checked)}
    />
  );
}

/**
 * Curseur. `onInput` est appelé pendant le glissement (affichage seulement),
 * `onCommit` une seule fois quand on le lâche (enregistrement).
 */
export function Slider(props: {
  value: number;
  min: number;
  max: number;
  step: number;
  label: string;
  valueText: string;
  onInput: (value: number) => void;
  onCommit: () => void;
}) {
  const { value, min, max } = props;
  // Remplissage de la piste jusqu'au pouce, passé au CSS en pourcentage.
  const fill = ((value - min) / (max - min)) * 100;
  return (
    <input
      type="range"
      className="slider"
      aria-label={props.label}
      aria-valuetext={props.valueText}
      min={min}
      max={max}
      step={props.step}
      value={value}
      style={{ "--fill": `${fill}%` } as CSSProperties}
      onChange={(e) => props.onInput(Number(e.target.value))}
      onPointerUp={props.onCommit}
      onKeyUp={props.onCommit}
      onBlur={props.onCommit}
    />
  );
}

/** Liste déroulante (ComboBox de WinUI). */
export function Select<T extends string | number>(props: {
  value: T;
  options: { value: T; label: string }[];
  label: string;
  onChange: (value: T) => void;
}) {
  // Le `<span>` porte le chevron dessiné en CSS : la CSP de l'appli interdit
  // les images `data:`, donc pas d'icône SVG en arrière-plan du `<select>`.
  return (
    <span className="select">
      <select
        aria-label={props.label}
        value={props.value}
        onChange={(e) => {
          const option = props.options.find((o) => String(o.value) === e.target.value);
          if (option) props.onChange(option.value);
        }}
      >
        {props.options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </span>
  );
}

/**
 * Choix exclusif en ligne (SegmentedControl de WinUI) : une pastille glisse
 * sous l'option choisie. Ce sont de vrais boutons radio, donc les flèches du
 * clavier et les lecteurs d'écran fonctionnent sans rien réinventer.
 */
export function Segmented<T extends string>(props: {
  value: T;
  options: { value: T; label: string; icon?: ReactNode; hint?: string }[];
  label: string;
  onChange: (value: T) => void;
}) {
  const index = Math.max(
    0,
    props.options.findIndex((o) => o.value === props.value),
  );
  const style = { "--index": index, "--count": props.options.length } as CSSProperties;
  return (
    <div className="segmented" role="radiogroup" aria-label={props.label} style={style}>
      <span className="segmented-thumb" aria-hidden="true" />
      {props.options.map((o) => (
        <label key={o.value} className="segmented-option">
          <input
            type="radio"
            name={props.label}
            value={o.value}
            checked={o.value === props.value}
            onChange={() => props.onChange(o.value)}
          />
          {o.icon}
          <span className="segmented-label">{o.label}</span>
          {o.hint && <span className="segmented-hint">{o.hint}</span>}
        </label>
      ))}
    </div>
  );
}

/** Groupe de réglages : un titre, puis une carte qui contient des lignes. */
export function Section(props: { title: string; children: ReactNode }) {
  return (
    <section className="section">
      <h2 className="section-title">{props.title}</h2>
      {props.children}
    </section>
  );
}

/**
 * Ligne de réglage façon Paramètres de Windows : titre et description à
 * gauche, contrôle à droite. `below` place un contrôle large (curseur) sous
 * le texte au lieu de le mettre à droite.
 */
export function SettingRow(props: {
  title: string;
  description?: ReactNode;
  control?: ReactNode;
  below?: ReactNode;
  id?: string;
}) {
  return (
    <div className="setting-row" id={props.id}>
      <div className="setting-text">
        <div className="setting-title">{props.title}</div>
        {props.description && <div className="setting-description">{props.description}</div>}
      </div>
      {props.control && <div className="setting-control">{props.control}</div>}
      {props.below && <div className="setting-below">{props.below}</div>}
    </div>
  );
}
