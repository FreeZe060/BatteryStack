// Bilan de la semaine (voir src-tauri/src/report.rs) : le temps
// d'utilisation en grand, une barre par jour, puis combien de jours chaque
// appareil a tenu sur une charge. Mêmes chiffres que la notification du
// dimanche soir, dont l'interrupteur est en bas de la carte.
import type { CSSProperties, ReactNode } from "react";
import type { DeviceKind, DeviceWeek, Sample } from "../api";
import { useT } from "../i18n";
import { Pictogram } from "./Pictogram";

/** Même règle que report.rs : deux points à moins de 40 min, l'appareil était allumé. */
const ON_GAP = 40 * 60;

/**
 * Heures d'utilisation par jour local, des 6 jours précédents jusqu'à
 * aujourd'hui. Un intervalle est compté le jour où il commence.
 */
export function dailyHours(samples: Sample[], today: Date): { day: Date; hours: number }[] {
  const start = new Date(today);
  start.setHours(0, 0, 0, 0);
  const days = Array.from({ length: 7 }, (_, i) => {
    const day = new Date(start);
    day.setDate(start.getDate() - 6 + i);
    return { day, hours: 0 };
  });
  const first = days[0].day.getTime() / 1000;
  for (let i = 1; i < samples.length; i++) {
    const [a] = samples[i - 1];
    const [b] = samples[i];
    const dt = b - a;
    if (a < first || dt <= 0 || dt > ON_GAP) continue;
    const date = new Date(a * 1000);
    date.setHours(0, 0, 0, 0);
    const slot = days.find((d) => d.day.getTime() === date.getTime());
    if (slot) slot.hours += dt / 3600;
  }
  return days;
}

type Named = { id: string; name: string; kind: DeviceKind };

export function WeekReport(props: {
  weeks: DeviceWeek[];
  devices: Named[];
  history: Record<string, Sample[]>;
  now: Date;
  /** Ligne de réglage (interrupteur du rapport du dimanche), en bas de la carte. */
  footer: ReactNode;
}) {
  const t = useT();
  const rows = props.weeks
    .map((week) => ({ week, device: props.devices.find((d) => d.id === week.id) }))
    .filter((r): r is { week: DeviceWeek; device: Named } => r.device !== undefined);
  const top = rows[0];

  if (!top) {
    return (
      <div className="card">
        <p className="setting-description week-empty">{t.week.empty}</p>
        {props.footer}
      </div>
    );
  }

  const days = dailyHours(props.history[top.device.id] ?? [], props.now);
  const peak = Math.max(...days.map((d) => d.hours), 1);
  const dayFormat = new Intl.DateTimeFormat(t.locale, { weekday: "narrow" });
  const longFormat = new Intl.DateTimeFormat(t.locale, { weekday: "long" });

  return (
    <div className="card week">
      <div className="week-hero">
        <div className="week-total">
          <span className="week-number">{t.week.hours(top.week.usedHours)}</span>
          <span className="week-label">{t.week.usedLabel}</span>
        </div>
        <div className="week-days" role="img" aria-label={t.week.dailyLabel(top.device.name)}>
          {days.map((d, i) => (
            <div
              key={d.day.getTime()}
              className={`week-day${i === days.length - 1 ? " today" : ""}${
                d.hours === 0 ? " idle" : ""
              }`}
              style={{ "--h": `${(d.hours / peak) * 100}%`, "--i": i } as CSSProperties}
              title={t.week.dayTitle(longFormat.format(d.day), t.week.hours(d.hours))}
            >
              <span className="week-day-bar" />
              <span className="week-day-name">{dayFormat.format(d.day)}</span>
            </div>
          ))}
        </div>
      </div>

      <ul className="week-devices">
        {rows.map(({ week, device }) => (
          <li key={week.id} className="week-device">
            <div className="device-tile">
              <Pictogram kind={device.kind} />
            </div>
            <div className="device-text">
              <div className="device-name" title={device.name}>
                {device.name}
              </div>
              <div className="device-meta">
                {t.week.on(t.week.hours(week.usedHours))} · {t.week.charges(week.charges)}
              </div>
            </div>
            <div className={`week-lasted${week.daysPerCharge === null ? " pending" : ""}`}>
              <strong>
                {week.daysPerCharge === null ? t.week.toMeasure : t.week.days(week.daysPerCharge)}
              </strong>
              {week.daysPerCharge !== null && <span>{t.week.perCharge}</span>}
            </div>
          </li>
        ))}
      </ul>
      {props.footer}
    </div>
  );
}
