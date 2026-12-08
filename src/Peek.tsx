// La pop-up de survol du widget (voir src-tauri/src/peek.rs) : une petite
// carte en verre, juste au-dessus de la pastille survolée. L'essentiel de
// l'appareil (batterie, temps restant, courbe des 6 dernières heures) et,
// pour un casque, le micro : tout couper, ou seulement certaines applis.
//
// La fenêtre est réutilisée d'une pastille à l'autre : Rust envoie
// `peek-device` à chaque survol, `peek-hidden` quand elle se cache. Le micro
// n'est relu que pendant que la carte est visible.
import { type CSSProperties, useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  type Device,
  type DeviceWeek,
  type Estimate,
  type HeadsetPrefs,
  type HealthView,
  type MicApp,
  type MicStatus,
  type Sample,
  type Settings,
  fitPeek,
  getDevices,
  getEstimates,
  getHealth,
  getHistory,
  getMicStatus,
  getMouseDpi,
  getPeekDevice,
  getSettings,
  getWeekReport,
  onDevicesUpdated,
  onPeekDevice,
  onPeekHidden,
  setAppMicMuted,
  setMouseDpi,
  setHeadset,
  setMicMuted,
} from "./api";
import { BoltIcon, batteryLevel } from "./components/DeviceCard";
import { Pictogram } from "./components/Pictogram";
import { RollingNumber } from "./components/RollingNumber";
import { Slider, Switch } from "./components/controls";
import { type Messages, useT } from "./i18n";
import { status } from "./Summary";
import { invoke } from "@tauri-apps/api/core";
import { ChevronIcon } from "./screens/icons";
import { useScreensT } from "./screens/messages";

const HOUR = 3600;
/** Fenêtre de temps de la courbe. */
const SPAN = 6 * HOUR;
/** Au-delà de cet écart entre deux points, l'appareil était éteint : on coupe. */
const GAP = 2 * HOUR;
/** Relecture du micro pendant que la carte est visible. */
const MIC_EVERY_MS = 1500;

