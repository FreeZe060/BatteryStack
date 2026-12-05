import { type PointerEvent, useMemo, useRef, useState } from "react";
import type { Device, Sample } from "../api";
import {
  type Point,
  chargeCount,
  chargingRanges,
  drainPerHour,
  toPoints,
  wearTrend,
} from "../history";
import { Pictogram } from "./Pictogram";
import { type Messages, useT } from "../i18n";

const DAY = 24 * 3600;
/** Au-delà de cet écart entre deux points, l'appareil était éteint : on coupe la courbe. */
const GAP = 2 * 3600;

// Repère du dessin : 0-1000 en largeur (le temps), 0-100 en hauteur (le %).
// Le SVG est étiré à la taille de la carte ; les textes sont en HTML pour
// rester nets quelle que soit la largeur.
const W = 1000;
const H = 100;


/** Découpe la courbe là où l'appareil n'a rien remonté pendant longtemps. */
function runs(points: Point[]): Point[][] {
  const out: Point[][] = [];
  for (const p of points) {
    const run = out[out.length - 1];
    if (run && p.t - run[run.length - 1].t <= GAP) run.push(p);
    else out.push([p]);
  }
  return out;
}

export function HistoryChart(props: {
  devices: Device[];
  history: Record<string, Sample[]>;
  thresholdOf: (id: string) => number;
}) {
  // Appareils qui ont un historique (même déconnectés en ce moment).
  const withHistory = props.devices.filter((d) => (props.history[d.id]?.length ?? 0) > 1);
  const [selected, setSelected] = useState<string | null>(null);
  const t = useT();
  const device = withHistory.find((d) => d.id === selected) ?? withHistory[0];

  if (!device) {
    return (
      <div className="card history-empty">
        <p className="setting-description">
          {t.history.empty}
        </p>
      </div>
    );
  }

  return (
    <div className="card history">
      {withHistory.length > 1 && (
        <div className="history-tabs" role="tablist" aria-label={t.history.tabs}>
          {withHistory.map((d) => (
            <button
              key={d.id}
              type="button"
              role="tab"
              aria-selected={d.id === device.id}
              className="history-tab"
              title={d.name}
              onClick={() => setSelected(d.id)}
            >
              <Pictogram kind={d.kind} />
              <span>{d.name}</span>
            </button>
          ))}
        </div>
      )}
      <DeviceHistory
        key={device.id}
        samples={props.history[device.id]}
        threshold={props.thresholdOf(device.id)}
      />
    </div>
  );
}

