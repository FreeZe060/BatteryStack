import { type CSSProperties, useState } from "react";
import type { Anomaly, Device, Estimate } from "../api";
import { type Messages, useT } from "../i18n";
import { Pictogram } from "./Pictogram";
import { Switch } from "./controls";
import { RollingNumber } from "./RollingNumber";

/** Niveau d'une batterie, avec les mêmes règles que la couleur du tray. */
export type Level = "critical" | "warning" | "good";

export function batteryLevel(percent: number, threshold: number): Level {
  if (percent <= threshold) return "critical";
  if (percent <= 50) return "warning";
  return "good";
}

/** « Casque, dongle HyperX » : le type et la façon dont on le lit. */
export function describeDevice(t: Messages, device: Device) {
  const kind = t.kinds[device.kind] ?? t.kinds.other;
  const source = t.sources[device.source] ?? device.source;
  return `${kind}, ${source}`;
}

/**
 * Jauge de batterie en forme de pile, avec un repère au seuil d'alerte :
 * quand on déplace le curseur du seuil, le repère bouge sur chaque jauge.
 */
export function BatteryGauge(props: { percent: number; threshold: number; level: Level }) {
  const style = {
    "--percent": `${props.percent}%`,
    "--threshold": `${props.threshold}%`,
  } as CSSProperties;
  return (
    <div className={`gauge ${props.level}`} style={style} aria-hidden="true">
      <div className="gauge-body">
        <div className="gauge-fill" />
        <div className="gauge-threshold" />
      </div>
      <div className="gauge-cap" />
    </div>
  );
}

/** Limites du seuil propre à un appareil. */
const THRESHOLD_MIN = 5;
const THRESHOLD_MAX = 60;

/**
 * La jauge en mode réglage : elle grandit, la zone d'alerte (sous le seuil)
 * se hachure en rouge, et on fait glisser le repère directement sur la pile.
 * Un vrai `<input type="range">`, invisible, couvre toute la jauge : clavier,
 * focus et lecteurs d'écran fonctionnent sans rien réinventer.
 */
function ThresholdGauge(props: {
  name: string;
  percent: number;
  value: number;
  level: Level;
  onInput: (value: number) => void;
  onCommit: () => void;
}) {
  const t = useT();
  const style = {
    "--percent": `${props.percent}%`,
    "--threshold": `${props.value}%`,
  } as CSSProperties;
  return (
    <div className={`gauge editing ${props.level}`} style={style}>
      <div className="gauge-body">
        <div className="gauge-fill" />
        <div className="gauge-danger" />
        <div className="gauge-threshold">
          <span className="gauge-label">{t.percent(props.value)}</span>
        </div>
        <input
          type="range"
          // Le curseur couvre toute la pile (0-100) pour que le pouce tombe
          // pile sous le doigt, mais la valeur reste entre MIN et MAX.
          min={0}
          max={100}
          step={5}
          value={props.value}
          aria-label={t.device.thresholdLabel(props.name)}
          aria-valuetext={t.percent(props.value)}
          onChange={(e) =>
            props.onInput(
              Math.min(THRESHOLD_MAX, Math.max(THRESHOLD_MIN, Number(e.target.value))),
            )
          }
          onPointerUp={props.onCommit}
          onKeyUp={props.onCommit}
          onBlur={props.onCommit}
        />
      </div>
      <div className="gauge-cap" />
    </div>
  );
}

/** Petit éclair, dessiné en SVG pour suivre la couleur du texte. */
export function BoltIcon() {
  return (
    <svg viewBox="0 0 10 16" aria-hidden="true" focusable="false">
      <path d="M3.5 0h5.5L6.2 6H10L2.5 16l2-7.5H.5z" fill="currentColor" />
    </svg>
  );
}

/** Petit sablier au trait, pour le temps restant. Suit la couleur du texte. */
export function HourglassIcon() {
  return (
    <svg className="hourglass" viewBox="0 0 12 16" aria-hidden="true" focusable="false">
      <path d="M2 1.5h8M2 14.5h8M3 1.5c0 3.5 3 4.5 3 6.5s-3 3-3 6.5M9 1.5c0 3.5-3 4.5-3 6.5s3 3 3 6.5" />
      <path className="hourglass-sand" d="M4.2 13.6c.4-1.6 1.8-2.2 1.8-3 0 .8 1.4 1.4 1.8 3z" />
    </svg>
  );
}

/**
 * Ligne sous le nom : l'état le plus utile du moment. Quand l'historique
 * suffit, c'est le temps restant « à ton rythme » (ou avant la fin de la
 * charge) ; sinon, le type d'appareil et sa source.
 */
export function DeviceMeta(props: { device: Device; level: Level; estimate?: Estimate }) {
  const { device, level, estimate } = props;
  const t = useT();
  const toFull = estimate?.minutesToFull ?? null;
  const left = estimate?.minutesLeft ?? null;
  if (device.charging) {
    return (
      <span className="device-charge" title={toFull !== null ? t.estimate.hint : undefined}>
        {device.percent >= 100
          ? t.device.charged
          : toFull !== null
            ? t.estimate.chargingFull(t.duration(toFull))
            : t.device.charging}
      </span>
    );
  }
  if (level === "critical") {
    return (
      <span className="device-status">
        {left !== null ? t.estimate.lowLeft(t.duration(left)) : t.device.low}
      </span>
    );
  }
  if (left !== null) {
    return (
      <span className="device-estimate" title={t.estimate.hint}>
        <HourglassIcon />
        <span>{t.estimate.left(t.duration(left))}</span>
        <span className="device-pace">{t.estimate.pace}</span>
      </span>
    );
  }
  return <>{describeDevice(t, device)}</>;
}

