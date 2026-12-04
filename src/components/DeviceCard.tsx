import { type CSSProperties, useState } from "react";
import type { Device, DeviceKind } from "../api";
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

const KIND_LABELS: Record<DeviceKind, string> = {
  headset: "Casque",
  mouse: "Souris",
  keyboard: "Clavier",
  controller: "Manette",
  other: "Appareil",
};

const SOURCE_LABELS: Record<string, string> = {
  bluetooth: "Bluetooth",
  razer: "dongle Razer",
  hyperx: "dongle HyperX",
  demo: "démo",
};

/** « Casque, dongle HyperX » : le type et la façon dont on le lit. */
export function describeDevice(device: Device) {
  const kind = KIND_LABELS[device.kind] ?? KIND_LABELS.other;
  const source = SOURCE_LABELS[device.source] ?? device.source;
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
          <span className="gauge-label">{props.value} %</span>
        </div>
        <input
          type="range"
          // Le curseur couvre toute la pile (0-100) pour que le pouce tombe
          // pile sous le doigt, mais la valeur reste entre MIN et MAX.
          min={0}
          max={100}
          step={5}
          value={props.value}
          aria-label={`Seuil d'alerte de ${props.name}`}
          aria-valuetext={`${props.value} %`}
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

/** Ligne sous le nom : l'état le plus utile du moment. */
function DeviceMeta(props: { device: Device; level: Level }) {
  const { device, level } = props;
  if (device.charging) {
    return (
      <span className="device-charge">
        {device.percent >= 100 ? "Chargé, tu peux le débrancher" : "En charge"}
      </span>
    );
  }
  if (level === "critical") {
    return <span className="device-status">Batterie faible, à recharger</span>;
  }
  return <>{describeDevice(device)}</>;
}

/**
 * Carte d'un appareil : pictogramme, nom, pourcentage, jauge, son seuil
 * d'alerte (réglable directement sur la jauge) et son icône dans le tray.
 */
export function DeviceCard(props: {
  device: Device;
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
            <span className="charge-badge" title="En charge">
              <BoltIcon />
            </span>
          )}
        </div>
        <div className="device-text">
          <div className="device-name" title={device.name}>
            {device.name}
          </div>
          <div className="device-meta">
            <DeviceMeta device={device} level={level} />
          </div>
        </div>
        <div className="device-percent" aria-label={`${device.percent} pour cent`}>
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
      {editing && (
        <div className="threshold-hint">
          <span>
            {device.percent <= threshold
              ? "Déjà sous ce seuil : l'alerte part à la prochaine lecture."
              : `Encore ${device.percent - threshold} points avant l'alerte.`}
          </span>
          {custom && (
            <button
              type="button"
              className="text-button"
              onClick={() => props.onThresholdChange(undefined)}
            >
              Remettre {defaultThreshold} %
            </button>
          )}
        </div>
      )}
      <div className="device-foot">
        <span>Alerte batterie faible</span>
        <button
          type="button"
          className={`threshold-chip${custom ? " custom" : ""}`}
          aria-expanded={editing}
          onClick={() => setEditing(!editing)}
        >
          {editing ? "Terminé" : `Sous ${threshold} %${custom ? "" : " (par défaut)"}`}
        </button>
      </div>
      <div className="device-foot">
        <span>Icône dans la zone de notification</span>
        <Switch
          checked={shownInTray}
          onChange={props.onToggleTray}
          label={`Afficher ${device.name} dans la zone de notification`}
        />
      </div>
    </li>
  );
}
