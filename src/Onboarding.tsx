// Découverte au premier lancement (voir src-tauri/src/onboarding.rs) :
// - « Bienvenue » : les appareils apparaissent au fur et à mesure qu'ils
//   sont reconnus, puis la suite est expliquée en trois étapes ;
// - pendant l'observation, une carte dans les réglages suit les jours ;
// - « Ton récap » : ce que l'observation a appris de chaque appareil, et le
//   seuil d'alerte choisi, avec sa raison et de quoi l'ajuster.
import { type CSSProperties, useEffect, useState } from "react";
import {
  type Device,
  type DeviceRecap,
  type Onboarding,
  type Settings,
  scanUnknownDevices,
} from "./api";
import { BackIcon } from "./screens/icons";
import { describeDevice } from "./components/DeviceCard";
import { Pictogram } from "./components/Pictogram";
import { SettingRow, Slider, Switch } from "./components/controls";
import { useT } from "./i18n";
import { useOnboardingText } from "./onboardingText";
import "./onboarding.css";

/** Repère central de l'écran de bienvenue : trois piles qui se remplissent. */
function StackMark() {
  return (
    <svg className="ob-mark" viewBox="0 0 48 48" aria-hidden="true" focusable="false">
      {[0, 1, 2].map((i) => (
        <g key={i} transform={`translate(0 ${i * 13})`}>
          <rect className="ob-mark-cell" x="8" y="6" width="28" height="10" rx="3" />
          <rect className="ob-mark-cap" x="37.5" y="9" width="2.5" height="4" rx="1" />
          <rect
            className="ob-mark-fill"
            x="10"
            y="8"
            width="24"
            height="6"
            rx="1.5"
            style={{ animationDelay: `${0.25 + i * 0.18}s` } as CSSProperties}
          />
        </g>
      ))}
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" focusable="false">
      <path d="m3.5 8.5 3 3 6-7" />
    </svg>
  );
}

/** Écran « Bienvenue ». */
export function Welcome(props: {
  devices: Device[];
  /** Une première lecture a eu lieu (sinon on cherche encore). */
  read: boolean;
  autostart: boolean;
  onAutostart: (on: boolean) => void;
  onReport: () => void;
  onDone: (skip: boolean) => void;
  learnDays: number;
}) {
  const t = useT();
  const o = useOnboardingText();
  const { devices } = props;
  const [unknown, setUnknown] = useState(0);
  useEffect(() => {
    scanUnknownDevices()
      .then((list) => setUnknown(list.filter((d) => d.likely).length))
      .catch(() => {});
  }, []);
  const scanning = !props.read;

  return (
    <main className="app ob-welcome">
      <header className="ob-hero">
        <div className={`ob-radar${scanning ? " scanning" : ""}`} aria-hidden="true">
          <span className="ob-ring" />
          <span className="ob-ring" />
          <span className="ob-ring" />
          <StackMark />
        </div>
        <p className="ob-eyebrow">{o.welcome.eyebrow}</p>
        <h1>{o.welcome.title}</h1>
        <p className="subtitle" aria-live="polite">
          {scanning || devices.length === 0 ? o.welcome.scanning : o.welcome.found(devices.length)}
        </p>
      </header>

      <section className="ob-found" aria-label={o.welcome.found(devices.length)}>
        {devices.length === 0 ? (
          <p className="ob-hint">{o.welcome.nothingYet}</p>
        ) : (
          <ul className="ob-device-list">
            {devices.map((d, i) => (
              <li
                key={d.id}
                className="ob-device"
                style={{ "--i": i } as CSSProperties}
              >
                <span className="device-tile">
                  <Pictogram kind={d.kind} />
                </span>
                <span className="ob-device-text">
                  <span className="device-name">{d.name}</span>
                  <span className="device-meta">{describeDevice(t, d)}</span>
                </span>
                <span className="ob-check" title={t.percent(d.percent)}>
                  <CheckIcon />
                </span>
              </li>
            ))}
          </ul>
        )}
        {unknown > 0 && (
          <p className="ob-hint">
            {o.welcome.unknown(unknown)}{" "}
            <button type="button" className="text-link" onClick={props.onReport}>
              {o.welcome.unknownLink}
            </button>
          </p>
        )}
      </section>

      <section className="section">
        <h2 className="section-title">{o.welcome.nextTitle}</h2>
        <ol className="card ob-steps">
          {o.welcome.steps.map((step, i) => (
            <li key={step.title} className={`ob-step${i === 0 ? " done" : ""}`}>
              <span className="ob-step-dot">{i === 0 ? <CheckIcon /> : i + 1}</span>
              <span>
                <span className="setting-title">{step.title}</span>
                <span className="setting-description">
                  {typeof step.body === "function" ? step.body(props.learnDays) : step.body}
                </span>
              </span>
            </li>
          ))}
        </ol>
        <div className="card ob-autostart">
          <SettingRow
            title={o.welcome.autostart}
            description={o.welcome.autostartHint}
            control={
              <Switch
                label={o.welcome.autostart}
                checked={props.autostart}
                onChange={props.onAutostart}
              />
            }
          />
        </div>
      </section>

      <footer className="ob-actions">
        <button type="button" className="button accent ob-primary" onClick={() => props.onDone(false)}>
          {o.welcome.start}
        </button>
        <button type="button" className="text-link" onClick={() => props.onDone(true)}>
          {o.welcome.skip}
        </button>
        <p className="ob-privacy">{o.welcome.privacy}</p>
      </footer>
    </main>
  );
}