/**
 * Carte d'un appareil : pictogramme, nom, pourcentage, jauge, son seuil
 * d'alerte (réglable directement sur la jauge) et son icône dans le tray.
 */
export function DeviceCard(props: {
  device: Device;
  /** Temps restant appris sur l'historique, s'il y en a un. */
  estimate?: Estimate;
  /** Décharge inhabituelle en cours, avec sa cause probable. */
  anomaly?: Anomaly;
  /** Seuil par défaut (curseur « Seuil de batterie faible »). */
  defaultThreshold: number;
  /** Seuil propre à cet appareil, s'il en a un. */
  ownThreshold: number | undefined;
  /** Enregistre un seuil propre, ou revient au seuil par défaut (`undefined`). */
  onThresholdChange: (threshold: number | undefined) => void;
  shownInTray: boolean;
  onToggleTray: (shown: boolean) => void;
}) {
  const { device, defaultThreshold, ownThreshold, shownInTray } = props;
  const t = useT();
  const [editing, setEditing] = useState(false);
  // Valeur pendant le glissement : on n'enregistre qu'au relâchement.
  const [draft, setDraft] = useState<number | null>(null);
  const threshold = draft ?? ownThreshold ?? defaultThreshold;
  const custom = ownThreshold !== undefined;
  const level = batteryLevel(device.percent, threshold);

  const commit = () => {
    if (draft === null) return;
    if (draft !== (ownThreshold ?? defaultThreshold)) props.onThresholdChange(draft);
    setDraft(null);
  };
  const classes = ["device-card", level];
  if (device.charging) classes.push("charging");
  if (!shownInTray) classes.push("muted");
  return (
    <li className={classes.join(" ")}>
      <div className="device-head">
        <div className="device-tile">
          <Pictogram kind={device.kind} />
          {device.charging && (
            <span className="charge-badge" title={t.device.charging}>
              <BoltIcon />
            </span>
          )}
        </div>
        <div className="device-text">
          <div className="device-name" title={device.name}>
            {device.name}
          </div>
          <div className="device-meta">
            <DeviceMeta device={device} level={level} estimate={props.estimate} />
          </div>
        </div>
        <div className="device-percent" aria-label={t.device.percentLabel(device.percent)}>
          <RollingNumber value={device.percent} />
          <span className="unit">%</span>
        </div>
      </div>
      {editing ? (
        <ThresholdGauge
          name={device.name}
          percent={device.percent}
          value={threshold}
          level={level}
          onInput={setDraft}
          onCommit={commit}
        />
      ) : (
        <BatteryGauge percent={device.percent} threshold={threshold} level={level} />
      )}
      {props.anomaly && !editing && <AnomalyNote device={device} anomaly={props.anomaly} />}
      {editing && (
        <div className="threshold-hint">
          <span>
            {device.percent <= threshold
              ? t.device.alreadyBelow
              : t.device.pointsLeft(device.percent - threshold)}
          </span>
          {custom && (
            <button
              type="button"
              className="text-button"
              onClick={() => props.onThresholdChange(undefined)}
            >
              {t.device.reset(defaultThreshold)}
            </button>
          )}
        </div>
      )}
      <div className="device-foot">
        <span>{t.device.alertRow}</span>
        <button
          type="button"
          className={`threshold-chip${custom ? " custom" : ""}`}
          aria-expanded={editing}
          onClick={() => setEditing(!editing)}
        >
          {editing ? t.device.done : t.device.below(threshold, !custom)}
        </button>
      </div>
      <div className="device-foot">
        <span>{t.device.trayRow}</span>
        <Switch
          checked={shownInTray}
          onChange={props.onToggleTray}
          label={t.device.trayLabel(device.name)}
        />
      </div>
    </li>
  );
}

/**
 * Encart « Se vide 2,5× plus vite que d'habitude » sous la jauge : deux
 * barres comparent la vitesse d'habitude et celle des 3 dernières heures,
 * puis la cause probable (voir src-tauri/src/anomaly.rs).
 */
export function AnomalyNote(props: { device: Device; anomaly: Anomaly }) {
  const { device, anomaly } = props;
  const t = useT();
  const a = t.anomaly;
  const number = (n: number) =>
    new Intl.NumberFormat(t.locale, { maximumFractionDigits: 1 }).format(n);
  const cause =
    anomaly.cause === "usage"
      ? {
          title: a.causes.usage.title,
          body:
            device.kind === "mouse"
              ? a.causes.usage.mouse
              : device.kind === "headset"
                ? a.causes.usage.headset
                : a.causes.usage.other,
        }
      : a.causes[anomaly.cause];
  // Barre d'habitude proportionnelle : la plus rapide remplit la piste.
  const usual = Math.max(6, (anomaly.usualRate / anomaly.recentRate) * 100);

  return (
    <div className={`anomaly ${anomaly.cause}`} role="status">
      <div className="anomaly-head">
        <svg className="anomaly-icon" viewBox="0 0 20 20" aria-hidden="true">
          <path d="M2 11h3.5l2-5 3 9 2.5-7 1.5 3H18" />
        </svg>
        <div className="anomaly-text">
          <span className="anomaly-title">{a.headline(number(anomaly.ratio))}</span>
          <span className="anomaly-rates">
            {a.rates(number(anomaly.recentRate), number(anomaly.usualRate))}
          </span>
        </div>
      </div>
      <div className="anomaly-compare" aria-hidden="true">
        <span className="anomaly-bar usual" style={{ "--w": `${usual}%` } as CSSProperties} />
        <span className="anomaly-bar now" />
      </div>
      <p className="anomaly-cause">
        <span className="anomaly-likely">{a.likely}</span>
        <strong>{cause.title}</strong> · {cause.body}
      </p>
    </div>
  );
}
