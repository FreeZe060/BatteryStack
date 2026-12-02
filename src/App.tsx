import { useEffect, useState } from "react";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import {
  type Device,
  type Sample,
  type Settings,
  getDevices,
  getHistory,
  getSettings,
  onDevicesUpdated,
  refresh,
  saveSettings,
} from "./api";
import { DeviceCard } from "./components/DeviceCard";
import { ShortcutField } from "./components/ShortcutField";
import { HistoryChart } from "./components/HistoryChart";
import { Pictogram } from "./components/Pictogram";
import { Section, Select, SettingRow, Slider, Switch } from "./components/controls";

const INTERVALS = [
  { value: 30, label: "30 secondes" },
  { value: 60, label: "1 minute" },
  { value: 300, label: "5 minutes" },
  { value: 900, label: "15 minutes" },
];

const timeFormat = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit" });

/** « 2 appareils, lus à 17:08 » sous le titre. */
function summary(count: number, readAt: Date | null) {
  const devices =
    count === 0 ? "Aucun appareil" : count === 1 ? "1 appareil" : `${count} appareils`;
  if (!readAt) return devices;
  const read = count > 1 ? "lus" : "lu";
  return `${devices}, ${read} à ${timeFormat.format(readAt)}`;
}

function RefreshIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9" />
      <path d="M12.5 1.8v2.6H9.9" />
    </svg>
  );
}

