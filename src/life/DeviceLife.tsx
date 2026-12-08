// Fiche d'un appareil : sa vie depuis qu'il est arrivé.
//
// En haut, l'appareil et son âge, avec une « ligne de vie » : une piste de
// son arrivée à aujourd'hui où chaque moment du journal est un point. En
// dessous, le journal en entier, écrit tout seul par src-tauri/src/journal.rs.
// On y arrive en cliquant un appareil dans « Tous les appareils ».
import { type CSSProperties, type ReactNode, useEffect, useState } from "react";
import type { KnownDevice } from "../api";
import { BackIcon } from "../screens/icons";
import { Pictogram } from "../components/Pictogram";
import { Section } from "../components/controls";
import { useT } from "../i18n";
import { type JournalEntry, getJournal } from "./api";
import { type LifeMessages, useLifeT } from "./messages";
import "./life.css";

const DAY = 86_400;

type Tone = "accent" | "good" | "neutral";

/** Titre, détail, ton et glyphe d'une entrée. */
function describe(
  life: LifeMessages,
  hours: (h: number) => string,
  e: JournalEntry,
): { title: string; detail: string; tone: Tone; glyph: ReactNode } {
  const j = life.journal;
  switch (e.type) {
    case "added":
      return {
        title: j.added,
        detail: j.addedDetail(e.firmware),
        tone: "accent",
        glyph: GLYPHS.added,
      };
    case "renamed":
      return {
        title: j.renamed,
        detail: j.renamedDetail(e.from, e.to),
        tone: "neutral",
        glyph: GLYPHS.renamed,
      };
    case "firmware":
      return {
        title: j.firmware,
        detail: j.firmwareDetail(e.from, e.to),
        tone: "accent",
        glyph: GLYPHS.firmware,
      };
    case "returned":
      return {
        title: j.returned,
        detail: j.returnedDetail(e.days),
        tone: "neutral",
        glyph: GLYPHS.returned,
      };
    case "batteryReplaced":
      return {
        title: j.battery,
        detail: j.batteryDetail(hours(e.beforeHours), hours(e.afterHours)),
        tone: "good",
        glyph: GLYPHS.battery,
      };
  }
}

/** Petits glyphes au trait, grille 16 × 16 comme les autres icônes. */
const GLYPHS = {
  added: <path d="M8 2.5v11M2.5 8h11" />,
  renamed: <path d="M3 13l1-3.5 6.5-6.5 2.5 2.5L6.5 12 3 13zM9 4.5 11.5 7" />,
  firmware: (
    <>
      <rect x="4" y="4" width="8" height="8" rx="1.5" />
      <path d="M6.5 2v2M9.5 2v2M6.5 12v2M9.5 12v2M2 6.5h2M2 9.5h2M12 6.5h2M12 9.5h2" />
    </>
  ),
  returned: <path d="M5.5 4 2.5 7l3 3M2.5 7H10a3.5 3.5 0 0 1 0 7H7" />,
  battery: (
    <>
      <rect x="2" y="5" width="10.5" height="6" rx="1.5" />
      <path d="M14 7v2M5 8h4.5M7.25 5.75v4.5" />
    </>
  ),
};

/** Version actuelle du firmware d'après le journal (la plus récente connue). */
export function currentFirmware(entries: JournalEntry[]): string | null {
  for (const e of entries) {
    if (e.type === "firmware") return e.to;
    if (e.type === "added" && e.firmware) return e.firmware;
  }
  return null;
}

