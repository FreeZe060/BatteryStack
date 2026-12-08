// Valeur de revente d'un appareil, dans sa fiche (voir src-tauri/src/resale.rs).
//
// En haut, l'estimation et une jauge « prix payé → ce qu'il vaut », avec la
// fourchette en bande claire. Dessous, d'où vient le chiffre : prix d'achat
// (modifiable dans la ligne), part gardée selon l'âge, part gardée selon la
// batterie. Enfin, le rapport d'état : une image à joindre à une annonce.
import { type CSSProperties, useEffect, useRef, useState } from "react";
import type { HealthView, KnownDevice } from "../api";
import { getHealth } from "../api";
import { Section } from "../components/controls";
import { useT } from "../i18n";
import {
  type JournalEntry,
  type ResaleView,
  getJournal,
  getResale,
  saveResaleReport,
  setPurchasePrice,
} from "./api";
import { currentFirmware } from "./DeviceLife";
import { useLifeT } from "./messages";
import { drawReport, toPng } from "./reportCard";

export default function Resale(props: { device: KnownDevice; now: Date }) {
  const { device, now } = props;
  const t = useT();
  const life = useLifeT();
  const r = life.resale;
  const [view, setView] = useState<ResaleView | null | undefined>(undefined);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getResale()
      .then((all) => setView(all[device.id] ?? null))
      .catch(() => setView(null));
  }, [device.id]);

  const submit = async (price: number | null) => {
    if (price !== null && !(price >= 1 && price <= 5000)) {
      setError(r.invalid);
      return;
    }
    try {
      const all = await setPurchasePrice(device.id, price);
      setView(all[device.id] ?? null);
      setEditing(false);
      setError(null);
    } catch {
      setError(r.failed);
    }
  };
  const parse = (text: string) => Number(text.replace(/\s|€/g, "").replace(",", "."));

  if (view === undefined) return null;

  const priceForm = (
    <form
      className="resale-form"
      onSubmit={(e) => {
        e.preventDefault();
        submit(parse(draft));
      }}
    >
      <label className="resale-input">
        <span className="visually-hidden">{r.price}</span>
        <input
          type="text"
          inputMode="decimal"
          autoFocus={editing}
          placeholder={r.pricePlaceholder}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          aria-invalid={error !== null}
        />
        <span aria-hidden="true">€</span>
      </label>
      <button type="submit" className="button accent">
        {view ? r.save : r.estimate}
      </button>
      {editing && (
        <button type="button" className="button" onClick={() => setEditing(false)}>
          {r.cancel}
        </button>
      )}
    </form>
  );

  if (view === null) {
    return (
      <Section title={r.title}>
        <div className="card resale-ask">
          <p className="setting-description">{r.askPrice}</p>
          {priceForm}
          {error && <p className="resale-error">{error}</p>}
        </div>
      </Section>
    );
  }

  const euros = r.euros;
  const share = (n: number) => `${Math.min(100, (n / view.price) * 100)}%`;

  return (
    <Section title={r.title}>
      <div className="card resale">
        <div className="resale-head">
          <div className="resale-value" aria-label={r.estimateLabel(euros(view.estimate))}>
            ≈ {euros(view.estimate)}
          </div>
          <div className="resale-range">{r.range(euros(view.low), euros(view.high))}</div>
        </div>

        <div
          className="resale-gauge"
          role="img"
          aria-label={r.gaugeLabel(euros(view.estimate), euros(Math.round(view.price)))}
          style={
            {
              "--low": share(view.low),
              "--high": share(view.high),
              "--value": share(view.estimate),
            } as CSSProperties
          }
        >
          <span className="resale-band" />
          <span className="resale-fill" />
          <span className="resale-mark" />
        </div>
        <div className="resale-scale" aria-hidden="true">
          <span>0 €</span>
          <span>{euros(Math.round(view.price))}</span>
        </div>

        <dl className="resale-why">
          <div>
            <dt>{r.price}</dt>
            <dd>
              {editing ? (
                priceForm
              ) : (
                <>
                  <span>
                    {euros(Math.round(view.price))}
                    <span className="resale-source">
                      {view.priceSource === "catalog" ? r.priceCatalog : r.priceUser}
                    </span>
                  </span>
                  <button
                    type="button"
                    className="link-button"
                    onClick={() => {
                      setDraft(String(view.price).replace(".", t.locale === "fr-FR" ? "," : "."));
                      setEditing(true);
                    }}
                  >
                    {r.edit}
                  </button>
                </>
              )}
            </dd>
          </div>
          <div>
            <dt>{r.age}</dt>
            <dd>{r.ageKeep(view.ageKeep, r.days(view.ageDays))}</dd>
          </div>
          <div>
            <dt>{r.battery}</dt>
            <dd>
              {view.health !== null
                ? r.batteryKeep(view.healthKeep, view.health)
                : r.batteryUnknown}
            </dd>
          </div>
        </dl>
        {error && <p className="resale-error">{error}</p>}

        <ReportMaker device={device} view={view} now={now} />
      </div>
      <p className="known-note">{r.note}</p>
    </Section>
  );
}

