// Fiche d'un appareil : tout ce qui le concerne, au même endroit.
//
// En-tête commun (pictogramme, nom, grand pourcentage, temps restant, jauge),
// puis trois onglets :
// - Aperçu : décharge inhabituelle, courbe, sa semaine ;
// - Santé : santé et garantie, records, énergie, comparaison, sa vie (journal,
//   revente, pièces : src/life/) ;
// - Réglages : son seuil, son icône dans la barre des tâches, l'oublier.
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { KnownDevice, Purchase } from "../api";
import { BatteryHealth } from "../components/BatteryHealth";
import {
  AnomalyNote,
  BatteryGauge,
  BoltIcon,
  DeviceMeta,
  batteryLevel,
  describeDevice,
} from "../components/DeviceCard";
import { EnergyReport } from "../components/EnergyReport";
import { HistoryChart } from "../components/HistoryChart";
import { Pictogram } from "../components/Pictogram";
import { Records } from "../components/Records";
import { RollingNumber } from "../components/RollingNumber";
import { WeekReport } from "../components/WeekReport";
import { Section, SettingRow, Slider, Switch } from "../components/controls";
import { useT } from "../i18n";
import { seenAgo } from "../known";
import DeviceLife from "../life/DeviceLife";
import Parts from "../life/Parts";
import Resale from "../life/Resale";
import { DEVICE_TABS, type DeviceTab, navigate } from "../router";
import { type AppData, thresholdOf } from "./data";
import { BackIcon, ChevronIcon } from "./icons";
import { useScreensT } from "./messages";

/** Ce que la fiche peut changer ; tout passe par App.tsx, qui enregistre. */
export type DeviceActions = {
  setThreshold: (id: string, value: number | undefined) => void;
  setShownInTray: (id: string, shown: boolean) => void;
  setPurchase: (id: string, purchase: Purchase | undefined) => void;
  forget: (id: string) => Promise<void>;
};

/** Limites du seuil propre à un appareil (comme sur la jauge des cartes). */
const OWN_MIN = 5;
const OWN_MAX = 60;

function Hero(props: { device: KnownDevice; data: AppData }) {
  const { device, data } = props;
  const t = useT();
  const s = useScreensT();
  const threshold = thresholdOf(data.settings, device.id);
  const level = batteryLevel(device.percent, threshold);
  const classes = ["device-hero", level, device.connected ? "online" : "away"];
  if (device.connected && device.charging) classes.push("charging");
  return (
    <section className={classes.join(" ")}>
      <div className="hero-id">
        <div className="device-tile hero-tile">
          <Pictogram kind={device.kind} size={28} />
          {device.connected && device.charging && (
            <span className="charge-badge" title={t.device.charging}>
              <BoltIcon />
            </span>
          )}
        </div>
        <div className="hero-text">
          <h1 title={device.name}>{device.name}</h1>
          <p className="subtitle">
            {device.connected
              ? describeDevice(t, device)
              : s.device.offline(seenAgo(t, device.lastSeen, data.now))}
          </p>
        </div>
      </div>
      <div className="hero-level">
        <span
          className="hero-percent"
          aria-label={
            device.connected ? t.device.percentLabel(device.percent) : t.known.lastKnown(device.percent)
          }
        >
          <RollingNumber value={device.percent} />
          <span className="unit">%</span>
        </span>
        <span className="hero-meta">
          {device.connected ? (
            <DeviceMeta device={device} level={level} estimate={data.estimates[device.id]} />
          ) : (
            s.device.lastKnown
          )}
        </span>
      </div>
      <BatteryGauge percent={device.percent} threshold={threshold} level={level} />
    </section>
  );
}