export default function Peek() {
  const t = useT();
  const [id, setId] = useState<string | null>(null);
  const [visible, setVisible] = useState(true);
  const [devices, setDevices] = useState<Device[]>([]);
  const [estimates, setEstimates] = useState<Record<string, Estimate>>({});
  const [history, setHistory] = useState<Record<string, Sample[]>>({});
  const [settings, setSettings] = useState<Settings | null>(null);
  const [health, setHealth] = useState<Record<string, HealthView>>({});
  const [week, setWeek] = useState<DeviceWeek[]>([]);
  const [mic, setMic] = useState<MicStatus | null>(null);
  // Chaque ouverture rejoue l'entrée de la carte.
  const [opening, setOpening] = useState(0);
  const root = useRef<HTMLElement>(null);

  // Données de l'appareil : relues à chaque ouverture (la fenêtre peut
  // être restée cachée un moment).
  const reload = () => {
    getDevices().then(setDevices);
    getEstimates()
      .then(setEstimates)
      .catch(() => {});
    getHistory()
      .then(setHistory)
      .catch(() => {});
    getSettings().then(setSettings);
    getHealth()
      .then(setHealth)
      .catch(() => {});
    getWeekReport()
      .then(setWeek)
      .catch(() => {});
  };

  useEffect(() => {
    getPeekDevice().then((current) => current && setId(current));
    reload();
    const stops = [
      onPeekDevice((next) => {
        setId(next);
        setVisible(true);
        setOpening((n) => n + 1);
        reload();
      }),
      onPeekHidden(() => setVisible(false)),
      onDevicesUpdated((list) => {
        setDevices(list);
        getEstimates()
          .then(setEstimates)
          .catch(() => {});
      }),
    ];
    return () => {
      stops.forEach((p) => p.then((stop) => stop()));
    };
  }, []);

  const device = devices.find((d) => d.id === id) ?? null;
  const isHeadset = device?.kind === "headset";

  // Micro : relu tant que la carte d'un casque est visible, jamais sinon.
  useEffect(() => {
    if (!isHeadset || !visible) return;
    let alive = true;
    const read = () =>
      getMicStatus()
        .then((s) => alive && setMic(s))
        .catch(() => {});
    read();
    const timer = window.setInterval(read, MIC_EVERY_MS);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [isHeadset, visible, id]);

  // La fenêtre prend la hauteur exacte du contenu.
  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return;
    const send = () => fitPeek(Math.ceil(el.getBoundingClientRect().height)).catch(() => {});
    send();
    const observer = new ResizeObserver(send);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const threshold =
    (device && settings?.deviceThresholds?.[device.id]) ?? settings?.lowBatteryThreshold ?? 20;

  const s = useScreensT();
  return (
    <main ref={root} className="peek">
      <div className="peek-body" key={opening}>
        {device ? (
          <>
            <DeviceHeader
              t={t}
              device={device}
              threshold={threshold}
              estimate={estimates[device.id]}
            />
            <MiniChart
              t={t}
              samples={history[device.id] ?? []}
              device={device}
              threshold={threshold}
            />
            <Stats
              t={t}
              device={device}
              estimate={estimates[device.id]}
              health={health[device.id]}
              week={week.find((w) => w.id === device.id)}
            />
            {isHeadset && <MicPanel t={t} mic={mic} onChange={setMic} />}
            {device.source === "razer" && device.kind === "mouse" && visible && (
              <DpiPanel t={t} id={device.id} />
            )}
            {device.source === "hyperx" && settings?.headset && (
              <HeadsetPanel t={t} prefs={settings.headset} onSaved={setSettings} />
            )}
            <button
              type="button"
              className="peek-open"
              onClick={() => invoke("open_device", { id: device.id })}
              aria-label={s.mini.openLabel(device.name)}
            >
              {s.mini.openDevice}
            </button>
          </>
        ) : (
          <p className="peek-empty">{t.empty.short}</p>
        )}
      </div>
    </main>
  );
}

function DeviceHeader(props: {
  t: Messages;
  device: Device;
  threshold: number;
  estimate?: Estimate;
}) {
  const { t, device, threshold } = props;
  const level = batteryLevel(device.percent, threshold);
  return (
    <header className={`peek-head ${level}`}>
      <div className="cell-tile">
        <Pictogram kind={device.kind} />
        {device.charging && (
          <span className="charge-badge">
            <BoltIcon />
          </span>
        )}
      </div>
      <div className="peek-title">
        <div className="peek-name" title={device.name}>
          {device.name}
        </div>
        <div className="peek-status">{status(t, device, threshold, props.estimate)}</div>
      </div>
      <div className="peek-percent">
        <RollingNumber value={device.percent} />
        <span className="unit">%</span>
      </div>
    </header>
  );
}

/**
 * Courbe des 6 dernières heures, en aire sous la ligne. Les moments de
 * charge sont teintés en vert, le dernier point est marqué d'une pastille.
 */
function MiniChart(props: { t: Messages; samples: Sample[]; device: Device; threshold: number }) {
  const { t, device } = props;
  const W = 280;
  const H = 52;
  const now = Date.now() / 1000;
  const from = now - SPAN;
  const points = props.samples
    .filter(([ts]) => ts >= from - GAP)
    .map(([ts, percent, charging]) => ({ ts, percent, charging: charging === 1 }));
  // La lecture en cours prolonge la courbe jusqu'à maintenant.
  const last = points[points.length - 1];
  if (last && now - last.ts <= GAP) {
    points.push({ ts: now, percent: device.percent, charging: device.charging === true });
  }
  const level = batteryLevel(device.percent, props.threshold);

  if (points.filter((p) => p.ts >= from).length < 2) {
    return (
      <div className={`peek-chart empty ${level}`}>
        <span>{t.peek.noCurve}</span>
      </div>
    );
  }

  const x = (ts: number) => Math.max(0, ((ts - from) / SPAN) * W);
  const y = (p: number) => 4 + (1 - p / 100) * (H - 8);

  // Morceaux continus (on coupe pendant les longues absences).
  const runs: (typeof points)[] = [];
  for (const p of points) {
    const run = runs[runs.length - 1];
    if (run && p.ts - run[run.length - 1].ts <= GAP) run.push(p);
    else runs.push([p]);
  }
  const line = (run: typeof points) =>
    run.map((p, i) => `${i ? "L" : "M"}${x(p.ts).toFixed(1)} ${y(p.percent).toFixed(1)}`).join(" ");
  const area = (run: typeof points) =>
    `${line(run)} L${x(run[run.length - 1].ts).toFixed(1)} ${H} L${x(run[0].ts).toFixed(1)} ${H} Z`;

  // Plages de charge.
  const charges: [number, number][] = [];
  for (let i = 1; i < points.length; i++) {
    if (points[i - 1].charging && points[i].ts - points[i - 1].ts <= GAP) {
      charges.push([x(points[i - 1].ts), x(points[i].ts)]);
    }
  }
  const end = points[points.length - 1];

  return (
    <figure className={`peek-chart ${level}`} aria-label={t.peek.lastHours}>
      <div className="peek-plot">
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden="true">
          <defs>
            <linearGradient id="peek-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0" className="peek-fill-top" />
              <stop offset="1" className="peek-fill-bottom" />
            </linearGradient>
          </defs>
          {charges.map(([a, b], i) => (
            <rect
              key={i}
              className="peek-charging"
              x={a}
              y={0}
              width={Math.max(1, b - a)}
              height={H}
            />
          ))}
          <line
            className="peek-threshold"
            x1={0}
            x2={W}
            y1={y(props.threshold)}
            y2={y(props.threshold)}
          />
          {runs.map((run, i) => (
            <g key={i}>
              <path className="peek-area" d={area(run)} />
              <path className="peek-line" d={line(run)} />
            </g>
          ))}
        </svg>
        {/* La pastille en HTML : un cercle SVG serait déformé par l'étirement. */}
        <span
          className="peek-dot"
          style={
            {
              left: `${(x(end.ts) / W) * 100}%`,
              top: `${(y(end.percent) / H) * 100}%`,
            } as CSSProperties
          }
        />
      </div>
      <figcaption>
        <span>{t.peek.lastHours}</span>
        <span>{t.peek.now}</span>
      </figcaption>
    </figure>
  );
}

/**
 * Trois chiffres clés sous la courbe, choisis parmi ce qu'on sait déjà :
 * l'heure où l'appareil sera vide (ou plein), l'autonomie d'une charge,
 * la santé de la batterie, l'usage de la semaine. Rien n'est calculé ici :
 * tout vient des modules `estimate`, `health` et `report`.
 */
function Stats(props: {
  t: Messages;
  device: Device;
  estimate?: Estimate;
  health?: HealthView;
  week?: DeviceWeek;
}) {
  const { t, estimate, health, week } = props;
  const clock = new Intl.DateTimeFormat(t.locale, { hour: "2-digit", minute: "2-digit" });
  const at = (minutes: number) => clock.format(new Date(Date.now() + minutes * 60_000));
  const tiles: { value: string; label: string; tone?: string }[] = [];
  if (estimate?.minutesToFull != null) {
    tiles.push({ value: at(estimate.minutesToFull), label: t.peek.fullAt, tone: "good" });
  } else if (estimate?.minutesLeft != null) {
    tiles.push({ value: at(estimate.minutesLeft), label: t.peek.emptyAt });
  }
  if (health?.latestHours != null) {
    tiles.push({ value: t.peek.hoursOrDays(health.latestHours), label: t.peek.perCharge });
  }
  if (health?.health != null) {
    const tone = health.health >= 85 ? "good" : health.health >= 70 ? "warning" : "critical";
    tiles.push({ value: t.percent(Math.round(health.health)), label: t.peek.health, tone });
  }
  if (week && week.usedHours > 0) {
    tiles.push({ value: t.peek.hoursOrDays(week.usedHours), label: t.peek.thisWeek });
  }
  if (tiles.length === 0) return null;
  return (
    <dl className="peek-stats">
      {tiles.slice(0, 3).map((tile) => (
        <div key={tile.label} className={tile.tone ?? ""}>
          <dt>{tile.label}</dt>
          <dd>{tile.value}</dd>
        </div>
      ))}
    </dl>
  );
}

function MicIcon(props: { off?: boolean }) {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" className="mic-icon">
      <rect x="9" y="3" width="6" height="11" rx="3" />
      <path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" />
      {props.off && <path className="mic-slash" d="M4 4l16 16" />}
    </svg>
  );
}