/** Carte des réglages pendant l'observation, puis quand le récap est prêt. */
export function DiscoveryCard(props: { onboarding: Onboarding; now: Date; onOpenRecap: () => void }) {
  const t = useT();
  const o = useOnboardingText();
  const { onboarding } = props;
  if (onboarding.stage === "ready") {
    return (
      <button type="button" className="card nav-row ob-ready" onClick={props.onOpenRecap}>
        <span className="ob-ready-spark" aria-hidden="true" />
        <span>
          <span className="setting-title">{o.learning.readyTitle}</span>
          <span className="setting-description">{o.learning.readyBody}</span>
        </span>
        <span className="button accent">{o.learning.see}</span>
      </button>
    );
  }
  if (onboarding.stage !== "learning") return null;
  const days = onboarding.learnDays;
  const nowSecs = props.now.getTime() / 1000;
  const elapsed = Math.max(0, nowSecs - onboarding.startedAt);
  const progress = Math.min(1, elapsed / (onboarding.endsAt - onboarding.startedAt));
  const day = Math.min(days, Math.floor(elapsed / 86400) + 1);
  const late = nowSecs >= onboarding.endsAt;
  const date = new Intl.DateTimeFormat(t.locale, { weekday: "long", day: "numeric", month: "long" }).format(
    new Date(onboarding.endsAt * 1000),
  );
  return (
    <div className="card ob-learning" style={{ "--progress": progress } as CSSProperties}>
      <div className="setting-title">{o.learning.title(day, days)}</div>
      <div className="setting-description">{late ? o.learning.waiting : o.learning.body(date)}</div>
      <div className="ob-days" aria-hidden="true">
        {Array.from({ length: days }, (_, i) => (
          <span
            key={i}
            className="ob-day"
            style={{ "--fill": Math.min(1, Math.max(0, progress * days - i)) } as CSSProperties}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * La pile d'un appareil, de 0 % à gauche à 100 % à droite : la zone d'alerte
 * (sous le seuil) en rouge, et au-dessus une accolade « une session » qui
 * montre que l'alerte laisse de quoi la finir.
 */
function ThresholdStrip(props: { threshold: number; cost: number | null; label: string }) {
  const style = {
    "--threshold": `${props.threshold}%`,
    "--cost": `${Math.min(props.cost ?? 0, props.threshold)}%`,
  } as CSSProperties;
  return (
    <div className="ob-strip" style={style} aria-hidden="true">
      {props.cost !== null && (
        <div className="ob-strip-session">
          <span>{props.label}</span>
        </div>
      )}
      <div className="ob-strip-track">
        <div className="ob-strip-zone" />
        <div className="ob-strip-marker" />
      </div>
    </div>
  );
}

function RecapCard(props: {
  device: DeviceRecap;
  threshold: number;
  defaultThreshold: number;
  index: number;
  onThreshold: (value: number) => void;
}) {
  const t = useT();
  const o = useOnboardingText();
  const { device } = props;
  const [draft, setDraft] = useState<number | null>(null);
  const [adjusting, setAdjusting] = useState(false);
  const value = draft ?? props.threshold;
  const session = device.sessionMinutes !== null ? t.duration(device.sessionMinutes) : null;
  // Ce que l'utilisateur avait choisi lui-même et que l'on n'a pas écrasé.
  const keptOwn = device.kept !== null && device.suggested !== null && !device.applied;

  let why: string;
  if (keptOwn) {
    why = o.recap.kept(device.kept!, device.suggested!);
  } else if (device.reason === "sessions" && session && device.sessionCost !== null) {
    why = o.recap.why.sessions(device.sessionCost, session, device.suggested ?? value);
  } else if (device.reason === "pace" && device.sessionCost !== null) {
    why = o.recap.why.pace(device.sessionCost, device.suggested ?? value);
  } else {
    why = o.recap.why.notEnoughData(props.defaultThreshold);
  }

  return (
    <li className="device-card ob-recap-card" style={{ "--i": props.index } as CSSProperties}>
      <div className="device-head">
        <div className="device-tile">
          <Pictogram kind={device.kind} />
        </div>
        <div className="device-text">
          <div className="device-name" title={device.name}>
            {device.name}
          </div>
          <div className="device-meta">{t.kinds[device.kind] ?? t.kinds.other}</div>
        </div>
        <div className="ob-alert">
          <span className="ob-alert-label">{o.recap.alertAt}</span>
          <span className="ob-alert-value">{t.percent(value)}</span>
        </div>
      </div>

      <dl className="ob-stats">
        <div>
          <dt>{o.recap.session}</dt>
          <dd>{session ?? "–"}</dd>
        </div>
        <div>
          <dt>{o.recap.perHour}</dt>
          <dd>{device.drainPerHour !== null ? `−${o.recap.drain(device.drainPerHour)}` : "–"}</dd>
        </div>
        <div>
          <dt>{o.recap.perDay}</dt>
          <dd>{o.recap.hoursPerDay(device.hoursPerDay)}</dd>
        </div>
      </dl>

      <ThresholdStrip
        threshold={value}
        cost={device.sessionCost}
        label={session ?? o.recap.session}
      />

      <p className="ob-why">{why}</p>

      <div className="ob-card-actions">
        {keptOwn && value !== device.suggested && (
          <button
            type="button"
            className="button"
            onClick={() => props.onThreshold(device.suggested!)}
          >
            {o.recap.useOurs(device.suggested!)}
          </button>
        )}
        <button
          type="button"
          className="text-link"
          aria-expanded={adjusting}
          onClick={() => setAdjusting(!adjusting)}
        >
          {o.recap.adjust}
        </button>
      </div>
      {adjusting && (
        <div className="ob-adjust">
          <Slider
            label={`${o.recap.alertAt} – ${device.name}`}
            valueText={t.percent(value)}
            min={5}
            max={50}
            step={5}
            value={value}
            onInput={setDraft}
            onCommit={() => {
              if (draft !== null && draft !== props.threshold) props.onThreshold(draft);
              setDraft(null);
            }}
          />
        </div>
      )}
    </li>
  );
}

/** Écran « Ton récap ». */
export function Recap(props: {
  onboarding: Onboarding;
  settings: Settings;
  onThreshold: (id: string, value: number) => void;
  onBack: () => void;
  onDone: () => void;
}) {
  const t = useT();
  const o = useOnboardingText();
  const { onboarding, settings } = props;
  const end = onboarding.readyAt ?? onboarding.endsAt;
  const days = Math.max(1, Math.round((end - onboarding.startedAt) / 86400));
  const devices = onboarding.recap.filter((d) => !settings.hiddenDevices.includes(d.id));

  return (
    <main className="app page-enter ob-recap">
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
          <p className="ob-eyebrow">{o.recap.eyebrow}</p>
          <h1>{o.recap.title}</h1>
          <p className="subtitle">{o.recap.subtitle(days, devices.length)}</p>
        </div>
      </header>

      {devices.length === 0 ? (
        <div className="card empty">
          <div className="device-tile">
            <Pictogram kind="other" />
          </div>
          <p className="setting-description">{o.recap.empty}</p>
        </div>
      ) : (
        <ul className="device-list">
          {devices.map((d, i) => (
            <RecapCard
              key={d.id}
              device={d}
              index={i}
              threshold={settings.deviceThresholds[d.id] ?? settings.lowBatteryThreshold}
              defaultThreshold={settings.lowBatteryThreshold}
              onThreshold={(value) => props.onThreshold(d.id, value)}
            />
          ))}
        </ul>
      )}

      <footer className="ob-actions">
        <button type="button" className="button accent ob-primary" onClick={props.onDone}>
          {o.recap.done}
        </button>
        <p className="ob-privacy">{o.recap.note}</p>
      </footer>
    </main>
  );
}

/** Ligne « Relancer la découverte » de la section Général. */
export function RestartRow(props: { onRestart: () => void; busy: boolean }) {
  const o = useOnboardingText();
  return (
    <SettingRow
      title={o.restart.title}
      description={o.restart.description}
      control={
        <button type="button" className="button" onClick={props.onRestart} disabled={props.busy}>
          {o.restart.button}
        </button>
      }
    />
  );
}
