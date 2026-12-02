import type { CSSProperties } from "react";
import type { Device, DeviceKind } from "../api";
import { Pictogram } from "./Pictogram";
import { Switch } from "./controls";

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

/** Carte d'un appareil : pictogramme, nom, pourcentage, jauge, et son icône dans le tray. */
export function DeviceCard(props: {
  device: Device;
  threshold: number;
  shownInTray: boolean;
  onToggleTray: (shown: boolean) => void;
}) {
  const { device, threshold, shownInTray } = props;
  const level = batteryLevel(device.percent, threshold);
  return (
    <li className={`device-card ${level}${shownInTray ? "" : " muted"}`}>
      <div className="device-head">
        <div className="device-tile">
          <Pictogram kind={device.kind} />
        </div>
        <div className="device-text">
          <div className="device-name" title={device.name}>
            {device.name}
          </div>
          <div className="device-meta">
            {level === "critical" ? (
              <span className="device-status">Batterie faible, à recharger</span>
            ) : (
              describeDevice(device)
            )}
          </div>
        </div>
        <div className="device-percent" aria-label={`${device.percent} pour cent`}>
          {device.percent}
          <span className="unit">%</span>
        </div>
      </div>
      <BatteryGauge percent={device.percent} threshold={threshold} level={level} />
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
