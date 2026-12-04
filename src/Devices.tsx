// Écran « Tous les appareils » de la fenêtre de réglages : chaque appareil
// que BatteryStack a déjà détecté, connecté ou non, avec sa dernière batterie
// connue. On y arrive depuis la section « Appareils » des réglages ou par
// « Tous les appareils… » dans le menu du tray.
import type { KnownDevice, Settings } from "./api";
import { KnownDeviceRow } from "./components/KnownDeviceRow";
import { Pictogram } from "./components/Pictogram";
import { Section } from "./components/controls";
import { presenceSummary, splitByPresence } from "./known";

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
}) {
  const { known, settings, now } = props;
  const { connected, away } = splitByPresence(known);
  const thresholdOf = (id: string) =>
    settings.deviceThresholds[id] ?? settings.lowBatteryThreshold;

  return (
    <main className="app page-enter">
      <header className="header page-header">
        <button
          type="button"
          className="back-button"
          onClick={props.onBack}
          aria-label="Retour aux réglages"
          title="Retour aux réglages"
        >
          <BackIcon />
        </button>
        <div className="page-title">
          <h1>Tous les appareils</h1>
          <p className="subtitle" aria-live="polite">
            {presenceSummary(connected.length, away.length)}
          </p>
        </div>
      </header>

      {known.length === 0 ? (
        <div className="card empty">
          <div className="device-tile">
            <Pictogram kind="other" />
          </div>
          <div>
            <div className="setting-title">Aucun appareil pour l'instant</div>
            <p className="setting-description">
              Dès qu'un casque, une souris ou une manette est détecté, BatteryStack s'en souvient
              et l'affiche ici, même quand il est éteint.
            </p>
          </div>
        </div>
      ) : (
        <>
          <Section title="Connectés">
            {connected.length === 0 ? (
              <p className="known-empty">
                Aucun appareil connecté. Allume-le ou branche son dongle, il passe ici à la
                prochaine lecture.
              </p>
            ) : (
              <ul className="card known-list">
                {connected.map((d) => (
                  <KnownDeviceRow key={d.id} device={d} threshold={thresholdOf(d.id)} now={now} />
                ))}
              </ul>
            )}
          </Section>

          {away.length > 0 && (
            <Section title="Non connectés">
              <ul className="card known-list">
                {away.map((d) => (
                  <KnownDeviceRow
                    key={d.id}
                    device={d}
                    threshold={thresholdOf(d.id)}
                    now={now}
                    onForget={() => props.onForget(d.id)}
                  />
                ))}
              </ul>
              <p className="known-note">
                La batterie affichée est la dernière lue. Un appareil oublié revient tout seul
                s'il est de nouveau détecté.
              </p>
            </Section>
          )}
        </>
      )}
    </main>
  );
}
