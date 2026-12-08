// Réglages de l'appli : ce qui vaut pour tous les appareils (alertes, widget,
// raccourcis, langue…). Ce qui ne concerne qu'un appareil est dans sa fiche.
import { useState } from "react";
import type { Device, Settings } from "../api";
import { Integrations } from "../components/Integrations";
import { ShortcutField } from "../components/ShortcutField";
import { VoiceButton } from "../components/VoiceButton";
import { WidgetThemePicker } from "../components/WidgetThemePicker";
import { Section, Segmented, Select, SettingRow, Slider, Switch } from "../components/controls";
import { type LanguageChoice, useLang, useT } from "../i18n";
import { navigate } from "../router";
import { BackIcon } from "./icons";
import { useScreensT } from "./messages";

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

export default function AppSettings(props: {
  settings: Settings;
  update: (patch: Partial<Settings>) => void;
  autostart: boolean;
  onAutostart: (on: boolean) => void;
  /** Appareils connectés, pour l'aperçu des intégrations. */
  devices: Device[];
  error: string | null;
}) {
  const { settings, update } = props;
  const t = useT();
  const s = useScreensT();
  const lang = useLang();
  // Valeur du curseur en cours de glissement (null = pas de glissement).
  const [draft, setDraft] = useState<number | null>(null);
  const threshold = draft ?? settings.lowBatteryThreshold;
  const commitThreshold = () => {
    if (draft === null) return;
    if (draft !== settings.lowBatteryThreshold) update({ lowBatteryThreshold: draft });
    setDraft(null);
  };

  return (
    <main className="app page-enter">
      <header className="header page-header">
        <button
          type="button"
          className="back-button"
          onClick={() => navigate({ screen: "accueil" })}
          aria-label={s.settings.back}
          title={s.settings.back}
        >
          <BackIcon />
        </button>
        <div className="page-title">
          <h1>{s.settings.title}</h1>
          <p className="subtitle">{s.settings.intro}</p>
        </div>
      </header>

      {props.error && (
        <div className="info-bar" role="alert">
          <strong>{t.saveFailed}</strong> {props.error}
        </div>
      )}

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
                onInput={setDraft}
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
          <SettingRow
            title={t.firmware.settingTitle}
            description={t.firmware.settingDescription}
            control={
              <Switch
                label={t.firmware.settingTitle}
                checked={settings.communityAlerts}
                onChange={(on) => update({ communityAlerts: on })}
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

      <Section title={s.settings.shortcuts}>
        <div className="card">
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
            title={t.autostart}
            control={
              <Switch label={t.autostart} checked={props.autostart} onChange={props.onAutostart} />
            }
          />
        </div>
      </Section>

      <Section title={t.sections.integrations}>
        <Integrations
          settings={settings}
          devices={props.devices.filter((d) => !settings.hiddenDevices.includes(d.id))}
          update={update}
        />
      </Section>
    </main>
  );
}
