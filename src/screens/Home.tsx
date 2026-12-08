// Accueil « Mes appareils » : ce qui demande de l'attention, puis chaque
// appareil. Un clic sur un appareil ouvre sa fiche (DevicePage.tsx), où se
// trouve tout ce qui le concerne. Les réglages communs sont derrière l'icône
// en haut à droite (AppSettings.tsx).
import type { ReactNode } from "react";
import type { Device } from "../api";
import {
  BatteryGauge,
  BoltIcon,
  DeviceMeta,
  batteryLevel,
} from "../components/DeviceCard";
import { BrandMark } from "../components/BrandMark";
import { KnownDeviceRow } from "../components/KnownDeviceRow";
import { Pictogram } from "../components/Pictogram";
import { RollingNumber } from "../components/RollingNumber";
import { useT } from "../i18n";
import { navigate } from "../router";
import { type AppData, thresholdOf } from "./data";
import { ChevronIcon, RefreshIcon, SettingsIcon, TrendIcon } from "./icons";
import { useScreensT } from "./messages";

const open = (id: string) => navigate({ screen: "appareil", id, tab: "apercu" });

/** Une virgule en français : « 2,5 ». */
const ratio = (locale: string, n: number) =>
  new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(n);

/** Carte d'un appareil connecté : tout le bloc ouvre sa fiche. */
function DeviceTile(props: { device: Device; data: AppData }) {
  const { device, data } = props;
  const t = useT();
  const s = useScreensT();
  const threshold = thresholdOf(data.settings, device.id);
  const level = batteryLevel(device.percent, threshold);
  const classes = ["card", "home-device", level];
  if (device.charging) classes.push("charging");
  if (data.settings.hiddenDevices.includes(device.id)) classes.push("muted");
  return (
    <li>
      <button
        type="button"
        className={classes.join(" ")}
        onClick={() => open(device.id)}
        aria-label={s.home.open(device.name)}
      >
        <span className="device-head">
          <span className="device-tile">
            <Pictogram kind={device.kind} />
            {device.charging && (
              <span className="charge-badge" title={t.device.charging}>
                <BoltIcon />
              </span>
            )}
          </span>
          <span className="device-text">
            <span className="device-name">{device.name}</span>
            <span className="device-meta">
              <DeviceMeta device={device} level={level} estimate={data.estimates[device.id]} />
            </span>
          </span>
          <span className="device-percent" aria-label={t.device.percentLabel(device.percent)}>
            <RollingNumber value={device.percent} />
            <span className="unit">%</span>
          </span>
        </span>
        <BatteryGauge percent={device.percent} threshold={threshold} level={level} />
      </button>
    </li>
  );
}

/**
 * Bloc « À regarder » : toutes les alertes du moment au même endroit
 * (batterie faible, décharge inhabituelle), chacune menant à la fiche.
 */
