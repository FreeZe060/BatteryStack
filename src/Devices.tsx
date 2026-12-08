// Écran « Tous les appareils » de la fenêtre de réglages : chaque appareil
// que BatteryStack a déjà détecté, connecté ou non, avec sa dernière batterie
// connue. On y arrive depuis la section « Appareils » des réglages ou par
// « Tous les appareils… » dans le menu du tray.
import { useEffect, useRef, useState } from "react";
import type { KnownDevice, Settings } from "./api";
import { KnownDeviceRow } from "./components/KnownDeviceRow";
import { ReportDevices } from "./components/ReportDevices";
import { Pictogram } from "./components/Pictogram";
import { Section } from "./components/controls";
import { splitByPresence } from "./known";
import { useT } from "./i18n";
import DeviceLife from "./life/DeviceLife";
import Resale from "./life/Resale";
import Parts from "./life/Parts";
import { useLifeT } from "./life/messages";

export function BackIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M10 3 5 8l5 5" />
    </svg>
  );
}

export default function Devices(props: {
  known: KnownDevice[];
  settings: Settings;
  now: Date;
  onBack: () => void;
  onForget: (id: string) => void;
  /** Arrivé par « Signaler un appareil » : on descend jusqu'à la section. */
  focusReport?: boolean;
}) {
  const { known, settings, now } = props;
  const t = useT();
  const life = useLifeT();
  // Appareil dont la fiche est ouverte (null : la liste).
  const [open, setOpen] = useState<string | null>(null);
  const { connected, away } = splitByPresence(known);
  const thresholdOf = (id: string) =>
    settings.deviceThresholds[id] ?? settings.lowBatteryThreshold;
  const reportRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (props.focusReport) reportRef.current?.scrollIntoView({ block: "start" });
  }, [props.focusReport]);
  useEffect(() => {
    window.scrollTo(0, 0);
  }, [open]);

  const opened = open ? known.find((d) => d.id === open) : undefined;
  if (opened) {
    return (
      <DeviceLife device={opened} now={now} onBack={() => setOpen(null)}>
        <Resale device={opened} now={now} />
        <Parts device={opened} />
      </DeviceLife>
    );
  }

  return (
    <main className="app page-enter">
      <header className="header page-header">
        <button
          type="button"
          className="back-button"
          onClick={props.onBack}
          aria-label={t.known.back}
          title={t.known.back}
        >
          <BackIcon />
        </button>
        <div className="page-title">
          <h1>{t.known.title}</h1>
          <p className="subtitle" aria-live="polite">
            {t.known.presence(connected.length, away.length)}
          </p>
        </div>
      </header>

      {known.length === 0 ? (
        <div className="card empty">
          <div className="device-tile">
            <Pictogram kind="other" />
          </div>
          <div>
            <div className="setting-title">{t.known.emptyTitle}</div>
            <p className="setting-description">{t.known.emptyBody}</p>
          </div>
        </div>
      ) : (
        <>
          <Section title={t.known.connectedTitle}>
            {connected.length === 0 ? (
              <p className="known-empty">{t.known.noneConnected}</p>
            ) : (
              <ul className="card known-list">
                {connected.map((d) => (
                  <KnownDeviceRow
                    key={d.id}
                    device={d}
                    threshold={thresholdOf(d.id)}
                    now={now}
                    onOpen={() => setOpen(d.id)}
                    openLabel={life.open(d.name)}
                  />
                ))}
              </ul>
            )}
          </Section>

          {away.length > 0 && (
            <Section title={t.known.awaySection}>
              <ul className="card known-list">
                {away.map((d) => (
                  <KnownDeviceRow
                    key={d.id}
                    device={d}
                    threshold={thresholdOf(d.id)}
                    now={now}
                    onForget={() => props.onForget(d.id)}
                    onOpen={() => setOpen(d.id)}
                    openLabel={life.open(d.name)}
                  />
                ))}
              </ul>
              <p className="known-note">{t.known.note}</p>
            </Section>
          )}
        </>
      )}

      <div ref={reportRef} className="report-anchor">
        <Section title={t.report.section}>
          <ReportDevices />
        </Section>
      </div>
    </main>
  );
}
