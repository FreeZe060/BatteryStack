import { useState } from "react";
import type { KnownDevice } from "../api";
import { seenAgo } from "../known";
import { type Messages, useT } from "../i18n";
import { BatteryGauge, BoltIcon, batteryLevel, describeDevice } from "./DeviceCard";
import { RollingNumber } from "./RollingNumber";
import { Pictogram } from "./Pictogram";

/** Petite corbeille au trait, même grille que l'icône « Actualiser ». */
function ForgetIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M2.5 4h11M6 4V2.5h4V4M4 4l.7 9.5h6.6L12 4M6.8 6.5v4.5M9.2 6.5v4.5" />
    </svg>
  );
}

/** Ligne sous le nom : en ligne, ce qui compte ; sinon, depuis quand il est parti. */
function meta(t: Messages, device: KnownDevice, now: Date) {
  if (!device.connected) return t.known.away(seenAgo(t, device.lastSeen, now));
  if (device.charging) return device.percent >= 100 ? t.device.charged : t.device.charging;
  return describeDevice(t, device);
}

/**
 * Une ligne de la liste « Tous les appareils ».
 *
 * Connecté : pastille verte sur la tuile, pourcentage et jauge du moment.
 * Non connecté : tuile en pointillés, pourcentage et jauge « fantômes » (la
 * dernière batterie connue, en gris), et un bouton pour l'oublier. Oublier
 * demande une confirmation dans la ligne elle-même, sans boîte de dialogue.
 */
export function KnownDeviceRow(props: {
  device: KnownDevice;
  threshold: number;
  /** Absent : pas de bouton « Oublier » (appareil connecté). */
  onForget?: () => void;
  /** Heure de référence pour « vu il y a… », pour que toute la liste soit cohérente. */
  now: Date;
  /** Présent : la tuile et le nom ouvrent la fiche de l'appareil. */
  onOpen?: () => void;
  openLabel?: string;
}) {
  const { device, threshold, now } = props;
  const [confirming, setConfirming] = useState(false);
  const t = useT();
  const level = batteryLevel(device.percent, threshold);
  const away = !device.connected;
  const classes = ["known-row", away ? "away" : "online", level];
  if (device.connected && device.charging) classes.push("charging");

  return (
    <li className={classes.join(" ")}>
      {props.onOpen ? (
        <button
          type="button"
          className="known-open"
          onClick={props.onOpen}
          aria-label={props.openLabel}
          title={props.openLabel}
        >
          <div className="known-tile">
            <Pictogram kind={device.kind} size={20} />
            {device.connected && device.charging && (
              <span className="charge-badge" title={t.device.charging}>
                <BoltIcon />
              </span>
            )}
            <span className="presence" aria-hidden="true" />
          </div>
          <div className="known-text">
            <div className="known-name" title={device.name}>
              {device.name}
            </div>
            <div className="known-meta">{meta(t, device, now)}</div>
          </div>
          <svg
            className="known-chevron"
            viewBox="0 0 16 16"
            width="14"
            height="14"
            aria-hidden="true"
            focusable="false"
          >
            <path d="M6 3.5 10.5 8 6 12.5" />
          </svg>
        </button>
      ) : (
        <>
          <div className="known-tile">
            <Pictogram kind={device.kind} size={20} />
            {device.connected && device.charging && (
              <span className="charge-badge" title={t.device.charging}>
                <BoltIcon />
              </span>
            )}
            <span className="presence" aria-hidden="true" />
          </div>
          <div className="known-text">
            <div className="known-name" title={device.name}>
              {device.name}
            </div>
            <div className="known-meta">{meta(t, device, now)}</div>
          </div>
        </>
      )}

      {confirming ? (
        <div className="known-confirm" role="group" aria-label={t.known.forgetGroup(device.name)}>
          <span>{t.known.forgetQuestion}</span>
          <button type="button" className="button" onClick={() => setConfirming(false)} autoFocus>
            {t.known.cancel}
          </button>
          <button
            type="button"
            className="button danger"
            onClick={() => {
              setConfirming(false);
              props.onForget?.();
            }}
          >
            {t.known.forget}
          </button>
        </div>
      ) : (
        <>
          <div
            className="known-level"
            aria-label={
              away ? t.known.lastKnown(device.percent) : t.device.percentLabel(device.percent)
            }
          >
            <span className="known-percent">
              <RollingNumber value={device.percent} />
              <span className="unit">%</span>
            </span>
            <BatteryGauge percent={device.percent} threshold={threshold} level={level} />
          </div>
          {props.onForget && (
            <button
              type="button"
              className="icon-button"
              title={t.known.forgetTitle}
              aria-label={t.known.forgetLabel(device.name)}
              onClick={() => setConfirming(true)}
            >
              <ForgetIcon />
            </button>
          )}
        </>
      )}
    </li>
  );
}
