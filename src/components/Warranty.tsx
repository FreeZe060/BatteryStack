// Garantie d'un appareil, sous sa santé de batterie (voir
// src-tauri/src/warranty.rs).
//
// Sans date d'achat : un lien discret « Ajouter la date d'achat ». Avec :
// un bouclier coloré selon l'usure, la date de fin, le temps restant, une
// fine barre du temps de garantie écoulé et le verdict (« Usure normale
// pour son âge » ou « Usure anormale… contacte le fabricant »).
import { type CSSProperties, useId, useState } from "react";
import type { Purchase, WarrantyView } from "../api";
import { useT } from "../i18n";
import { Select } from "./controls";

/** Durées proposées, en mois. 24 : la garantie légale en Europe. */
const DURATIONS = [6, 12, 24, 36, 60];

function today() {
  return new Date().toISOString().slice(0, 10);
}

/** Jours entre deux dates « AAAA-MM-JJ ». */
function daysBetween(from: string, to: string) {
  return Math.round((Date.parse(`${to}T00:00:00Z`) - Date.parse(`${from}T00:00:00Z`)) / 86_400_000);
}

export function Warranty(props: {
  name: string;
  purchase: Purchase | undefined;
  view: WarrantyView | undefined;
  onChange: (purchase: Purchase | undefined) => void;
}) {
  const t = useT();
  const w = t.warranty;
  const [editing, setEditing] = useState(false);
  const longDate = (date: string) =>
    new Intl.DateTimeFormat(t.locale, {
      day: "numeric",
      month: "long",
      year: "numeric",
      timeZone: "UTC",
    }).format(new Date(`${date}T00:00:00Z`));

  if (editing) {
    return (
      <WarrantyForm
        name={props.name}
        purchase={props.purchase}
        onCancel={() => setEditing(false)}
        onSave={(p) => {
          props.onChange(p);
          setEditing(false);
        }}
      />
    );
  }

  if (!props.purchase || !props.view) {
    return (
      <div className="warranty warranty-empty">
        <ShieldIcon />
        <div className="warranty-body">
          <button type="button" className="link-button" onClick={() => setEditing(true)}>
            {w.add}
          </button>
          <span className="warranty-hint">{w.addHint}</span>
        </div>
      </div>
    );
  }

  const v = props.view;
  const ended = v.daysLeft < 0;
  const tone = ended ? "ended" : v.actNow ? "critical" : v.abnormal ? "warning" : "good";
  const total = Math.max(1, daysBetween(props.purchase.date, v.endDate));
  const elapsed = Math.min(100, Math.max(0, ((total - v.daysLeft) / total) * 100));
  const left =
    v.daysLeft > 90 ? w.monthsLeft(Math.round(v.daysLeft / 30.44)) : w.daysLeft(v.daysLeft);

  let verdict: string;
  if (v.health === null || v.abnormal === null) verdict = w.unknown;
  else if (v.abnormal) verdict = w.abnormal(v.health, v.expectedHealth);
  else verdict = w.normal(v.health, v.expectedHealth);

  return (
    <div className={`warranty ${tone}`}>
      <ShieldIcon checked={!v.abnormal && !ended} />
      <div className="warranty-body">
        <span className="warranty-main">
          {ended ? w.ended(longDate(v.endDate)) : w.until(longDate(v.endDate))}
        </span>
        {!ended && (
          <div className="warranty-line">
            <span
              className="warranty-progress"
              role="img"
              aria-label={w.progressLabel(Math.round(elapsed))}
              style={{ "--p": `${elapsed}%` } as CSSProperties}
            />
            <span className="warranty-chip">{left}</span>
          </div>
        )}
        <span className="warranty-verdict">{verdict}</span>
        {!ended && v.abnormal && (
          <span className="warranty-advice">
            {v.actNow ? w.actNow(longDate(v.endDate)) : w.willWarn}
          </span>
        )}
      </div>
      <button type="button" className="text-button" onClick={() => setEditing(true)}>
        {w.edit}
      </button>
    </div>
  );
}

function WarrantyForm(props: {
  name: string;
  purchase: Purchase | undefined;
  onCancel: () => void;
  onSave: (purchase: Purchase | undefined) => void;
}) {
  const t = useT();
  const w = t.warranty;
  const id = useId();
  const [date, setDate] = useState(props.purchase?.date ?? "");
  const [months, setMonths] = useState(props.purchase?.warrantyMonths ?? 24);
  const valid = /^\d{4}-\d{2}-\d{2}$/.test(date) && !Number.isNaN(Date.parse(date));
  const future = valid && date > today();
  const error = date && !valid ? w.invalid : future ? w.future : null;

  return (
    <form
      className="warranty warranty-form"
      aria-label={`${w.title} : ${props.name}`}
      onSubmit={(e) => {
        e.preventDefault();
        if (valid && !future) props.onSave({ date, warrantyMonths: months });
      }}
    >
      <ShieldIcon />
      <div className="warranty-body">
        <div className="warranty-fields">
          <label className="warranty-field" htmlFor={`${id}-date`}>
            <span>{w.bought}</span>
            <input
              id={`${id}-date`}
              className="date-input"
              type="date"
              value={date}
              max={today()}
              onChange={(e) => setDate(e.target.value)}
              aria-invalid={error ? true : undefined}
              autoFocus
            />
          </label>
          <div className="warranty-field">
            <span>{w.duration}</span>
            <Select
              label={w.duration}
              value={months}
              options={DURATIONS.map((m) => ({ value: m, label: w.months(m) }))}
              onChange={setMonths}
            />
          </div>
        </div>
        <span className={error ? "warranty-error" : "warranty-hint"}>{error ?? w.legal}</span>
        <div className="warranty-actions">
          <button type="submit" className="button accent" disabled={!valid || future}>
            {w.save}
          </button>
          <button type="button" className="button" onClick={props.onCancel}>
            {w.cancel}
          </button>
          {props.purchase && (
            <button
              type="button"
              className="text-button warranty-remove"
              onClick={() => props.onSave(undefined)}
            >
              {w.remove}
            </button>
          )}
        </div>
      </div>
    </form>
  );
}

/** Bouclier au trait, avec une coche quand tout va bien. */
function ShieldIcon(props: { checked?: boolean }) {
  return (
    <svg className="warranty-icon" viewBox="0 0 20 20" aria-hidden="true">
      <path d="M10 2.2 16 4.6v4.6c0 3.9-2.5 6.9-6 8.6-3.5-1.7-6-4.7-6-8.6V4.6z" />
      {props.checked && <path d="m7.2 10 2 2 3.8-4" />}
    </svg>
  );
}
