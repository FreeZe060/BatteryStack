import { type CSSProperties, useEffect, useState } from "react";
import {
  type DeviceKind,
  type ThemePreview,
  type WidgetPreviews,
  type WidgetTheme,
  getWidgetPreviews,
} from "../api";
import { useT } from "../i18n";
import { Pictogram } from "./Pictogram";

// Choix du thème du widget. Chaque option montre un bout de barre des
// tâches (claire ou sombre, comme la vraie) avec deux pastilles dessinées
// dans les couleurs que Rust calcule pour ce thème : l'aperçu est donc fidèle
// à l'accent et au fond d'écran actuels. Ce sont de vrais boutons radio,
// pour le clavier et les lecteurs d'écran.

const THEMES: WidgetTheme[] = ["classic", "accent", "neon", "mono", "wallpaper"];

/** Les deux pastilles de l'aperçu : une qui charge, une sous le seuil. */
const SAMPLE: { kind: DeviceKind; percent: number; charging: boolean }[] = [
  { kind: "headset", percent: 72, charging: true },
  { kind: "mouse", percent: 14, charging: false },
];

/** Même règle que `Palette::level` dans theme.rs. */
function level(p: ThemePreview, percent: number, threshold: number) {
  if (percent <= threshold) return p.critical;
  if (percent <= 50) return p.warning;
  return p.good;
}

function Bolt() {
  return (
    <svg className="theme-chip-bolt" viewBox="0 0 10 16" aria-hidden="true" focusable="false">
      <path d="M6.5 0.5 0.8 9.2h3.9L3.4 15.5l5.8-8.8H5.3z" />
    </svg>
  );
}

function Chip(props: {
  preview: ThemePreview;
  kind: DeviceKind;
  percent: number;
  charging: boolean;
  threshold: number;
}) {
  const { preview: p, percent, threshold } = props;
  const color = level(p, percent, threshold);
  const style = {
    "--level": color,
    "--text": p.tintedText || percent <= threshold ? color : p.text,
    "--picto": p.picto ?? color,
    "--track": p.track ?? color,
    "--track-alpha": p.trackAlpha,
    "--bolt": p.bolt,
    "--glow": p.glow,
    "--percent": `${percent}%`,
  } as CSSProperties;
  return (
    <span className={p.glow > 0 ? "theme-chip glow" : "theme-chip"} style={style}>
      <span className="theme-chip-picto">
        <Pictogram kind={props.kind} size={16} />
      </span>
      <span className="theme-chip-body">
        <span className="theme-chip-number">
          {percent}
          {" %"}
          {props.charging && <Bolt />}
        </span>
        <span className="theme-chip-gauge">
          <span className="theme-chip-fill" />
        </span>
      </span>
    </span>
  );
}

export function WidgetThemePicker(props: {
  value: WidgetTheme;
  threshold: number;
  onChange: (theme: WidgetTheme) => void;
}) {
  const t = useT();
  const [previews, setPreviews] = useState<WidgetPreviews | null>(null);

  // Relu quand la fenêtre revient au premier plan : l'accent ou le fond
  // d'écran ont pu changer entre-temps dans les Paramètres de Windows.
  useEffect(() => {
    const load = () => {
      getWidgetPreviews()
        .then(setPreviews)
        .catch(() => {});
    };
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, []);

  if (!previews) return null;
  return (
    <div
      className={previews.light ? "theme-picker light-bar" : "theme-picker"}
      role="radiogroup"
      aria-label={t.widgetTheme.title}
    >
      {THEMES.map((theme) => {
        const hint =
          theme === "wallpaper" && !previews.hasWallpaper
            ? t.widgetTheme.wallpaperFallback
            : t.widgetTheme.hints[theme];
        return (
          <label key={theme} className="theme-option">
            <input
              type="radio"
              name="widget-theme"
              value={theme}
              checked={props.value === theme}
              onChange={() => props.onChange(theme)}
            />
            <span className="theme-stage" aria-hidden="true">
              {SAMPLE.map((s) => (
                <Chip key={s.kind} preview={previews[theme]} threshold={props.threshold} {...s} />
              ))}
            </span>
            <span className="theme-name">{t.widgetTheme.names[theme]}</span>
            <span className="theme-hint">{hint}</span>
            <svg className="theme-check" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
              <path d="m4.5 8.2 2.3 2.3 4.7-4.9" />
            </svg>
          </label>
        );
      })}
    </div>
  );
}
