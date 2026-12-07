// Alertes collectives de firmware, en tête de l'écran « Comparer ».
//
// Chaque carte dit quoi faire (attendre avant de mettre à jour, ou
// comprendre que sa batterie n'y est pour rien) et montre la preuve : deux
// barres, l'autonomie médiane avant et après la version, mesurée par les
// autres utilisateurs. Les données viennent de src-tauri/src/fw_alerts.rs.
import "./FirmwareAlerts.css";
import { type CSSProperties, useEffect, useState } from "react";
import {
  type FirmwareAlert,
  type FirmwareAlerts,
  getFirmwareAlerts,
} from "./api";
import { Pictogram } from "./components/Pictogram";
import { Section } from "./components/controls";
import { useT } from "./i18n";

/** Bouclier coché : aucune alerte. */
function ShieldIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="16"
      height="16"
      aria-hidden="true"
      focusable="false"
    >
      <path d="M8 1.75 2.75 3.5v4.25c0 3 2.25 5.25 5.25 6.5 3-1.25 5.25-3.5 5.25-6.5V3.5Z" />
      <path d="m5.75 8 1.5 1.5 3-3" />
    </svg>
  );
}

/** Triangle d'avertissement, posé sur la tuile de l'appareil. */
function WarningIcon() {
  return (
    <svg
      viewBox="0 0 16 16"
      width="16"
      height="16"
      aria-hidden="true"
      focusable="false"
    >
      <path d="M8 2.25 1.75 13.25h12.5Z" />
      <path d="M8 6.5v3M8 11.4v.1" />
    </svg>
  );
}

export function useFirmwareAlerts(): FirmwareAlerts | null {
  const [data, setData] = useState<FirmwareAlerts | null>(null);
  useEffect(() => {
    getFirmwareAlerts()
      .then(setData)
      .catch(() => setData(null));
  }, []);
  return data;
}

/** La section entière : les cartes, ou une ligne « tout va bien ». */
export default function FirmwareAlertsSection(props: {
  data: FirmwareAlerts | null;
}) {
  const t = useT();
  const { data } = props;
  if (!data) return null;
  if (!data.enabled || data.alerts.length === 0) {
    const text = !data.enabled
      ? t.firmware.off
      : data.updated
        ? t.firmware.clear
        : t.firmware.clearNever;
    return (
      <p className={`fw-clear${data.enabled ? "" : " off"}`} role="status">
        <ShieldIcon />
        {text}
      </p>
    );
  }
  return (
    <Section title={t.firmware.sectionTitle}>
      <ul className="fw-list">
        {data.alerts.map((alert, i) => (
          <AlertCard
            key={`${alert.deviceId}|${alert.firmware}`}
            alert={alert}
            index={i}
          />
        ))}
      </ul>
    </Section>
  );
}

function AlertCard(props: { alert: FirmwareAlert; index: number }) {
  const { alert } = props;
  const t = useT();
  const hours = t.compare.hours;
  const upcoming = alert.stance === "upcoming";
  const high = alert.severity === "high" || alert.drop >= 30;
  const top = Math.max(alert.beforeMedian, alert.median) || 1;
  const before = alert.before || "";
  const evidence = [t.firmware.evidence(alert.reports, alert.beforeReports)];
  if (alert.pairs > 0) evidence.push(t.firmware.pairs(alert.pairs));

  return (
    <li
      className={`fw-card ${upcoming ? "upcoming" : "installed"}${high ? " high" : ""}`}
      style={{ "--i": props.index } as CSSProperties}
    >
      <div className="device-head">
        <div className="device-tile fw-tile">
          <Pictogram kind={alert.kind} />
          <span className="fw-tile-badge">
            <WarningIcon />
          </span>
        </div>
        <div className="device-text">
          <div className="fw-title">
            {upcoming
              ? t.firmware.upcomingTitle(alert.firmware)
              : t.firmware.installedTitle(alert.firmware)}
          </div>
          <div className="device-meta" title={alert.deviceName}>
            {alert.deviceName}
            {!alert.connected && ` · ${t.firmware.disconnected}`}
          </div>
        </div>
        <span
          className="fw-drop"
          aria-label={t.firmware.dropLabel(
            alert.drop,
            hours(alert.beforeMedian),
            hours(alert.median),
          )}
        >
          {t.firmware.drop(alert.drop)}
        </span>
      </div>

      <div
        className="fw-bars"
        role="img"
        aria-label={t.firmware.dropLabel(
          alert.drop,
          hours(alert.beforeMedian),
          hours(alert.median),
        )}
      >
        <Bar
          label={before ? t.firmware.versionLabel(before) : "—"}
          tag={
            upcoming && before === alert.installed
              ? t.firmware.yours
              : undefined
          }
          value={alert.beforeMedian}
          top={top}
          text={hours(alert.beforeMedian)}
        />
        <Bar
          label={t.firmware.versionLabel(alert.firmware)}
          tag={upcoming ? undefined : t.firmware.yours}
          value={alert.median}
          top={top}
          text={hours(alert.median)}
          after
        />
      </div>

      <p className="fw-advice">
        {upcoming
          ? t.firmware.upcomingAdvice(alert.installed)
          : t.firmware.installedAdvice(before)}
      </p>
      <p className="fw-evidence">{evidence.join(" · ")}</p>
    </li>
  );
}

function Bar(props: {
  label: string;
  tag?: string;
  value: number;
  top: number;
  text: string;
  after?: boolean;
}) {
  return (
    <div className={`fw-bar${props.after ? " after" : ""}`}>
      <span className="fw-bar-label">
        {props.label}
        {props.tag && <span className="fw-bar-tag">{props.tag}</span>}
      </span>
      <span className="fw-bar-track">
        <span
          className="fw-bar-fill"
          style={
            {
              "--w": `${Math.max(4, (props.value / props.top) * 100)}%`,
            } as CSSProperties
          }
        />
      </span>
      <span className="fw-bar-value">{props.text}</span>
    </div>
  );
}