/** Onglets façon Windows 11 : trait d'accent sous l'onglet actif, flèches au clavier. */
function Tabs(props: { id: string; tab: DeviceTab }) {
  const s = useScreensT();
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const go = (tab: DeviceTab) => navigate({ screen: "appareil", id: props.id, tab }, true);
  const onKey = (e: KeyboardEvent, i: number) => {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = (i + step + DEVICE_TABS.length) % DEVICE_TABS.length;
    go(DEVICE_TABS[next]);
    refs.current[next]?.focus();
  };
  return (
    <div className="device-tabs" role="tablist" aria-label={s.device.tabs}>
      {DEVICE_TABS.map((tab, i) => (
        <button
          key={tab}
          ref={(el) => {
            refs.current[i] = el;
          }}
          type="button"
          role="tab"
          id={`tab-${tab}`}
          aria-selected={tab === props.tab}
          aria-controls={`panel-${tab}`}
          tabIndex={tab === props.tab ? 0 : -1}
          className="device-tab"
          onClick={() => go(tab)}
          onKeyDown={(e) => onKey(e, i)}
        >
          {s.device.tab[tab]}
        </button>
      ))}
    </div>
  );
}

function Overview(props: { device: KnownDevice; data: AppData }) {
  const { device, data } = props;
  const s = useScreensT();
  const anomaly = device.connected ? data.anomalies[device.id] : undefined;
  return (
    <>
      {anomaly && (
        <div className="overview-anomaly">
          <AnomalyNote device={device} anomaly={anomaly} />
        </div>
      )}
      <Section title={s.device.battery}>
        <HistoryChart
          devices={[device]}
          history={data.history}
          thresholdOf={(id) => thresholdOf(data.settings, id)}
        />
      </Section>
      <Section title={s.device.week}>
        <WeekReport
          weeks={data.weeks.filter((w) => w.id === device.id)}
          devices={[device]}
          history={data.history}
          now={data.now}
          footer={null}
        />
      </Section>
    </>
  );
}

function Health(props: { device: KnownDevice; data: AppData; actions: DeviceActions }) {
  const { device, data } = props;
  const s = useScreensT();
  const t = useT();
  return (
    <>
      <Section title={s.device.health}>
        <BatteryHealth
          devices={[device]}
          health={data.health}
          purchases={data.settings.purchases}
          warranties={data.warranties}
          onPurchaseChange={props.actions.setPurchase}
        />
      </Section>
      <Section title={s.device.records}>
        <Records
          badges={data.records.badges.filter((b) => b.holder === null || b.holder === device.id)}
          records={data.records.devices.filter((r) => r.id === device.id)}
          devices={[device]}
        />
      </Section>
      <Section title={s.device.energy}>
        <EnergyReport devices={[device]} energy={data.energy} now={data.now} />
      </Section>
      <Section title={s.device.compare}>
        <button
          type="button"
          className="card nav-row"
          onClick={() => navigate({ screen: "comparer" })}
        >
          <span>
            <span className="setting-title">{t.compare.navTitle}</span>
            <span className="setting-description">{t.compare.navDescription}</span>
          </span>
          <ChevronIcon />
        </button>
      </Section>
      <Section title={s.device.life}>
        <DeviceLife device={device} now={data.now} embedded>
          <Resale device={device} now={data.now} />
          <Parts device={device} />
        </DeviceLife>
      </Section>
    </>
  );
}