function MicPanel(props: {
  t: Messages;
  mic: MicStatus | null;
  onChange: (mic: MicStatus) => void;
}) {
  const { t, mic } = props;
  const [busy, setBusy] = useState(false);

  if (!mic) return <section className="peek-mic loading" aria-busy="true" />;
  if (!mic.available) {
    return (
      <section className="peek-mic">
        <div className="peek-mic-head">
          <span className="mic-tile">
            <MicIcon off />
          </span>
          <div className="peek-title">
            <div className="peek-name">{t.peek.micTitle}</div>
            <div className="peek-status">{t.peek.noMic}</div>
          </div>
        </div>
      </section>
    );
  }

  const run = (action: Promise<MicStatus>) => {
    setBusy(true);
    action
      .then(props.onChange)
      .catch(() => {})
      .finally(() => setBusy(false));
  };

  return (
    <section className={`peek-mic${mic.muted ? " muted" : ""}`}>
      <div className="peek-mic-head">
        <span className="mic-tile">
          <MicIcon off={mic.muted} />
        </span>
        <div className="peek-title">
          <div className="peek-name">{t.peek.micTitle}</div>
          <div className="peek-status" title={mic.device ?? undefined}>
            {mic.muted ? t.peek.micOff : mic.device ? shortName(mic.device) : t.peek.micOn}
          </div>
        </div>
        <button
          type="button"
          className={`mic-toggle${mic.muted ? " on" : ""}`}
          aria-pressed={mic.muted}
          disabled={busy}
          onClick={() => run(setMicMuted(!mic.muted))}
        >
          <MicIcon off={!mic.muted} />
          {mic.muted ? t.peek.unmuteAll : t.peek.muteAll}
        </button>
      </div>

      <div className="peek-apps-title">{t.peek.apps}</div>
      {mic.apps.length === 0 ? (
        <p className="peek-apps-empty">{t.peek.noApps}</p>
      ) : (
        <ul className="peek-apps">
          {mic.apps.map((app) => (
            <AppRow
              key={app.key}
              t={t}
              app={app}
              allMuted={mic.muted}
              onToggle={() => run(setAppMicMuted(app.key, !app.muted))}
            />
          ))}
        </ul>
      )}
      {linkedPairs(mic.apps).map(([a, b]) => (
        <p key={`${a}|${b}`} className="peek-hint">
          {t.peek.linkedHint(a, b)}
        </p>
      ))}
      {mic.muted && <p className="peek-hint">{t.peek.mutedHint}</p>}
    </section>
  );
}