function Attention(props: { data: AppData }) {
  const { data } = props;
  const t = useT();
  const s = useScreensT();
  const items = data.devices.flatMap((d) => {
    const out = [];
    const low = !d.charging && d.percent <= thresholdOf(data.settings, d.id);
    if (low) {
      const left = data.estimates[d.id]?.minutesLeft ?? null;
      out.push({
        key: `${d.id}-low`,
        id: d.id,
        tone: "critical",
        kind: d.kind,
        title: s.home.low(d.name),
        detail: s.home.lowDetail(t.percent(d.percent), left !== null ? t.duration(left) : null),
      });
    }
    const anomaly = data.anomalies[d.id];
    if (anomaly) {
      out.push({
        key: `${d.id}-anomaly`,
        id: d.id,
        tone: "warning",
        kind: null,
        title: s.home.anomaly(d.name),
        detail: s.home.anomalyDetail(ratio(t.locale, anomaly.ratio)),
      });
    }
    return out;
  });
  if (items.length === 0) return null;
  return (
    <section className="section" aria-label={s.home.attention}>
      <ul className="card attention">
        {items.map((item) => (
          <li key={item.key}>
            <button type="button" className={`attention-row ${item.tone}`} onClick={() => open(item.id)}>
              <span className="attention-icon">
                {item.kind ? <Pictogram kind={item.kind} /> : <TrendIcon />}
              </span>
              <span className="attention-text">
                <span className="setting-title">{item.title}</span>
                <span className="setting-description">{item.detail}</span>
              </span>
              <ChevronIcon />
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Trois chiffres de la semaine, tous appareils confondus ; le détail est dans chaque fiche. */
function WeekStrip(props: { data: AppData }) {
  const { data } = props;
  const s = useScreensT();
  const hidden = data.settings.hiddenDevices;
  const weeks = data.weeks.filter((w) => !hidden.includes(w.id));
  if (weeks.length === 0) return null;
  const used = weeks.reduce((sum, w) => sum + w.usedHours, 0);
  const charges = weeks.reduce((sum, w) => sum + w.charges, 0);
  const streak = Math.max(
    0,
    ...data.records.devices.filter((r) => !hidden.includes(r.id)).map((r) => r.streakDays),
  );
  return (
    <section className="section">
      <h2 className="section-title">{s.home.week}</h2>
      <div className="card stat-strip">
        <div>
          <strong>{s.home.hours(used)}</strong>
          <span>{s.home.weekUsed}</span>
        </div>
        <div>
          <strong>{charges}</strong>
          <span>{s.home.weekCharges(charges)}</span>
        </div>
        <div>
          <strong>{s.home.days(streak)}</strong>
          <span>{s.home.weekStreak}</span>
        </div>
      </div>
    </section>
  );
}

export default function Home(props: {
  data: AppData;
  readAt: Date | null;
  refreshing: boolean;
  onRefresh: () => void;
  error: string | null;
  /** Carte de la découverte (observation en cours, récap prêt). */
  banner?: ReactNode;
}) {
  const { data } = props;
  const t = useT();
  const s = useScreensT();
  const timeFormat = new Intl.DateTimeFormat(t.locale, { hour: "2-digit", minute: "2-digit" });
  const away = data.known.filter((d) => !d.connected);

  return (
    <main className="app home">
      <header className="header">
        <div className="page-title">
          <h1 className="brand-title">
            <BrandMark size={32} />
            {s.home.title}
          </h1>
          <p className="subtitle" aria-live="polite">
            {t.summaryLine(data.devices.length, props.readAt && timeFormat.format(props.readAt))}
          </p>
        </div>
        <div className="header-actions">
          <button
            type="button"
            className={`header-icon${props.refreshing ? " spinning" : ""}`}
            onClick={props.onRefresh}
            disabled={props.refreshing}
            aria-label={t.refresh}
            title={t.refresh}
          >
            <RefreshIcon />
          </button>
          <button
            type="button"
            className="header-icon"
            onClick={() => navigate({ screen: "reglages" })}
            aria-label={s.home.settings}
            title={s.home.settings}
          >
            <SettingsIcon />
          </button>
        </div>
      </header>

      {props.error && (
        <div className="info-bar" role="alert">
          <strong>{t.saveFailed}</strong> {props.error}
        </div>
      )}

      {props.banner}

      <Attention data={data} />

      <section className="section">
        <h2 className="section-title">{s.home.connected}</h2>
        {data.devices.length === 0 ? (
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
                onClick={() => navigate({ screen: "signaler" })}
              >
                {t.report.emptyLink}
              </button>
            </div>
          </div>
        ) : (
          <ul className="home-devices">
            {data.devices.map((d) => (
              <DeviceTile key={d.id} device={d} data={data} />
            ))}
          </ul>
        )}
      </section>

      {away.length > 0 && (
        <section className="section">
          <h2 className="section-title">{s.home.away}</h2>
          <ul className="card known-list">
            {away.map((d) => (
              <KnownDeviceRow
                key={d.id}
                device={d}
                threshold={thresholdOf(data.settings, d.id)}
                now={data.now}
                onOpen={() => open(d.id)}
                openLabel={s.home.open(d.name)}
              />
            ))}
          </ul>
        </section>
      )}

      <WeekStrip data={data} />

      <p className="home-foot">
        {s.home.missing}{" "}
        <button type="button" className="link-button" onClick={() => navigate({ screen: "signaler" })}>
          {s.home.report}
        </button>
      </p>
    </main>
  );
}
