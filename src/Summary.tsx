// Le résumé des batteries : un petit panneau en verre, ouvert par le
// raccourci clavier global (voir src-tauri/src/summary.rs). Chaque appareil
// est une « cellule » de la pile, remplie à hauteur de sa batterie.
import { type CSSProperties, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RollingNumber } from "./components/RollingNumber";
import {
  type Device,
  type Estimate,
  type Settings,
  getDevices,
  getEstimates,
  getSettings,
  onDevicesUpdated,
} from "./api";
import {
  BoltIcon,
  HourglassIcon,
  batteryLevel,
  describeDevice,
} from "./components/DeviceCard";
import { Pictogram } from "./components/Pictogram";
import { type Messages, useT } from "./i18n";
import { useScreensT } from "./screens/messages";

/** Ligne sous le nom : ce qui compte le plus en ce moment. */
export function status(t: Messages, device: Device, threshold: number, estimate?: Estimate) {
  const toFull = estimate?.minutesToFull ?? null;
  const left = estimate?.minutesLeft ?? null;
  if (device.charging) {
    if (device.percent >= 100) return t.summary.statusCharged;
    return toFull !== null ? t.estimate.full(t.duration(toFull)) : t.summary.statusCharging;
  }
  if (device.percent <= threshold) {
    return left !== null ? t.estimate.lowLeft(t.duration(left)) : t.summary.statusLow;
  }
  if (left !== null) {
    return (
      <span className="cell-estimate">
        <HourglassIcon />
        {t.estimate.left(t.duration(left))}
      </span>
    );
  }
  return describeDevice(t, device);
}

/** « Ctrl+Alt+B » → touches dessinées une par une. */
export function Keycaps(props: { shortcut: string }) {
  const t = useT();
  if (!props.shortcut) return null;
  return (
    <span className="keycaps" aria-label={t.shortcut.keycapsLabel(props.shortcut)}>
      {props.shortcut.split("+").map((key) => (
        <kbd key={key}>{key}</kbd>
      ))}
    </span>
  );
}

export default function Summary() {
  const t = useT();
  const s = useScreensT();
  const timeFormat = new Intl.DateTimeFormat(t.locale, { hour: "2-digit", minute: "2-digit" });
  const [devices, setDevices] = useState<Device[]>([]);
  const [estimates, setEstimates] = useState<Record<string, Estimate>>({});
  const [settings, setSettings] = useState<Settings | null>(null);
  const [readAt, setReadAt] = useState(new Date());

  useEffect(() => {
    const receive = (list: Device[]) => {
      setDevices(list);
      setReadAt(new Date());
      getEstimates()
        .then(setEstimates)
        .catch(() => {});
    };
    getDevices().then(receive);
    getSettings().then(setSettings);
    const unlisten = onDevicesUpdated(receive);
    // Échap ferme le panneau, comme un panneau de Windows.
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") invoke("close_summary");
    };
    window.addEventListener("keydown", onKey);
    return () => {
      unlisten.then((stop) => stop());
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const hidden = settings?.hiddenDevices ?? [];
  const visible = devices.filter((d) => !hidden.includes(d.id));
  const thresholdOf = (_id: string) => settings?.lowBatteryThreshold ?? 20;
  const lowest = visible.reduce<Device | null>(
    (min, d) => (!min || d.percent < min.percent ? d : min),
    null,
  );

  return (
    <main className="summary">
      <header className="summary-head">
        <div>
          <h1>{t.summary.title}</h1>
          <p className="subtitle">
            {lowest && lowest.percent <= thresholdOf(lowest.id) && !lowest.charging
              ? t.summary.toCharge(lowest.name)
              : t.summary.readAt(timeFormat.format(readAt))}
          </p>
        </div>
        <Keycaps shortcut={settings?.summaryShortcut ?? ""} />
      </header>

      {visible.length === 0 ? (
        <div className="cell empty-cell">
          <div className="cell-tile">
            <Pictogram kind="other" />
          </div>
          <div className="cell-text">
            <div className="cell-name">{t.empty.title}</div>
            <div className="cell-status">{t.empty.short}</div>
          </div>
        </div>
      ) : (
        <ul className="cells">
          {visible.map((d, i) => {
            const level = batteryLevel(d.percent, thresholdOf(d.id));
            const style = { "--percent": `${d.percent}%`, "--i": i } as CSSProperties;
            return (
              <li
                key={d.id}
                className={`cell ${level}${d.charging ? " charging" : ""}`}
                style={style}
              >
                <div className="cell-fill" aria-hidden="true" />
                {/* Toute la ligne ouvre la fiche de l'appareil. */}
                <button
                  type="button"
                  className="cell-open"
                  onClick={() => invoke("open_device", { id: d.id })}
                  aria-label={s.mini.openLabel(d.name)}
                  title={s.mini.openLabel(d.name)}
                />
                <div className="cell-tile">
                  <Pictogram kind={d.kind} />
                  {d.charging && (
                    <span className="charge-badge">
                      <BoltIcon />
                    </span>
                  )}
                </div>
                <div className="cell-text">
                  <div className="cell-name" title={d.name}>
                    {d.name}
                  </div>
                  <div className="cell-status">{status(t, d, thresholdOf(d.id), estimates[d.id])}</div>
                </div>
                <div className="cell-percent">
                  <RollingNumber value={d.percent} />
                  <span className="unit">%</span>
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <footer className="summary-foot">
        <button type="button" className="text-button" onClick={() => invoke("open_settings")}>
          {t.summary.openSettings}
        </button>
        <span>{t.summary.escToClose}</span>
      </footer>
    </main>
  );
}