/** Paires d'applis que Windows coupe ensemble, chacune une seule fois. */
function linkedPairs(apps: MicApp[]): [string, string][] {
  const pairs: [string, string][] = [];
  for (const app of apps) {
    for (const other of app.linked ?? []) {
      if (app.name < other) pairs.push([app.name, other]);
    }
  }
  return pairs;
}

/** « Micro (HyperX Cloud Alpha Wireless) » → « HyperX Cloud Alpha Wireless » :
 * Windows entoure le nom du matériel du type de l'entrée. */
function shortName(device: string) {
  const inner = /\((.+)\)\s*$/.exec(device);
  return inner ? inner[1] : device;
}

/** Couleur stable par appli, pour son monogramme. */
function hue(key: string) {
  let h = 0;
  for (const c of key) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
}

function AppRow(props: { t: Messages; app: MicApp; allMuted: boolean; onToggle: () => void }) {
  const { t, app } = props;
  const silent = app.muted || props.allMuted;
  const state = app.muted
    ? t.peek.mutedApp
    : props.allMuted
      ? t.peek.silenced
      : app.active
        ? t.peek.listening
        : t.peek.open;
  return (
    <li className={`peek-app${silent ? " silent" : ""}${app.active ? " active" : ""}`}>
      <span className="app-mono" style={{ "--hue": hue(app.key) } as CSSProperties}>
        {app.name.slice(0, 1).toUpperCase()}
      </span>
      <span className="app-name">{app.name}</span>
      <span className="app-state">
        {app.active && !silent && <span className="live-dot" aria-hidden="true" />}
        {state}
      </span>
      <button
        type="button"
        className={`icon-button app-mute${app.muted ? " on" : ""}`}
        aria-pressed={app.muted}
        aria-label={app.muted ? t.peek.unmuteApp(app.name) : t.peek.muteApp(app.name)}
        title={app.muted ? t.peek.unmuteApp(app.name) : t.peek.muteApp(app.name)}
        onClick={props.onToggle}
      >
        <MicIcon off={app.muted} />
      </button>
    </li>
  );
}

/** Paliers de sensibilité proposés, en DPI. */
const DPI_STAGES = [400, 800, 1600, 3200, 6400];

/**
 * Sensibilité de la souris Razer en un clic. La valeur est relue dans la
 * souris à chaque ouverture : un changement fait ailleurs (bouton DPI,
 * Synapse) s'affiche tel quel.
 */