export default function DeviceLife(props: {
  device: KnownDevice;
  now: Date;
  /** Absent avec `embedded`. */
  onBack?: () => void;
  /**
   * Monté dans l'onglet « Santé » de la fiche (src/screens/DevicePage.tsx) :
   * sans page ni en-tête, la fiche a déjà les siens.
   */
  embedded?: boolean;
  /** Sections ajoutées sous le journal (valeur de revente, pièces…). */
  children?: ReactNode;
}) {
  const { device, now } = props;
  const t = useT();
  const life = useLifeT();
  const [entries, setEntries] = useState<JournalEntry[] | null>(null);

  useEffect(() => {
    let alive = true;
    getJournal()
      .then((all) => alive && setEntries(all[device.id] ?? []))
      .catch(() => alive && setEntries([]));
    return () => {
      alive = false;
    };
  }, [device.id]);

  const nowSecs = Math.floor(now.getTime() / 1000);
  const added = entries?.find((e) => e.type === "added");
  const since = Math.min(added?.at ?? device.firstSeen, device.firstSeen);
  const ageDays = Math.max(0, Math.floor((nowSecs - since) / DAY));
  const firmware = entries ? currentFirmware(entries) : null;
  const longDate = new Intl.DateTimeFormat(t.locale, {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
  const shortDate = new Intl.DateTimeFormat(t.locale, {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
  const monthYear = new Intl.DateTimeFormat(t.locale, { month: "short", year: "numeric" });
  const span = Math.max(nowSecs - since, DAY);
  const position = (at: number) => Math.min(100, Math.max(0, ((at - since) / span) * 100));

  const body = (
    <>
      <section className={`card life-hero${device.connected ? " online" : ""}`}>
        <div className="life-id">
          <div className="life-tile">
            <Pictogram kind={device.kind} size={28} />
          </div>
          <div className="life-facts">
            <span>{life.arrived(longDate.format(new Date(since * 1000)))}</span>
            <span className={firmware ? "" : "muted"}>
              {firmware ? life.firmware(firmware) : life.firmwareUnknown}
            </span>
          </div>
        </div>

        <div className="lifeline" role="img" aria-label={life.strip(entries?.length ?? 0)}>
          <div className="lifeline-track">
            {(entries ?? []).map((e, i) => {
              const d = describe(life, t.history.hours, e);
              return (
                <span
                  key={`${e.at}-${i}`}
                  className={`lifeline-dot ${d.tone}`}
                  style={
                    {
                      "--x": `${position(e.at)}%`,
                      "--i": (entries?.length ?? 0) - i,
                    } as CSSProperties
                  }
                  title={`${d.title}, ${shortDate.format(new Date(e.at * 1000))}`}
                />
              );
            })}
            <span className="lifeline-now" aria-hidden="true" />
          </div>
          <div className="lifeline-ends" aria-hidden="true">
            <span>{monthYear.format(new Date(since * 1000))}</span>
            <span>{life.today}</span>
          </div>
        </div>
      </section>

      <Section title={life.journal.title}>
        {entries === null ? (
          <p className="known-empty">{t.loading}</p>
        ) : entries.length === 0 ? (
          <p className="known-empty">{life.journal.empty}</p>
        ) : (
          <ol className="card journal">
            {entries.map((e, i) => {
              const d = describe(life, t.history.hours, e);
              const date = new Date(e.at * 1000);
              return (
                <li key={`${e.at}-${i}`} className={`journal-entry ${d.tone}`}>
                  <span className="journal-node" aria-hidden="true">
                    <svg viewBox="0 0 16 16" width="14" height="14" focusable="false">
                      {d.glyph}
                    </svg>
                  </span>
                  <div className="journal-text">
                    <div className="journal-title">{d.title}</div>
                    <div className="journal-detail">{d.detail}</div>
                  </div>
                  <time className="journal-date" dateTime={date.toISOString()}>
                    {shortDate.format(date)}
                  </time>
                </li>
              );
            })}
          </ol>
        )}
        <p className="known-note">{life.journal.note}</p>
      </Section>

      {props.children}
    </>
  );

  if (props.embedded) return <div className="life life-embedded">{body}</div>;

  return (
    <main className="app page-enter life">
      <header className="header page-header">
        <button
          type="button"
          className="back-button"
          onClick={props.onBack}
          aria-label={life.back}
          title={life.back}
        >
          <BackIcon />
        </button>
        <div className="page-title">
          <h1 title={device.name}>{device.name}</h1>
          <p className="subtitle">{life.age(ageDays)}</p>
        </div>
      </header>

      {body}
    </main>
  );
}
