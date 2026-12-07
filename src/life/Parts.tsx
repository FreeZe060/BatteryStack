// Batterie de rechange, dans la fiche de l'appareil (voir src-tauri/src/parts.rs).
//
// Un verdict d'abord (remplaçable ou non), avec un rappel si la batterie
// est usée, puis la référence, le type et la difficulté quand on les
// connaît, et les liens : guide, pièce, recherche iFixit.
import { useEffect, useState } from "react";
import type { KnownDevice } from "../api";
import { getHealth } from "../api";
import { Section } from "../components/controls";
import { type PartsView, getParts, openPartLink } from "./api";
import { useLifeT } from "./messages";

/** Usure à partir de laquelle on met la rechange en avant. */
const WORN_BELOW = 80;

const VERDICT_GLYPH: Record<PartsView["replace"], string> = {
  removable: "M4 5h6v8H4zM7 3.5V5M11.5 7v4", // pile
  diy: "M10.5 2.5a3 3 0 0 0-3.9 3.9L2.5 10.5l3 3 4.1-4.1a3 3 0 0 0 3.9-3.9l-2 2-2-1-1-2z", // clé
  service: "M8 2.5 13 5v3.5c0 3-2.2 4.6-5 5.5-2.8-.9-5-2.5-5-5.5V5z", // bouclier (garantie, SAV)
  unknown: "M6 6a2 2 0 1 1 3 1.7c-.6.4-1 .8-1 1.5M8 11.5v.5", // ?
};

export default function Parts(props: { device: KnownDevice }) {
  const { device } = props;
  const p = useLifeT().parts;
  const [view, setView] = useState<PartsView | null | undefined>(undefined);
  const [health, setHealth] = useState<number | null>(null);
  const [error, setError] = useState(false);

  useEffect(() => {
    getParts(device.id)
      .then(setView)
      .catch(() => setView(null));
    getHealth()
      .then((all) => setHealth(all[device.id]?.health ?? null))
      .catch(() => {});
  }, [device.id]);

  if (!view) return null;
  const open = (which: "guide" | "part" | "search") =>
    openPartLink(device.id, which)
      .then(() => setError(false))
      .catch(() => setError(true));
  const worn = health !== null && health < WORN_BELOW;

  return (
    <Section title={p.title}>
      <div className={`card parts ${view.replace}${worn ? " worn" : ""}`}>
        {worn && <p className="parts-worn">{p.worn(health!)}</p>}
        <div className="parts-verdict">
          <span className="parts-badge" aria-hidden="true">
            <svg viewBox="0 0 16 16" width="16" height="16" focusable="false">
              <path d={VERDICT_GLYPH[view.replace]} />
            </svg>
          </span>
          <div>
            <div className="parts-title">{p.verdict[view.replace]}</div>
            {!view.knownModel && <div className="parts-generic">{p.generic}</div>}
          </div>
        </div>

        {view.knownModel && (view.reference || view.spec || view.effort) && (
          <dl className="parts-facts">
            <div>
              <dt>{p.reference}</dt>
              <dd className={view.reference ? "parts-ref" : "parts-muted"}>
                {view.reference ?? p.unknownRef}
              </dd>
            </div>
            {view.spec && (
              <div>
                <dt>{p.spec}</dt>
                <dd>{view.spec}</dd>
              </div>
            )}
            {view.effort && (
              <div>
                <dt>{p.effort}</dt>
                <dd>{view.effort}</dd>
              </div>
            )}
          </dl>
        )}

        <p className="parts-note">{view.note}</p>

        <div className="parts-actions">
          {view.hasGuide && (
            <button type="button" className="button accent" onClick={() => open("guide")}>
              {p.guide}
            </button>
          )}
          {view.hasPart && (
            <button type="button" className="button" onClick={() => open("part")}>
              {p.part}
            </button>
          )}
          <button
            type="button"
            className={view.hasGuide ? "button" : "button accent"}
            onClick={() => open("search")}
          >
            {p.search}
          </button>
        </div>
        {error && <p className="parts-error">{p.failed}</p>}
      </div>
    </Section>
  );
}
