import { useEffect, useState } from "react";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import {
  type Device,
  type Settings,
  getDevices,
  getSettings,
  onDevicesUpdated,
  refresh,
  saveSettings,
} from "./api";

const INTERVALS = [
  { secs: 30, label: "30 secondes" },
  { secs: 60, label: "1 minute" },
  { secs: 300, label: "5 minutes" },
  { secs: 900, label: "15 minutes" },
];

function levelClass(percent: number, threshold: number) {
  if (percent <= threshold) return "low";
  if (percent <= 50) return "mid";
  return "ok";
}

export default function App() {
  const [devices, setDevices] = useState<Device[]>([]);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [autostart, setAutostart] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [thresholdDraft, setThresholdDraft] = useState<number | null>(null);

  // Chargement initial + écoute des mises à jour envoyées par Rust.
  useEffect(() => {
    getSettings().then(setSettings).catch((e) => setError(String(e)));
    getDevices().then(setDevices);
    isEnabled().then(setAutostart).catch(() => setAutostart(false));
    const unlisten = onDevicesUpdated(setDevices);
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  // Chaque modification est enregistrée tout de suite : pas de bouton « Valider ».
  const update = async (patch: Partial<Settings>) => {
    if (!settings) return;
    try {
      setSettings(await saveSettings({ ...settings, ...patch }));
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };

  // Valeur du curseur en cours de glissement (null = pas de glissement).
  const threshold = thresholdDraft ?? settings?.lowBatteryThreshold ?? 0;
  const commitThreshold = () => {
    if (thresholdDraft === null) return;
    if (thresholdDraft !== settings?.lowBatteryThreshold) {
      update({ lowBatteryThreshold: thresholdDraft });
    }
    setThresholdDraft(null);
  };

  const toggleHidden = (id: string) => {
    if (!settings) return;
    const hidden = settings.hiddenDevices.includes(id)
      ? settings.hiddenDevices.filter((h) => h !== id)
      : [...settings.hiddenDevices, id];
    update({ hiddenDevices: hidden });
  };

  const toggleAutostart = async () => {
    try {
      if (autostart) await disable();
      else await enable();
      setAutostart(await isEnabled());
    } catch (e) {
      setError(String(e));
    }
  };

  if (!settings) return <main className="app">Chargement…</main>;

  return (
    <main className="app">
      <header className="header">
        <h1>BatteryStack</h1>
        <button type="button" onClick={() => refresh()}>
          Actualiser
        </button>
      </header>

      <section>
        <h2>Appareils</h2>
        {devices.length === 0 ? (
          <p className="muted">
            Aucun appareil avec batterie détecté. Vérifie qu'il est connecté et que sa batterie
            apparaît dans Paramètres &gt; Bluetooth et appareils.
          </p>
        ) : (
          <ul className="devices">
            {devices.map((d) => {
              const hidden = settings.hiddenDevices.includes(d.id);
              return (
                <li key={d.id} className={hidden ? "hidden" : undefined}>
                  <span className={`level ${levelClass(d.percent, threshold)}`}>
                    {d.percent} %
                  </span>
                  <span className="name">{d.name}</span>
                  <label className="toggle" title="Afficher dans le tray">
                    <input type="checkbox" checked={!hidden} onChange={() => toggleHidden(d.id)} />
                    Afficher
                  </label>
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <section>
        <h2>Alertes</h2>
        <label className="row">
          Seuil de batterie faible : <strong>{threshold} %</strong>
          {/* Le curseur ne met à jour que l'affichage pendant le glissement ;
              on enregistre une seule fois, quand on le lâche. */}
          <input
            type="range"
            min={5}
            max={50}
            step={5}
            value={threshold}
            onChange={(e) => setThresholdDraft(Number(e.target.value))}
            onPointerUp={commitThreshold}
            onKeyUp={commitThreshold}
            onBlur={commitThreshold}
          />
        </label>
        <label className="row inline">
          <input
            type="checkbox"
            checked={settings.notifyLowBattery}
            onChange={(e) => update({ notifyLowBattery: e.target.checked })}
          />
          Notification Windows sous le seuil
        </label>
      </section>

      <section>
        <h2>Affichage</h2>
        <label className="row inline">
          <input
            type="checkbox"
            checked={settings.taskbarWidget}
            onChange={(e) => update({ taskbarWidget: e.target.checked })}
          />
          Widget dans la barre des tâches
        </label>
        <p className="muted hint">
          Une pastille par appareil, à gauche de l'horloge, au lieu d'une icône par appareil dans la
          zone de notification.
        </p>
      </section>

      <section>
        <h2>Général</h2>
        <label className="row">
          Vérifier la batterie toutes les
          <select
            value={settings.pollIntervalSecs}
            onChange={(e) => update({ pollIntervalSecs: Number(e.target.value) })}
          >
            {INTERVALS.map((i) => (
              <option key={i.secs} value={i.secs}>
                {i.label}
              </option>
            ))}
          </select>
        </label>
        <label className="row inline">
          <input type="checkbox" checked={autostart} onChange={toggleAutostart} />
          Lancer au démarrage de Windows
        </label>
      </section>

      {error && <p className="error">{error}</p>}
    </main>
  );
}