export default function App() {
  const [devices, setDevices] = useState<Device[]>([]);
  const [readAt, setReadAt] = useState<Date | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [autostart, setAutostart] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [thresholdDraft, setThresholdDraft] = useState<number | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [history, setHistory] = useState<Record<string, Sample[]>>({});

  // Chargement initial + écoute des mises à jour envoyées par Rust.
  useEffect(() => {
    const receive = (list: Device[]) => {
      setDevices(list);
      setReadAt(new Date());
      setRefreshing(false);
      // Une nouvelle lecture a peut-être ajouté un point à la courbe.
      getHistory()
        .then(setHistory)
        .catch(() => {});
    };
    getSettings().then(setSettings).catch((e) => setError(String(e)));
    getDevices().then(receive);
    isEnabled().then(setAutostart).catch(() => setAutostart(false));
    const unlisten = onDevicesUpdated(receive);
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
  // Les jauges des appareils suivent ce brouillon en direct.
  const threshold = thresholdDraft ?? settings?.lowBatteryThreshold ?? 0;
  const commitThreshold = () => {
    if (thresholdDraft === null) return;
    if (thresholdDraft !== settings?.lowBatteryThreshold) {
      update({ lowBatteryThreshold: thresholdDraft });
    }
    setThresholdDraft(null);
  };

  const setShownInTray = (id: string, shown: boolean) => {
    if (!settings) return;
    const others = settings.hiddenDevices.filter((h) => h !== id);
    update({ hiddenDevices: shown ? others : [...others, id] });
  };

  const setDeviceThreshold = (id: string, value: number | undefined) => {
    if (!settings) return;
    // Copie sans l'appareil, puis on le remet s'il a un seuil propre.
    const { [id]: _previous, ...others } = settings.deviceThresholds;
    update({ deviceThresholds: value === undefined ? others : { ...others, [id]: value } });
  };

  const toggleAutostart = async (on: boolean) => {
    try {
      if (on) await enable();
      else await disable();
      setAutostart(await isEnabled());
    } catch (e) {
      setError(String(e));
    }
  };

  const onRefresh = () => {
    setRefreshing(true);
    refresh().catch((e) => setError(String(e)));
    // Filet de sécurité : la rotation s'arrête même si aucune lecture n'arrive.
    window.setTimeout(() => setRefreshing(false), 4000);
  };

  if (!settings) {
    return (
      <main className="app">
        <p className="loading">{error ?? "Chargement…"}</p>
      </main>
    );
  }

  return (
    <main className="app">
      <header className="header">
        <div>
          <h1>BatteryStack</h1>
          <p className="subtitle" aria-live="polite">
            {summary(devices.length, readAt)}
          </p>
        </div>
        <button
          type="button"
          className={`button${refreshing ? " spinning" : ""}`}
          onClick={onRefresh}
          disabled={refreshing}
        >
          <RefreshIcon />
          Actualiser
        </button>
      </header>

      {error && (
        <div className="info-bar" role="alert">
          <strong>Le réglage n'a pas été enregistré.</strong> {error}
        </div>
      )}

      <Section title="Appareils">
        {devices.length === 0 ? (
          <div className="card empty">
            <div className="device-tile">
              <Pictogram kind="other" />
            </div>
            <div>
              <div className="setting-title">Aucun appareil détecté</div>
              <p className="setting-description">
                Allume ton casque ou ta souris et vérifie que son dongle est branché. Un appareil
                Bluetooth doit afficher sa batterie dans Paramètres &gt; Bluetooth et appareils.
              </p>
            </div>
          </div>
        ) : (
          <ul className="device-list">
            {devices.map((d) => (
              <DeviceCard
                key={d.id}
                device={d}
                defaultThreshold={threshold}
                ownThreshold={settings.deviceThresholds[d.id]}
                onThresholdChange={(value) => setDeviceThreshold(d.id, value)}
                shownInTray={!settings.hiddenDevices.includes(d.id)}
                onToggleTray={(shown) => setShownInTray(d.id, shown)}
              />
            ))}
          </ul>
        )}
      </Section>

      <Section title="Historique sur 7 jours">
        <HistoryChart
          devices={devices}
          history={history}
          thresholdOf={() => threshold}
        />
      </Section>

      <Section title="Alertes">
        <div className="card">
          <SettingRow
            title="Seuil de batterie faible"
            description="Pour les appareils sans seuil propre. Règle le seuil d'un appareil depuis sa carte."
            control={<span className="value-badge">{threshold} %</span>}
            below={
              // Le curseur ne met à jour que l'affichage pendant le glissement ;
              // on enregistre une seule fois, quand on le lâche.
              <Slider
                label="Seuil de batterie faible"
                valueText={`${threshold} %`}
                min={5}
                max={50}
                step={5}
                value={threshold}
                onInput={setThresholdDraft}
                onCommit={commitThreshold}
              />
            }
          />
          <SettingRow
            title="Notification Windows"
            description="Prévient quand un appareil passe sous le seuil."
            control={
              <Switch
                label="Notification Windows"
                checked={settings.notifyLowBattery}
                onChange={(on) => update({ notifyLowBattery: on })}
              />
            }
          />
          <SettingRow
            title="Charge terminée"
            description="Prévient quand un appareil en charge atteint 100 %, pour le débrancher."
            control={
              <Switch
                label="Notification de charge terminée"
                checked={settings.notifyFullCharge}
                onChange={(on) => update({ notifyFullCharge: on })}
              />
            }
          />
          <SettingRow
            title="Mode jeu"
            description="Aucune notification pendant un jeu, une vidéo ou une présentation en plein écran. Elles arrivent à la sortie, regroupées en une seule."
            control={
              <Switch
                label="Mode jeu"
                checked={settings.quietInFullscreen}
                onChange={(on) => update({ quietInFullscreen: on })}
              />
            }
          />
        </div>
      </Section>

      <Section title="Affichage">
        <div className="card">
          <SettingRow
            title="Widget dans la barre des tâches"
            description="Une pastille par appareil, à gauche de l'horloge, au lieu d'une icône par appareil dans la zone de notification."
            control={
              <Switch
                label="Widget dans la barre des tâches"
                checked={settings.taskbarWidget}
                onChange={(on) => update({ taskbarWidget: on })}
              />
            }
          />
        </div>
      </Section>

      <Section title="Général">
        <div className="card">
          <SettingRow
            title="Fréquence de lecture"
            description="Plus c'est espacé, moins l'appli consomme."
            control={
              <Select
                label="Fréquence de lecture"
                value={settings.pollIntervalSecs}
                options={INTERVALS}
                onChange={(secs) => update({ pollIntervalSecs: secs })}
              />
            }
          />
          <SettingRow
            title="Résumé des batteries"
            description="Ce raccourci affiche toutes les batteries d'un coup, de n'importe où. Retour arrière pour le désactiver."
            control={
              <ShortcutField
                value={settings.summaryShortcut}
                onChange={(shortcut) => update({ summaryShortcut: shortcut })}
              />
            }
          />
          <SettingRow
            title="Lancer au démarrage de Windows"
            control={
              <Switch
                label="Lancer au démarrage de Windows"
                checked={autostart}
                onChange={toggleAutostart}
              />
            }
          />
        </div>
      </Section>
    </main>
  );
}
