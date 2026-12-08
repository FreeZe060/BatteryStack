// Santé de la batterie, mois après mois (voir src-tauri/src/health.rs).
//
// Une ligne par appareil : son verdict (« Bonne », « Fatiguée »…), la
// santé en grand, et une barre par mois pour son autonomie par charge,
// avec la meilleure en pointillés. Une batterie qui s'use se lit d'un coup
// d'œil : les barres descendent sous la ligne.
//
// Dessous, la prévision de fin de vie : la tendance des barres prolongée
// jusqu'à 70 % de la meilleure autonomie (« Sous 70 % vers mars 2028 »),
// avec une petite frise qui va d'aujourd'hui à cette date, puis la garantie.
import type { CSSProperties, ReactNode } from "react";
import type { DeviceKind, HealthForecast, HealthView, Purchase, WarrantyView } from "../api";
import { type Messages, useT } from "../i18n";
import { Pictogram } from "./Pictogram";
import { Warranty } from "./Warranty";

/** Mois affichés au plus (les plus récents). */
const MONTHS_SHOWN = 12;

export type HealthGrade = "new" | "good" | "tired" | "worn";

/** Verdict à partir de la santé en %. Mêmes couleurs que les niveaux de batterie. */
export function healthGrade(health: number): HealthGrade {
  if (health >= 95) return "new";
  if (health >= 85) return "good";
  if (health >= 75) return "tired";
  return "worn";
}

const GRADE_LEVEL: Record<HealthGrade, string> = {
  new: "good",
  good: "good",
  tired: "warning",
  worn: "critical",
};

type Named = { id: string; name: string; kind: DeviceKind };

export function BatteryHealth(props: {
  /** Appareils connus (connectés ou non), pour les noms et pictogrammes. */
  devices: Named[];
  health: Record<string, HealthView>;
  /** Dates d'achat enregistrées, et l'état de garantie calculé par Rust. */
  purchases: Record<string, Purchase>;
  warranties: Record<string, WarrantyView>;
  onPurchaseChange: (id: string, purchase: Purchase | undefined) => void;
}) {
  const t = useT();
  const rows = props.devices.filter((d) => props.health[d.id]?.months.length);

  if (rows.length === 0) {
    return (
      <div className="card history-empty">
        <p className="setting-description">{t.health.empty}</p>
      </div>
    );
  }

  return (
    <div className="card health-list">
      {rows.map((d) => (
        <HealthRow key={d.id} device={d} view={props.health[d.id]}>
          <Warranty
            name={d.name}
            purchase={props.purchases[d.id]}
            view={props.warranties[d.id]}
            onChange={(p) => props.onPurchaseChange(d.id, p)}
          />
        </HealthRow>
      ))}
      <p className="health-note">{t.health.note}</p>
    </div>
  );
}

function verdict(t: Messages, view: HealthView) {
  const measured = view.months.filter((m) => m.hoursPerCharge !== null).length;
  if (view.health !== null && view.latestHours !== null && view.bestHours !== null) {
    return t.health.versus(t.history.hours(view.latestHours), t.history.hours(view.bestHours));
  }
  if (measured === 1 && view.latestHours !== null) {
    return t.health.firstMonth(t.history.hours(view.latestHours));
  }
  return t.health.measuring;
}