function DeviceHistory(props: { samples: Sample[]; threshold: number }) {
  const t = useT();
  const dayFormat = new Intl.DateTimeFormat(t.locale, { weekday: "short" });
  const pointFormat = new Intl.DateTimeFormat(t.locale, {
    weekday: "long",
    hour: "2-digit",
    minute: "2-digit",
  });
  const points = useMemo(() => toPoints(props.samples), [props.samples]);
  const end = points[points.length - 1].t;
  const start = end - 7 * DAY;
  const x = (t: number) => ((t - start) / (end - start)) * W;
  const y = (percent: number) => H - percent;

  const lines = runs(points.filter((p) => p.t >= start));
  const linePath = lines
    .map((run) => run.map((p, i) => `${i ? "L" : "M"}${x(p.t).toFixed(1)},${y(p.percent)}`).join(""))
    .join("");
  const areaPath = lines
    .map((run) => {
      const top = run.map((p) => `L${x(p.t).toFixed(1)},${y(p.percent)}`).join("");
      return `M${x(run[0].t).toFixed(1)},${H}${top}L${x(run[run.length - 1].t).toFixed(1)},${H}Z`;
    })
    .join("");

  // Un trait par début de journée (minuit, heure locale).
  const days: number[] = [];
  const midnight = new Date(start * 1000);
  midnight.setHours(24, 0, 0, 0);
  for (let t = midnight.getTime() / 1000; t < end; t += DAY) days.push(t);

  // Survol : le point le plus proche du pointeur.
  const plot = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<Point | null>(null);
  const onMove = (e: PointerEvent) => {
    const box = plot.current?.getBoundingClientRect();
    if (!box) return;
    const t = start + ((e.clientX - box.left) / box.width) * (end - start);
    let best = points[0];
    for (const p of points) if (Math.abs(p.t - t) < Math.abs(best.t - t)) best = p;
    setHover(best);
  };

  const drain = drainPerHour(points);
  const charges = chargeCount(points);
  const wear = wearTrend(points, end);
  const last = points[points.length - 1];

  return (
    <>
      <div
        ref={plot}
        className="history-plot"
        onPointerMove={onMove}
        onPointerLeave={() => setHover(null)}
      >
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden="true">
          <defs>
            <linearGradient id="history-area" x1="0" x2="0" y1="0" y2="1">
              <stop offset="0" className="history-area-top" />
              <stop offset="1" className="history-area-bottom" />
            </linearGradient>
          </defs>
          {chargingRanges(points).map(([a, b]) => (
            <rect
              key={a}
              className="history-charge"
              x={x(a)}
              y={0}
              width={Math.max(2, x(b) - x(a))}
              height={H}
            />
          ))}
          {days.map((t) => (
            <line key={t} className="history-day" x1={x(t)} x2={x(t)} y1={0} y2={H} />
          ))}
          <line className="history-mid" x1={0} x2={W} y1={y(50)} y2={y(50)} />
          <path className="history-area" d={areaPath} />
          <path className="history-line" d={linePath} />
          <line
            className="history-threshold"
            x1={0}
            x2={W}
            y1={y(props.threshold)}
            y2={y(props.threshold)}
          />
          {hover && (
            <line className="history-cursor" x1={x(hover.t)} x2={x(hover.t)} y1={0} y2={H} />
          )}
        </svg>
        {/* Les repères et la bulle sont en HTML, posés en pourcentages. */}
        <span className="history-axis" style={{ top: "0%" }}>
          100
        </span>
        <span className="history-axis" style={{ top: "50%" }}>
          50
        </span>
        <span className="history-now" style={{ top: `${100 - last.percent}%` }} />
        {hover && (
          <>
            <span
              className="history-dot"
              style={{ left: `${(x(hover.t) / W) * 100}%`, top: `${100 - hover.percent}%` }}
            />
            <div
              className="history-tip"
              style={{ left: `${Math.min(80, Math.max(20, (x(hover.t) / W) * 100))}%` }}
              role="status"
            >
              <div>
                <strong>{t.percent(hover.percent)}</strong>
                {hover.charging ? t.history.charging : ""}
              </div>
              <span>{pointFormat.format(new Date(hover.t * 1000))}</span>
            </div>
          </>
        )}
      </div>
      <div className="history-days" aria-hidden="true">
        {days.map((t) => (
          <span key={t} style={{ left: `${(x(t + DAY / 2) / W) * 100}%` }}>
            {dayFormat.format(new Date(t * 1000)).replace(".", "")}
          </span>
        ))}
      </div>

      <dl className="history-facts">
        <div>
          <dt>{t.history.runtime}</dt>
          <dd>{drain ? `≈ ${t.history.hours(100 / drain)}` : t.history.toMeasure}</dd>
        </div>
        <div>
          <dt>{t.history.charges}</dt>
          <dd>{charges === 0 ? t.history.none : charges}</dd>
        </div>
        <div>
          <dt>{t.history.wear}</dt>
          <dd className={`wear-${wear.trend}`}>{wearLabel(t, wear.trend, wear.ratio)}</dd>
        </div>
      </dl>
    </>
  );
}

function wearLabel(t: Messages, trend: string, ratio: number) {
  switch (trend) {
    case "faster":
      return t.history.faster(Math.round((ratio - 1) * 100));
    case "slower":
      return t.history.slower;
    case "stable":
      return t.history.stable;
    default:
      return t.history.tooEarly;
  }
}