/** Bouton « Créer le rapport d'état », puis l'aperçu et ses deux actions. */
function ReportMaker(props: { device: KnownDevice; view: ResaleView; now: Date }) {
  const { device, view, now } = props;
  const t = useT();
  const r = useLifeT().resale;
  const canvas = useRef<HTMLCanvasElement>(null);
  const [open, setOpen] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const [extra, setExtra] = useState<{ health?: HealthView; journal: JournalEntry[] } | null>(null);

  useEffect(() => {
    if (!open) return;
    Promise.all([getHealth().catch(() => ({})), getJournal().catch(() => ({}))]).then(
      ([health, journal]) =>
        setExtra({
          health: (health as Record<string, HealthView>)[device.id],
          journal: (journal as Record<string, JournalEntry[]>)[device.id] ?? [],
        }),
    );
  }, [open, device.id]);

  useEffect(() => {
    if (!open || !extra || !canvas.current) return;
    const c = r.card;
    const date = new Intl.DateTimeFormat(t.locale, {
      day: "numeric",
      month: "long",
      year: "numeric",
    });
    const h = extra.health;
    const firmware = currentFirmware(extra.journal);
    const rows: [string, string][] = [
      [c.age, r.days(view.ageDays)],
      [c.health, view.health !== null ? t.percent(view.health) : c.unknown],
      [
        c.runtime,
        h?.latestHours != null && h.bestHours != null
          ? c.runtimeValue(t.history.hours(h.latestHours), t.history.hours(h.bestHours))
          : c.unknown,
      ],
    ];
    if (firmware) rows.push([c.firmware, firmware]);
    drawReport(canvas.current, {
      heading: c.heading,
      device: device.name,
      rows,
      valueLabel: c.value,
      value: r.euros(view.estimate),
      range: r.range(r.euros(view.low), r.euros(view.high)),
      health: view.health,
      footer: c.footer(date.format(now)),
    });
  }, [open, extra, view, device.name, now, t, r]);

  const copy = async () => {
    try {
      const blob = await toPng(canvas.current!);
      await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
      setStatus(r.copied);
    } catch {
      setStatus(r.failed);
    }
  };
  const save = async () => {
    try {
      const blob = await toPng(canvas.current!);
      const iso = now.toISOString().slice(0, 10);
      const path = await saveResaleReport(
        device.name,
        iso,
        new Uint8Array(await blob.arrayBuffer()),
      );
      setStatus(r.saved(path));
    } catch {
      setStatus(r.failed);
    }
  };

  if (!open) {
    return (
      <div className="resale-report">
        <button type="button" className="button" onClick={() => setOpen(true)}>
          {r.report}
        </button>
        <span className="setting-description">{r.reportHint}</span>
      </div>
    );
  }

  return (
    <div className="resale-preview">
      <canvas ref={canvas} className="resale-canvas" aria-label={r.card.heading} />
      <div className="resale-actions">
        <button type="button" className="button accent" onClick={copy}>
          {r.copy}
        </button>
        <button type="button" className="button" onClick={save}>
          {r.saveFile}
        </button>
        <button
          type="button"
          className="button"
          onClick={() => {
            setOpen(false);
            setStatus(null);
          }}
        >
          {r.close}
        </button>
      </div>
      {status && (
        <p className="resale-status" role="status">
          {status}
        </p>
      )}
    </div>
  );
}
