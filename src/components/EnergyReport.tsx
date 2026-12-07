// Bilan énergie (voir src-tauri/src/energy.rs).
//
// En haut, l'électricité tirée de la prise par tous les appareils, avec un
// repère parlant (des recharges de smartphone) et une barre par mois pour
// le nombre de recharges. Puis une ligne par appareil : son rythme de
// recharge, ses deux habitudes qui comptent pour la batterie, et la jauge
// de durée de vie, pleine jusqu'à « à ce rythme » et en pointillés jusqu'à
// « avec des habitudes idéales ». L'écart entre les deux, c'est ce que les
// habitudes coûtent.
import type { CSSProperties } from "react";
import type { DeviceKind, EnergyView } from "../api";
import { useT } from "../i18n";
import { Pictogram } from "./Pictogram";

/** Mois affichés au plus dans le graphique du haut. */
const MONTHS_SHOWN = 6;
/** Une recharge de smartphone tirée de la prise : ~15 Wh de batterie ÷ 85 %. */
const PHONE_CHARGE_WH = 18;
/** Au-delà, une habitude est signalée (orange). */
const DEEP_WARN = 0.3;
const FULL_WARN_HOURS = 2;
/** Rendement de recharge, le même que dans energy.rs. */
const CHARGE_EFFICIENCY = 0.85;

type Named = { id: string; name: string; kind: DeviceKind };

/** Les mois des `MONTHS_SHOWN` derniers, tous appareils confondus. */
export function monthlyTotals(views: EnergyView[], now: Date) {
  const months = Array.from({ length: MONTHS_SHOWN }, (_, i) => {
    const d = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - (MONTHS_SHOWN - 1 - i), 1));
    const key = `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, "0")}`;
    return { key, date: d, charges: 0, wh: 0 };
  });
  for (const view of views) {
    for (const m of view.months) {
      const slot = months.find((s) => s.key === m.month);
      if (slot) {
        slot.charges += m.charges;
        slot.wh += m.wh;
      }
    }
  }
  return months;
}

export function EnergyReport(props: {
  /** Appareils connus (connectés ou non), pour les noms et pictogrammes. */
  devices: Named[];
  energy: Record<string, EnergyView>;
  now: Date;
}) {
  const t = useT();
  const rows = props.devices.filter((d) => props.energy[d.id]?.months.length);

  if (rows.length === 0) {
    return (
      <div className="card">
        <p className="setting-description energy-empty">{t.energy.empty}</p>
      </div>
    );
  }

  const months = monthlyTotals(
    rows.map((d) => props.energy[d.id]),
    props.now,
  );
  // Le total porte sur les mois où il y a eu au moins une recharge, depuis
  // la première : « sur 3 mois » quand le suivi a commencé il y a 3 mois.
  const first = months.findIndex((m) => m.charges > 0 || m.wh > 0);
  const span = first === -1 ? 1 : MONTHS_SHOWN - first;
  const totalWh = months.reduce((sum, m) => sum + m.wh, 0);
  const peak = Math.max(...months.map((m) => m.charges), 1);
  const monthFormat = new Intl.DateTimeFormat(t.locale, { month: "short", timeZone: "UTC" });
  const longFormat = new Intl.DateTimeFormat(t.locale, { month: "long", timeZone: "UTC" });

  // Capacités retenues, une fois par type, pour la note du bas.
  const capacities = [...new Map(rows.map((d) => [d.kind, props.energy[d.id].capacityWh]))]
    .map(([kind, wh]) => t.energy.capacityOf(t.energy.kinds[kind], t.energy.wh(wh)))
    .join(", ");

  return (
    <div className="card energy">
      <div className="energy-hero">
        <div className="energy-total">
          <span className="energy-number">{t.energy.kwh(totalWh)}</span>
          <span className="energy-label">{t.energy.yearLabel(span)}</span>
          <span className="energy-phones">
            <PhoneIcon />
            {t.energy.phones(totalWh / PHONE_CHARGE_WH)}
          </span>
        </div>
        <div className="energy-months" role="img" aria-label={t.energy.chartLabel}>
          {months.map((m, i) => (
            <div
              key={m.key}
              className={`energy-month${i === months.length - 1 ? " current" : ""}${
                m.charges === 0 ? " idle" : ""
              }`}
              style={{ "--h": `${(m.charges / peak) * 100}%`, "--i": i } as CSSProperties}
              title={t.energy.barTitle(longFormat.format(m.date), m.charges, t.energy.wh(m.wh))}
            >
              <span className="energy-count">{m.charges > 0 ? m.charges : ""}</span>
              <span className="energy-bar" />
              <span className="energy-month-name">
                {monthFormat.format(m.date).replace(".", "")}
              </span>
            </div>
          ))}
        </div>
      </div>

      <ul className="energy-devices">
        {rows.map((d) => (
          <EnergyRow key={d.id} device={d} view={props.energy[d.id]} now={props.now} />
        ))}
      </ul>
      <p className="energy-note">{t.energy.note(capacities)}</p>
    </div>
  );
}

