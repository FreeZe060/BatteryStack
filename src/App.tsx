import { useEffect, useState } from "react";
import {
  type Device,
  type DeviceWeek,
  type HealthView,
  type Estimate,
  type KnownDevice,
  type RecordsReport,
  type Sample,
  type Settings,
  type View,
  forgetDevice,
  getAutostart,
  getDevices,
  getHealth,
  getWarranties,
  type WarrantyView,
  type Purchase,
  getEnergy,
  type EnergyView,
  getEstimates,
  getAnomalies,
  type Anomaly,
  getHistory,
  getKnownDevices,
  getRecords,
  getSettings,
  getWeekReport,
  onDevicesUpdated,
  onShowView,
  refresh,
  saveSettings,
  setAutostart as setAutostartEnabled,
} from "./api";
import Compare from "./Compare";
import Devices from "./Devices";
import Diagnostic from "./Diagnostic";
import { DeviceCard } from "./components/DeviceCard";
import { KnownDeviceRow } from "./components/KnownDeviceRow";
import { ShortcutField } from "./components/ShortcutField";
import { VoiceButton } from "./components/VoiceButton";
import { HistoryChart } from "./components/HistoryChart";
import { WeekReport } from "./components/WeekReport";
import { BatteryHealth } from "./components/BatteryHealth";
import { Records } from "./components/Records";
import { EnergyReport } from "./components/EnergyReport";
import { Pictogram } from "./components/Pictogram";
import { Integrations } from "./components/Integrations";
import { WidgetThemePicker } from "./components/WidgetThemePicker";
import {
  Section,
  Segmented,
  Select,
  SettingRow,
  Slider,
  Switch,
} from "./components/controls";
import { type LanguageChoice, useLang, useT } from "./i18n";

const INTERVALS = [30, 60, 300, 900];

/** Petite fenêtre : l'option « suivre Windows » du choix de langue. */
function WindowsIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <rect x="1.5" y="2.5" width="13" height="9" rx="1.5" />
      <path d="M5.5 14h5M8 11.5V14" />
    </svg>
  );
}

/** Appareils non connectés montrés directement dans les réglages ; le reste
 * est dans l'écran « Tous les appareils ». */
const AWAY_PREVIEW = 3;

/** Écran demandé par l'adresse (`index.html#appareils`, voir window.rs). */
const viewFromHash = (): View => {
  const hash = window.location.hash.slice(1);
  return hash === "appareils" || hash === "diagnostic" || hash === "comparer" ? hash : "reglages";
};

function ChevronIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="m6 3 5 5-5 5" />
    </svg>
  );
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
  const t = useT();
  const lang = useLang();
  const timeFormat = new Intl.DateTimeFormat(t.locale, { hour: "2-digit", minute: "2-digit" });
  const [devices, setDevices] = useState<Device[]>([]);
  const [readAt, setReadAt] = useState<Date | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [autostart, setAutostart] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [thresholdDraft, setThresholdDraft] = useState<number | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [history, setHistory] = useState<Record<string, Sample[]>>({});
  const [health, setHealth] = useState<Record<string, HealthView>>({});
  const [warranties, setWarranties] = useState<Record<string, WarrantyView>>({});
  const [energy, setEnergy] = useState<Record<string, EnergyView>>({});
  const [estimates, setEstimates] = useState<Record<string, Estimate>>({});
  const [anomalies, setAnomalies] = useState<Record<string, Anomaly>>({});
  const [weeks, setWeeks] = useState<DeviceWeek[]>([]);
  const [records, setRecords] = useState<RecordsReport>({ devices: [], badges: [] });
  const [known, setKnown] = useState<KnownDevice[]>([]);
  const [view, setView] = useState<View>(viewFromHash);
  // « Signaler un appareil » depuis l'état vide : l'écran des appareils
  // s'ouvre directement sur la section « Contribuer ».
  const [focusReport, setFocusReport] = useState(false);
  // Heure de référence des « vu il y a… », avancée chaque minute.
  const [now, setNow] = useState(() => new Date());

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
      // Et peut-être complété le mois en cours du registre de santé.
      getHealth()
        .then(setHealth)
        .catch(() => {});
      // Et peut-être compté une recharge dans le bilan énergie.
      getEnergy()
        .then(setEnergy)
        .catch(() => {});
      // Et donc changé le temps restant appris sur cette courbe.
      getEstimates()
        .then(setEstimates)
        .catch(() => {});
      // Et peut-être révélé une décharge inhabituelle.
      getAnomalies()
        .then(setAnomalies)
        .catch(() => {});
      // Et le bilan de la semaine, calculé sur la même courbe.
      getWeekReport()
        .then(setWeeks)
        .catch(() => {});
      // Et peut-être battu un record ou débloqué un badge.
      getRecords()
        .then(setRecords)
        .catch(() => {});
      // Un appareil vient peut-être d'apparaître ou de disparaître.
      getKnownDevices()
        .then(setKnown)
        .catch(() => {});
      setNow(new Date());
    };
    getSettings().then(setSettings).catch((e) => setError(String(e)));
    getDevices().then(receive);
    getAutostart()
      .then(setAutostart)
      .catch(() => setAutostart(false));
    const unlisten = onDevicesUpdated(receive);
    // Menu du tray « Tous les appareils… » ou « Réglages… », fenêtre déjà ouverte.
    const unlistenView = onShowView(setView);
    const tick = window.setInterval(() => setNow(new Date()), 60_000);
    return () => {
      unlisten.then((stop) => stop());
      unlistenView.then((stop) => stop());
      window.clearInterval(tick);
    };
  }, []);

  // Chaque changement d'écran repart du haut, et l'adresse suit : un
  // rechargement de la page (F5) garde le même écran.
  useEffect(() => {
    window.history.replaceState(null, "", view === "reglages" ? "#" : `#${view}`);
    // Sauf si l'écran doit s'ouvrir sur « Contribuer » (Devices s'en charge).
    if (!(view === "appareils" && focusReport)) window.scrollTo(0, 0);
  }, [view]);

  // Chaque modification est enregistrée tout de suite : pas de bouton « Valider ».
  // Garantie : recalculée par Rust quand une date d'achat change ou que la
  // santé bouge (nouvelle lecture).
  useEffect(() => {
    getWarranties()
      .then(setWarranties)
      .catch(() => {});
  }, [settings?.purchases, health]);

  const setPurchase = (id: string, purchase: Purchase | undefined) => {
    if (!settings) return;
    const purchases = { ...settings.purchases };
    if (purchase) purchases[id] = purchase;
    else delete purchases[id];
    update({ purchases });
  };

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
      setAutostart(await setAutostartEnabled(on));
    } catch (e) {
      setError(String(e));
    }
  };

  const forget = async (id: string) => {
    try {
      setKnown(await forgetDevice(id));
      // Ses réglages (seuil, masqué) ont été retirés côté Rust.
      setSettings(await getSettings());
      setError(null);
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
        <p className="loading">{error ?? t.loading}</p>
      </main>
    );
  }

  if (view === "appareils") {
    return (
      <Devices
        known={known}
        settings={settings}
        now={now}
        onBack={() => {
          setFocusReport(false);
          setView("reglages");
        }}
        onForget={forget}
        focusReport={focusReport}
      />
    );
  }

  if (view === "comparer") {
    return <Compare known={known} health={health} onBack={() => setView("reglages")} />;
  }

  if (view === "diagnostic") {
    return <Diagnostic onBack={() => setView("reglages")} />;
  }

  const away = known.filter((d) => !d.connected);

  return (
    <main className="app">
      <header className="header">
        <div>
          <h1>BatteryStack</h1>
          <p className="subtitle" aria-live="polite">
            {t.summaryLine(devices.length, readAt && timeFormat.format(readAt))}
          </p>
        </div>
        <button
          type="button"
          className={`button${refreshing ? " spinning" : ""}`}
          onClick={onRefresh}
          disabled={refreshing}
        >
          <RefreshIcon />
          {t.refresh}
        </button>
      </header>

      {error && (
        <div className="info-bar" role="alert">
          <strong>{t.saveFailed}</strong> {error}
        </div>
      )}

      <Section title={t.sections.devices}>
        {devices.length === 0 ? (
          <div className="card empty">
            <div className="device-tile">
              <Pictogram kind="other" />
            </div>
            <div>
              <div className="setting-title">
                {away.length > 0 ? t.empty.noneConnected : t.empty.title}
              </div>
              <p className="setting-description">{t.empty.body}</p>
              <button
                type="button"
                className="link-button"
                onClick={() => {
                  setFocusReport(true);
                  setView("appareils");
                }}
              >
                {t.report.emptyLink}
              </button>
            </div>
          </div>
        ) : (
          <ul className="device-list">
            {devices.map((d) => (
              <DeviceCard
                key={d.id}
                device={d}
                estimate={estimates[d.id]}
                anomaly={anomalies[d.id]}
                defaultThreshold={threshold}
                ownThreshold={settings.deviceThresholds[d.id]}
                onThresholdChange={(value) => setDeviceThreshold(d.id, value)}
                shownInTray={!settings.hiddenDevices.includes(d.id)}
                onToggleTray={(shown) => setShownInTray(d.id, shown)}
              />
            ))}
          </ul>
        )}

        {away.length > 0 && (
          <ul className="card known-list away-preview" aria-label={t.known.awayTitle}>
            {away.slice(0, AWAY_PREVIEW).map((d) => (
              <KnownDeviceRow
                key={d.id}
                device={d}
                threshold={settings.deviceThresholds[d.id] ?? threshold}
                now={now}
              />
            ))}
          </ul>
        )}

        {known.length > 0 && (
          <button type="button" className="card nav-row" onClick={() => setView("appareils")}>
            <span>
              <span className="setting-title">{t.known.title}</span>
              <span className="setting-description">
                {away.length > AWAY_PREVIEW
                  ? t.known.navMore(away.length - AWAY_PREVIEW)
                  : t.known.navDescription}
              </span>
            </span>
            <span className="nav-count">{known.length}</span>
            <ChevronIcon />
          </button>
        )}

        {known.length > 0 && (
          <button
            type="button"
            className="card nav-row diag-nav"
            onClick={() => setView("diagnostic")}
          >
            <span>
              <span className="setting-title">{t.diagnostic.title}</span>
              <span className="setting-description">{t.diagnostic.navDescription}</span>
            </span>
            <ChevronIcon />
          </button>
        )}
      </Section>

      <Section title={t.sections.week}>
        <WeekReport
          weeks={weeks.filter((w) => !settings.hiddenDevices.includes(w.id))}
          // Connectés d'abord, puis ceux qui ne le sont pas, sans doublon.
          devices={[...devices, ...known.filter((k) => !devices.some((d) => d.id === k.id))]}
          history={history}
          now={now}
          footer={
            <SettingRow
              title={t.week.toggle}
              description={t.week.toggleDescription}
              control={
                <Switch
                  label={t.week.toggle}
                  checked={settings.weeklyReport}
                  onChange={(on) => update({ weeklyReport: on })}
                />
              }
            />
          }
        />
      </Section>

      <Section title={t.sections.records}>
        <Records
          badges={records.badges}
          records={records.devices.filter((r) => !settings.hiddenDevices.includes(r.id))}
          // Connectés d'abord, puis ceux qui ne le sont pas, sans doublon.
          devices={[...devices, ...known.filter((k) => !devices.some((d) => d.id === k.id))]}
        />
      </Section>

      <Section title={t.sections.history}>
        <HistoryChart
          devices={devices}
          history={history}
          thresholdOf={() => threshold}
        />
      </Section>

      <Section title={t.sections.health}>
        <BatteryHealth
          // Connectés d'abord, puis ceux qui ne le sont pas, sans doublon.
          devices={[...devices, ...known.filter((k) => !devices.some((d) => d.id === k.id))]}
          health={health}
          purchases={settings.purchases}
          warranties={warranties}
          onPurchaseChange={setPurchase}
        />
        <button type="button" className="card nav-row compare-nav" onClick={() => setView("comparer")}>
          <span>
            <span className="setting-title">{t.compare.navTitle}</span>
            <span className="setting-description">{t.compare.navDescription}</span>
          </span>
          <ChevronIcon />
        </button>
      </Section>

      <Section title={t.sections.energy}>
        <EnergyReport
          devices={[...devices, ...known.filter((k) => !devices.some((d) => d.id === k.id))]}
          energy={energy}
          now={now}
        />
      </Section>

      <Section title={t.sections.alerts}>
        <div className="card">
          <SettingRow
            title={t.threshold.title}
            description={t.threshold.description}
            control={<span className="value-badge">{t.percent(threshold)}</span>}
            below={
              // Le curseur ne met à jour que l'affichage pendant le glissement ;
              // on enregistre une seule fois, quand on le lâche.
              <Slider
                label={t.threshold.title}
                valueText={t.percent(threshold)}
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
            title={t.notify.title}
            description={t.notify.description}
            control={
              <Switch
                label={t.notify.title}
                checked={settings.notifyLowBattery}
                onChange={(on) => update({ notifyLowBattery: on })}
              />
            }
          />
          <SettingRow
            title={t.fullCharge.title}
            description={t.fullCharge.description}
            control={
              <Switch
                label={t.fullCharge.label}
                checked={settings.notifyFullCharge}
                onChange={(on) => update({ notifyFullCharge: on })}
              />
            }
          />
          <SettingRow
            title={t.anomaly.title}
            description={t.anomaly.description}
            control={
              <Switch
                label={t.anomaly.label}
                checked={settings.notifyAnomaly}
                onChange={(on) => update({ notifyAnomaly: on })}
              />
            }
          />
          <SettingRow
            title={t.gameMode.title}
            description={t.gameMode.description}
            control={
              <Switch
                label={t.gameMode.title}
                checked={settings.quietInFullscreen}
                onChange={(on) => update({ quietInFullscreen: on })}
              />
            }
          />
        </div>
      </Section>

      <Section title={t.sections.display}>
        <div className="card">
          <SettingRow
            title={t.widget.title}
            description={t.widget.description}
            control={
              <Switch
                label={t.widget.title}
                checked={settings.taskbarWidget}
                onChange={(on) => update({ taskbarWidget: on })}
              />
            }
          />
          {settings.taskbarWidget && (
            <SettingRow
              title={t.widgetTheme.title}
              description={t.widgetTheme.description}
              below={
                <WidgetThemePicker
                  value={settings.widgetTheme}
                  threshold={settings.lowBatteryThreshold}
                  onChange={(widgetTheme) => update({ widgetTheme })}
                />
              }
            />
          )}
        </div>
      </Section>

      <Section title={t.sections.general}>
        <div className="card">
          <SettingRow
            title={t.language.title}
            description={
              settings.language === "auto"
                ? t.language.auto(t.language.names[lang])
                : t.language.forced
            }
            below={
              <Segmented<LanguageChoice>
                label={t.language.title}
                value={settings.language}
                onChange={(language) => update({ language })}
                options={[
                  {
                    value: "auto",
                    label: t.language.autoOption,
                    icon: <WindowsIcon />,
                    // Rappelle la langue détectée, sans avoir à lire la description.
                    hint: settings.language === "auto" ? lang.toUpperCase() : undefined,
                  },
                  // Chaque langue est écrite dans sa propre langue, comme dans Windows.
                  { value: "fr", label: "Français" },
                  { value: "en", label: "English" },
                ]}
              />
            }
          />
          <SettingRow
            title={t.interval.title}
            description={t.interval.description}
            control={
              <Select
                label={t.interval.title}
                value={settings.pollIntervalSecs}
                options={INTERVALS.map((value) => ({ value, label: t.interval.options[value] }))}
                onChange={(secs) => update({ pollIntervalSecs: secs })}
              />
            }
          />
          <SettingRow
            title={t.shortcut.title}
            description={t.shortcut.description}
            control={
              <ShortcutField
                value={settings.summaryShortcut}
                onChange={(shortcut) => update({ summaryShortcut: shortcut })}
              />
            }
          />
          <SettingRow
            title={t.voice.title}
            description={t.voice.description}
            control={
              <div className="voice-controls">
                <VoiceButton />
                <ShortcutField
                  value={settings.voiceShortcut}
                  onChange={(shortcut) => update({ voiceShortcut: shortcut })}
                />
              </div>
            }
          />
          <SettingRow
            title={t.autostart}
            control={
              <Switch
                label={t.autostart}
                checked={autostart}
                onChange={toggleAutostart}
              />
            }
          />
        </div>
      </Section>

      <Section title={t.sections.integrations}>
        <Integrations
          settings={settings}
          devices={devices.filter((d) => !settings.hiddenDevices.includes(d.id))}
          update={update}
        />
      </Section>
    </main>
  );
}
