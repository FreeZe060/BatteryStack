import { useEffect, useState } from "react";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import DeviceThreshold from "./components/DeviceThreshold";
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
  // Appareil dont le réglage de seuil est ouvert (un seul à la fois).
  const [editing, setEditing] = useState<string | null>(null);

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

  const setDeviceThreshold = (id: string, value: number | undefined) => {
    if (!settings) return;
    // Copie sans l'appareil, puis on le remet s'il a un seuil propre.
    const { [id]: _previous, ...others } = settings.deviceThresholds;
    update({ deviceThresholds: value === undefined ? others : { ...others, [id]: value } });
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
              const own = settings.deviceThresholds[d.id];
              const deviceThreshold = own ?? threshold;
              const open = editing === d.id;
              return (
                <li key={d.id} className={hidden ? "hidden" : undefined}>
                  <div className="device-row">
                    <span className={`level ${levelClass(d.percent, deviceThreshold)}`}>
                      {d.percent} %
                    </span>
                    <span className="name">{d.name}</span>
                    <button
                      type="button"
                      className={`chip${own !== undefined ? " custom" : ""}`}
                      aria-expanded={open}
                      title="Seuil d'alerte de cet appareil"
                      onClick={() => setEditing(open ? null : d.id)}
                    >
                      Alerte {deviceThreshold} %
                    </button>
                    <label className="toggle" title="Afficher dans le tray">
                      <input
                        type="checkbox"
                        checked={!hidden}
                        onChange={() => toggleHidden(d.id)}
                      />
                      Afficher
                    </label>
                  </div>
                  {open && (
                    <DeviceThreshold
                      name={d.name}
                      percent={d.percent}
                      own={own}
                      fallback={settings.lowBatteryThreshold}
                      onChange={(value) => setDeviceThreshold(d.id, value)}
                    />
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <section>
        <h2>Alertes</h2>
        <label className="row">
          Seuil de batterie faible par défaut : <strong>{threshold} %</strong>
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
        <p className="muted hint">
          Chaque appareil peut avoir son propre seuil : clique sur « Alerte » à côté de son nom.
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