function EnergyRow(props: { device: Named; view: EnergyView; now: Date }) {
  const { device, view } = props;
  const t = useT();
  const key = `${props.now.getUTCFullYear()}-${String(props.now.getUTCMonth() + 1).padStart(2, "0")}`;
  const current = view.months.find((m) => m.month === key);

  const meta =
    view.chargesPerMonth !== null
      ? `${t.energy.perMonth(view.chargesPerMonth)} · ${t.energy.whPerMonth(
          t.energy.wh(((view.cyclesPerMonth ?? 0) * view.capacityWh) / CHARGE_EFFICIENCY),
        )}`
      : `${t.energy.thisMonth(current?.charges ?? 0)} · ${t.energy.measuring}`;

  const deepBad = (view.deepShare ?? 0) >= DEEP_WARN;
  const fullBad = (view.fullHoursPerCharge ?? 0) >= FULL_WARN_HOURS;
  const life = view.lifeYears;
  const ideal = view.idealLifeYears;
  // Quelques mois sur dix ans, c'est du bruit : en dessous de 10 % de la
  // durée idéale (et de 3 mois), on dit que les habitudes ménagent déjà la batterie.
  const rawLost = life !== null && ideal !== null ? (ideal - life) * 12 : 0;
  const lostMonths =
    ideal !== null && rawLost >= Math.max(3, ideal * 12 * 0.1) ? Math.round(rawLost) : 0;
  const tone = deepBad || fullBad ? "warning" : "good";
  const tip = deepBad ? t.energy.tipDeep : fullBad ? t.energy.tipFull : t.energy.tipGood;

  return (
    <li className={`energy-device ${tone}`}>
      <div className="energy-head">
        <div className="device-tile">
          <Pictogram kind={device.kind} />
        </div>
        <div className="device-text">
          <div className="device-name" title={device.name}>
            {device.name}
          </div>
          <div className="device-meta">{meta}</div>
        </div>
      </div>

      {view.deepShare === null ? (
        <p className="energy-tip">{t.energy.noCharge}</p>
      ) : (
        <>
          <dl className="energy-habits">
            <div className={deepBad ? "warning" : "good"}>
              <dt>{t.energy.deep}</dt>
              <dd>{t.energy.deepValue(view.deepShare)}</dd>
            </div>
            <div className={fullBad ? "warning" : "good"}>
              <dt>{t.energy.full}</dt>
              <dd>{t.energy.fullValue(view.fullHoursPerCharge ?? 0)}</dd>
            </div>
          </dl>

          {life !== null && ideal !== null && (
            <div
              className="energy-life"
              title={t.energy.lifeTitle(t.energy.years(life), t.energy.years(ideal))}
            >
              <div className="energy-life-head">
                <span>{t.energy.life}</span>
                <strong>{t.energy.years(life)}</strong>
              </div>
              <div
                className="energy-life-track"
                style={{ "--life": `${Math.min(100, (life / ideal) * 100)}%` } as CSSProperties}
              >
                <span className="energy-life-fill" />
                <span className="energy-life-ideal">{t.energy.years(ideal)}</span>
              </div>
              <p className="energy-life-lost">{t.energy.lost(lostMonths)}</p>
            </div>
          )}
          <p className="energy-tip">{tip}</p>
        </>
      )}
    </li>
  );
}

/** Petit smartphone au trait, pour le repère « recharges de smartphone ». */
function PhoneIcon() {
  return (
    <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
      <rect x="4.5" y="1.5" width="7" height="13" rx="1.6" fill="none" stroke="currentColor" strokeWidth="1.2" />
      <path d="M7 12.5h2" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" />
    </svg>
  );
}