function DpiPanel(props: { t: Messages; id: string }) {
  const { t, id } = props;
  const [dpi, setDpi] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const format = (n: number) => n.toLocaleString(t.locale);
  useEffect(() => {
    let alive = true;
    getMouseDpi(id)
      .then((value) => alive && setDpi(value))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [id]);
  const choose = (value: number) => {
    const before = dpi;
    setDpi(value);
    setMouseDpi(id, value)
      .then((actual) => {
        setError(null);
        setDpi(actual);
      })
      .catch((e) => {
        setError(String(e));
        setDpi(before);
      });
  };
  return (
    <section className="peek-mic peek-dpi">
      <div className="peek-setting">
        <div className="peek-title">
          <div className="peek-name">{t.peek.dpiTitle}</div>
          <div className="peek-status">
            {dpi === null ? t.peek.dpiUnknown : t.peek.dpiNow(format(dpi))}
          </div>
        </div>
      </div>
      <div className="peek-chips" role="radiogroup" aria-label={t.peek.dpiTitle}>
        {DPI_STAGES.map((stage) => (
          <button
            key={stage}
            type="button"
            role="radio"
            aria-checked={dpi === stage}
            aria-label={t.peek.dpiStage(format(stage))}
            className={dpi === stage ? "on" : ""}
            onClick={() => choose(stage)}
          >
            {format(stage)}
          </button>
        ))}
      </div>
      {error && (
        <p className="peek-hint peek-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

/** Extinction automatique proposée, en minutes (0 : jamais). */
const AUTO_OFF = [0, 10, 20, 30, 60];

/**
 * Réglages du casque HyperX : retour de voix, extinction, annonces. Le
 * casque ne sait pas les relire : on affiche la dernière valeur envoyée.
 */
function HeadsetPanel(props: {
  t: Messages;
  prefs: HeadsetPrefs;
  onSaved: (settings: Settings) => void;
}) {
  const { t } = props;
  const [draft, setDraft] = useState(props.prefs);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => setDraft(props.prefs), [props.prefs]);

  const save = (next: HeadsetPrefs) => {
    setDraft(next);
    setHeadset(next)
      .then((settings) => {
        setError(null);
        props.onSaved(settings);
      })
      .catch((e) => {
        setError(String(e));
        setDraft(props.prefs);
      });
  };

  // Replié par défaut : avec le micro et ses applis, la carte dépasserait
  // la hauteur permise et cacherait « Ouvrir la fiche ».
  if (!open) {
    return (
      <section className="peek-mic peek-headset">
        <button
          type="button"
          className="peek-disclosure"
          aria-expanded={false}
          onClick={() => setOpen(true)}
        >
          <span className="peek-title">
            <span className="peek-name">{t.peek.headsetTitle}</span>
            <span className="peek-status">
              {t.peek.sidetone} · {t.peek.autoOff.toLowerCase()}{" "}
              {draft.autoOffMinutes === 0 ? t.peek.never.toLowerCase() : t.peek.minutes(draft.autoOffMinutes)}
            </span>
          </span>
          <ChevronIcon />
        </button>
      </section>
    );
  }

  return (
    <section className="peek-mic peek-headset">
      <button
        type="button"
        className="peek-disclosure open"
        aria-expanded={true}
        onClick={() => setOpen(false)}
      >
        <span className="peek-apps-title">{t.peek.headsetTitle}</span>
        <ChevronIcon />
      </button>
      <div className="peek-setting">
        <div className="peek-title">
          <div className="peek-name">{t.peek.sidetone}</div>
          <div className="peek-status">{t.peek.sidetoneHint}</div>
        </div>
        <Switch
          label={t.peek.sidetone}
          checked={draft.sidetone}
          onChange={(sidetone) => save({ ...draft, sidetone })}
        />
      </div>
      {draft.sidetone && (
        <Slider
          value={draft.sidetoneLevel}
          min={0}
          max={100}
          step={5}
          label={t.peek.sidetoneLevel}
          valueText={t.percent(draft.sidetoneLevel)}
          onInput={(sidetoneLevel) => setDraft({ ...draft, sidetoneLevel })}
          onCommit={() => {
            if (draft.sidetoneLevel !== props.prefs.sidetoneLevel) save(draft);
          }}
        />
      )}
      <div className="peek-setting">
        <div className="peek-title">
          <div className="peek-name">{t.peek.autoOff}</div>
          <div className="peek-status">{t.peek.autoOffHint}</div>
        </div>
      </div>
      <div className="peek-chips" role="radiogroup" aria-label={t.peek.autoOff}>
        {AUTO_OFF.map((minutes) => (
          <button
            key={minutes}
            type="button"
            role="radio"
            aria-checked={draft.autoOffMinutes === minutes}
            className={draft.autoOffMinutes === minutes ? "on" : ""}
            onClick={() => save({ ...draft, autoOffMinutes: minutes })}
          >
            {minutes === 0 ? t.peek.never : t.peek.minutes(minutes)}
          </button>
        ))}
      </div>
      <div className="peek-setting">
        <div className="peek-title">
          <div className="peek-name">{t.peek.voicePrompts}</div>
          <div className="peek-status">{t.peek.voicePromptsHint}</div>
        </div>
        <Switch
          label={t.peek.voicePrompts}
          checked={draft.voicePrompts}
          onChange={(voicePrompts) => save({ ...draft, voicePrompts })}
        />
      </div>
      {error && (
        <p className="peek-hint peek-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