function DeviceSettings(props: { device: KnownDevice; data: AppData; actions: DeviceActions }) {
  const { device, data, actions } = props;
  const s = useScreensT();
  const t = useT();
  const general = data.settings.lowBatteryThreshold;
  const own = data.settings.deviceThresholds[device.id];
  // Valeur pendant le glissement : on n'enregistre qu'au relâchement.
  const [draft, setDraft] = useState<number | null>(null);
  const [confirming, setConfirming] = useState(false);
  const value = draft ?? own ?? general;
  const shown = !data.settings.hiddenDevices.includes(device.id);

  return (
    <>
      <Section title={s.device.alert}>
        <div className="card">
          <SettingRow
            title={s.device.useDefault(general)}
            description={s.device.useDefaultHint}
            control={
              <Switch
                label={s.device.useDefault(general)}
                checked={own === undefined}
                onChange={(on) =>
                  actions.setThreshold(
                    device.id,
                    on ? undefined : Math.min(OWN_MAX, Math.max(OWN_MIN, general)),
                  )
                }
              />
            }
          />
          {own !== undefined && (
            <SettingRow
              title={s.device.ownThreshold}
              description={
                device.percent <= value ? t.device.alreadyBelow : t.device.pointsLeft(device.percent - value)
              }
              control={<span className="value-badge">{t.percent(value)}</span>}
              below={
                <Slider
                  label={t.device.thresholdLabel(device.name)}
                  valueText={t.percent(value)}
                  min={OWN_MIN}
                  max={OWN_MAX}
                  step={5}
                  value={value}
                  onInput={setDraft}
                  onCommit={() => {
                    if (draft !== null && draft !== own) actions.setThreshold(device.id, draft);
                    setDraft(null);
                  }}
                />
              }
            />
          )}
        </div>
      </Section>

      <Section title={s.device.whereShown}>
        <div className="card">
          <SettingRow
            title={s.device.tray}
            description={s.device.trayHint}
            control={
              <Switch
                label={t.device.trayLabel(device.name)}
                checked={shown}
                onChange={(on) => actions.setShownInTray(device.id, on)}
              />
            }
          />
        </div>
      </Section>

      <Section title={s.device.connection}>
        <button
          type="button"
          className="card nav-row"
          onClick={() => navigate({ screen: "diagnostic" })}
        >
          <span>
            <span className="setting-title">{t.diagnostic.title}</span>
            <span className="setting-description">{t.diagnostic.navDescription}</span>
          </span>
          <ChevronIcon />
        </button>
      </Section>

      <Section title={s.device.manage}>
        <div className="card">
          <SettingRow
            title={s.device.forget}
            description={device.connected ? s.device.forgetConnected : s.device.forgetHint}
            control={
              confirming ? (
                <div className="known-confirm" role="group" aria-label={t.known.forgetGroup(device.name)}>
                  <button type="button" className="button" onClick={() => setConfirming(false)} autoFocus>
                    {s.device.cancel}
                  </button>
                  <button
                    type="button"
                    className="button danger"
                    onClick={() => {
                      setConfirming(false);
                      actions.forget(device.id).then(() => navigate({ screen: "accueil" }));
                    }}
                  >
                    {s.device.forgetConfirm}
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  className="button"
                  disabled={device.connected}
                  onClick={() => setConfirming(true)}
                >
                  {s.device.forgetButton}
                </button>
              )
            }
          />
        </div>
      </Section>
    </>
  );
}

export default function DevicePage(props: {
  id: string;
  tab: DeviceTab;
  data: AppData;
  actions: DeviceActions;
}) {
  const { data } = props;
  const s = useScreensT();
  // L'appareil tel qu'il vient d'être lu s'il est connecté, sinon sa
  // dernière lecture connue.
  const known = data.known.find((d) => d.id === props.id);
  const live = data.devices.find((d) => d.id === props.id);
  const device: KnownDevice | undefined = known
    ? { ...known, ...(live ?? {}), connected: known.connected || live !== undefined }
    : live && { ...live, firstSeen: 0, lastSeen: 0, connected: true };

  useEffect(() => {
    window.scrollTo(0, 0);
  }, [props.id, props.tab]);

  return (
    <main className="app page-enter device-page">
      <nav className="crumbs" aria-label={s.device.crumb}>
        <button
          type="button"
          className="back-button"
          onClick={() => navigate({ screen: "accueil" })}
          aria-label={s.device.back}
          title={s.device.back}
        >
          <BackIcon />
        </button>
        <button type="button" className="crumb-link" onClick={() => navigate({ screen: "accueil" })}>
          {s.device.crumb}
        </button>
      </nav>

      {!device ? (
        <p className="known-empty">{s.device.missing}</p>
      ) : (
        <>
          <Hero device={device} data={data} />
          <Tabs id={device.id} tab={props.tab} />
          <div
            className="device-panel"
            role="tabpanel"
            id={`panel-${props.tab}`}
            aria-labelledby={`tab-${props.tab}`}
            key={props.tab}
          >
            {props.tab === "apercu" && <Overview device={device} data={data} />}
            {props.tab === "sante" && <Health device={device} data={data} actions={props.actions} />}
            {props.tab === "reglages" && (
              <DeviceSettings
                key={device.id}
                device={device}
                data={data}
                actions={props.actions}
              />
            )}
          </div>
        </>
      )}
    </main>
  );
}