function HealthRow(props: { device: Named; view: HealthView; children?: ReactNode }) {
  const { device, view } = props;
  const t = useT();
  const monthFormat = new Intl.DateTimeFormat(t.locale, { month: "short", timeZone: "UTC" });
  const longFormat = new Intl.DateTimeFormat(t.locale, {
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });
  const months = view.months.slice(-MONTHS_SHOWN);
  const top = Math.max(...months.map((m) => m.hoursPerCharge ?? 0), view.bestHours ?? 0, 1);
  // Échelle de la moitié du meilleur mois jusqu'au meilleur : une batterie à
  // 90 % a des barres aux trois quarts, l'usure se voit (une échelle depuis
  // zéro donnerait des barres presque identiques).
  const floor = top / 2;
  const heightOf = (hours: number) => Math.max(4, ((hours - floor) / (top - floor)) * 100);
  const latestIndex = months.map((m) => m.hoursPerCharge !== null).lastIndexOf(true);
  const grade = view.health !== null ? healthGrade(view.health) : null;
  const dateOf = (month: string) => new Date(`${month}-01T00:00:00Z`);

  return (
    <section className={`health-row ${grade ? GRADE_LEVEL[grade] : "pending"}`}>
      <div className="health-head">
        <div className="device-tile">
          <Pictogram kind={device.kind} />
        </div>
        <div className="device-text">
          <div className="device-name" title={device.name}>
            {device.name}
          </div>
          <div className="device-meta">{verdict(t, view)}</div>
        </div>
        <div className="health-score">
          {view.health !== null && grade ? (
            <>
              <span className="health-value" aria-label={t.health.scoreLabel(view.health)}>
                {view.health}
                <span className="unit">%</span>
              </span>
              <span className="health-grade">{t.health.grades[grade]}</span>
            </>
          ) : (
            <span className="health-grade">{t.health.pending}</span>
          )}
        </div>
      </div>

      <div
        className="health-bars"
        role="img"
        aria-label={t.health.chartLabel(device.name)}
        style={{ "--best": `${heightOf(view.bestHours ?? top)}%` } as CSSProperties}
      >
        {view.bestHours !== null && <span className="health-best" aria-hidden="true" />}
        {months.map((m, i) => {
          const measured = m.hoursPerCharge !== null;
          // Mois pas encore mesuré : une barre hachurée basse, « en attente ».
          const height = measured ? heightOf(m.hoursPerCharge!) : 28;
          const label = longFormat.format(dateOf(m.month));
          return (
            <div
              key={m.month}
              className={`health-bar${measured ? "" : " unmeasured"}${
                i === latestIndex ? " latest" : ""
              }`}
              style={{ "--h": `${height}%`, "--i": i } as CSSProperties}
              title={
                measured
                  ? t.health.barTitle(label, t.history.hours(m.hoursPerCharge!), Math.round(m.usedHours))
                  : t.health.barPending(label)
              }
            >
              <span className="health-fill" />
              <span className="health-month">
                {monthFormat.format(dateOf(m.month)).replace(".", "")}
              </span>
            </div>
          );
        })}
      </div>

      {view.health !== null && (
        <ForecastLine forecast={view.forecast} health={view.health} name={device.name} />
      )}
      {props.children}
    </section>
  );
}

/** Mois écoulés entre aujourd'hui et « AAAA-MM ». */
function monthsUntil(month: string, now = new Date()): number {
  const [y, m] = month.split("-").map(Number);
  return (y - now.getUTCFullYear()) * 12 + (m - 1 - now.getUTCMonth());
}

/** Points par an : entier au-delà de 3, sinon une décimale (« 1,5 »). */
function formatPoints(t: Messages, points: number) {
  return new Intl.NumberFormat(t.locale, {
    maximumFractionDigits: points >= 3 ? 0 : 1,
  }).format(points);
}

/**
 * Prévision de fin de vie. Trois cas : une date (avec la frise et le compte
 * à rebours), pas de date (usure nulle ou trop lente), ou déjà en fin de vie.
 */
function ForecastLine(props: { forecast: HealthForecast | null; health: number; name: string }) {
  const t = useT();
  const f = props.forecast;
  const text = t.health.forecast;

  if (!f) {
    return <p className="forecast forecast-quiet">{text.waiting}</p>;
  }

  if (f.alreadyBelow) {
    return (
      <div className="forecast forecast-end" title={text.belowHint}>
        <ForecastIcon />
        <span className="forecast-main">{text.below}</span>
      </div>
    );
  }

  if (!f.belowMonth) {
    return (
      <div className="forecast forecast-calm">
        <ForecastIcon flat />
        <span className="forecast-main">{f.lossPerYear < 0.5 ? text.stable : text.far}</span>
      </div>
    );
  }

  const when = new Intl.DateTimeFormat(t.locale, {
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${f.belowMonth}-01T00:00:00Z`));
  const left = Math.max(0, monthsUntil(f.belowMonth));
  // Frise : de la santé actuelle (à gauche) jusqu'à 70 % (à droite). Le
  // curseur avance à mesure que la batterie s'en approche.
  const progress = Math.min(100, Math.max(0, ((100 - props.health) / 30) * 100));
  const main = text.date(when);

  return (
    <div className="forecast" role="group" aria-label={text.label(props.name, main)}>
      <ForecastIcon />
      <span className="forecast-main">{main}</span>
      <span className="forecast-chip">{text.within(left)}</span>
      <span className="forecast-sub">{text.loss(formatPoints(t, f.lossPerYear))}</span>
      <span
        className="forecast-track"
        aria-hidden="true"
        style={{ "--p": `${progress}%` } as CSSProperties}
      >
        <span className="forecast-knob" />
      </span>
    </div>
  );
}

/** Courbe qui descend vers une ligne pointillée (à plat : pas d'usure). */
function ForecastIcon(props: { flat?: boolean }) {
  return (
    <svg className="forecast-icon" viewBox="0 0 20 20" aria-hidden="true">
      <path d="M2 16.5h16" strokeDasharray="2 2" />
      <path d={props.flat ? "M2 7c4 0 5 0 8 0s4 0 8 0" : "M2 4c4 0 6 1.5 8 4.5S14 14 18 15"} />
      {!props.flat && <circle cx="18" cy="15" r="1.6" />}
    </svg>
  );
}
