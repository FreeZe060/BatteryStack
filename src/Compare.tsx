// Écran « Comparer » : l'autonomie réelle mesurée par les utilisateurs de
// BatteryStack, modèle par modèle (base participative).
//
// - « Tes appareils » : ton autonomie posée sur la plage des autres
//   utilisateurs du même modèle, et le bouton qui partage ta mesure.
// - « Trouver un appareil » : tous les modèles mesurés, les plus endurants
//   d'abord, avec recherche et filtre par type. Chaque barre montre où se
//   situe la moitié des utilisateurs (p25 à p75) et la médiane.
//
// Les données viennent de scripts/autonomy.mjs (publiées sur le site) ;
// le partage passe par src-tauri/src/compare.rs. Voir aussi src/autonomy.ts.
import "./Compare.css";
import { type CSSProperties, useEffect, useMemo, useState } from "react";
import { type DeviceKind, type HealthView, type KnownDevice, shareAutonomy } from "./api";
import {
  type Loaded,
  type ModelStats,
  FEW_REPORTS,
  along,
  loadAutonomy,
  modelKey,
  myHours,
  rank,
  rememberShared,
  scaleTop,
  sharedOn,
} from "./autonomy";
import { BackIcon } from "./screens/icons";
import FirmwareAlertsSection, { useFirmwareAlerts } from "./FirmwareAlerts";
import { Pictogram } from "./components/Pictogram";
import { Section } from "./components/controls";
import { useT } from "./i18n";

/** Modèles montrés avant « Voir plus ». */
const PAGE = 12;
const KIND_ORDER: DeviceKind[] = ["headset", "mouse", "controller", "keyboard", "other"];

function SearchIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <circle cx="7" cy="7" r="4.5" />
      <path d="m10.5 10.5 3 3" />
    </svg>
  );
}

/** Flèche « sort de l'appli » : le partage ouvre le navigateur. */
function ExternalIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M11.5 9.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3" />
    </svg>
  );
}

/** Trois barres qui montent : pictogramme de l'état vide et de l'erreur. */
function BarsIcon() {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false">
      <path d="M5 20v-6M12 20V9M19 20V4" />
    </svg>
  );
}

type Mine = { device: KnownDevice; hours: number | null; stats: ModelStats | undefined };

export default function Compare(props: {
  known: KnownDevice[];
  health: Record<string, HealthView>;
  onBack: () => void;
}) {
  const t = useT();
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [failed, setFailed] = useState(false);
  const [loading, setLoading] = useState(true);
  const [kind, setKind] = useState<DeviceKind | "all">("all");
  const [query, setQuery] = useState("");
  const [shown, setShown] = useState(PAGE);
  const [shared, setShared] = useState(sharedOn);
  const [notice, setNotice] = useState<{ id: string; text: string; error?: boolean } | null>(null);

  const firmware = useFirmwareAlerts();

  const load = (force: boolean) => {
    setLoading(true);
    setFailed(false);
    loadAutonomy(force)
      .then(setLoaded)
      .catch(() => setFailed(true))
      .finally(() => setLoading(false));
  };
  useEffect(() => load(false), []);

  const models = loaded?.data.models ?? [];
  const byKey = useMemo(() => new Map(models.map((m) => [m.key, m])), [models]);

  // Tes appareils : ceux qui ont un registre de santé, connectés d'abord.
  const mine: Mine[] = props.known
    .filter((d) => props.health[d.id]?.months.length)
    .sort((a, b) => Number(b.connected) - Number(a.connected))
    .map((device) => ({
      device,
      hours: myHours(props.health[device.id]),
      stats: byKey.get(modelKey(device.name)),
    }));
  const myKeys = new Set(mine.map((m) => modelKey(m.device.name)));

  const kinds = KIND_ORDER.filter((k) => models.some((m) => m.kind === k));
  const ranked = rank(models, kind, query);
  // Une échelle par type : un casque à 260 h écraserait les barres des souris.
  const topOf = (k: DeviceKind) => scaleTop(models.filter((m) => m.kind === k));

  const dateFormat = new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "short" });
  const formatDate = (iso: string | number) => dateFormat.format(new Date(iso));

  const share = async (id: string) => {
    try {
      await shareAutonomy(id);
      rememberShared(id);
      setShared(sharedOn());
      setNotice({ id, text: t.compare.shareOpened });
    } catch (e) {
      setNotice({ id, text: `${t.compare.shareFailed} ${String(e)}`, error: true });
    }
  };

  const subtitle = loading && !loaded
    ? t.compare.loadingSubtitle
    : t.compare.subtitle(loaded?.data.contributors ?? 0, models.length);

  return (
    <main className="app page-enter compare">
      <header className="header page-header">
        <button
          type="button"
          className="back-button"
          onClick={props.onBack}
          aria-label={t.compare.back}
          title={t.compare.back}
        >
          <BackIcon />
        </button>
        <div className="page-title">
          <h1>{t.compare.title}</h1>
          <p className="subtitle" aria-live="polite">
            {subtitle}
          </p>
        </div>
      </header>

      <FirmwareAlertsSection data={firmware} />

      <Section title={t.compare.mineTitle}>
        {mine.length === 0 ? (
          <p className="known-empty">{t.compare.mineEmpty}</p>
        ) : (
          <ul className="compare-mine">
            {mine.map((m, i) => (
              <MineCard
                key={m.device.id}
                mine={m}
                index={i}
                ready={!loading || !!loaded}
                sharedAt={shared[m.device.id]}
                notice={notice?.id === m.device.id ? notice : null}
                formatDate={formatDate}
                onShare={() => share(m.device.id)}
              />
            ))}
          </ul>
        )}
        <p className="known-note">{t.compare.shareHint}</p>
      </Section>

      <Section title={t.compare.findTitle}>
        {failed ? (
          <div className="card empty compare-state" role="alert">
            <div className="device-tile">
              <BarsIcon />
            </div>
            <div>
              <div className="setting-title">{t.compare.errorTitle}</div>
              <p className="setting-description">{t.compare.errorBody}</p>
              <button type="button" className="button compare-retry" onClick={() => load(true)}>
                {t.compare.retry}
              </button>
            </div>
          </div>
        ) : !loaded ? (
          <ul className="card compare-list" aria-busy="true">
            {[0, 1, 2, 3].map((i) => (
              <li key={i} className="compare-row skeleton" style={{ "--i": i } as CSSProperties}>
                <span className="compare-rank" />
                <span className="device-tile" />
                <span className="skeleton-lines">
                  <span />
                  <span />
                </span>
              </li>
            ))}
          </ul>
        ) : models.length === 0 ? (
          <div className="card empty compare-state">
            <div className="device-tile accent">
              <BarsIcon />
            </div>
            <div>
              <div className="setting-title">{t.compare.emptyTitle}</div>
              <p className="setting-description">{t.compare.emptyBody}</p>
            </div>
          </div>
        ) : (
          <>
            <div className="compare-tools">
              <label className="search-field">
                <SearchIcon />
                <input
                  type="search"
                  value={query}
                  placeholder={t.compare.searchPlaceholder}
                  aria-label={t.compare.searchLabel}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setShown(PAGE);
                  }}
                />
              </label>
              {kinds.length > 1 && (
                <div className="chips" role="radiogroup" aria-label={t.compare.findTitle}>
                  {(["all", ...kinds] as const).map((k) => {
                    const count =
                      k === "all" ? models.length : models.filter((m) => m.kind === k).length;
                    return (
                      <button
                        key={k}
                        type="button"
                        role="radio"
                        aria-checked={kind === k}
                        className={`chip${kind === k ? " on" : ""}`}
                        onClick={() => {
                          setKind(k);
                          setShown(PAGE);
                        }}
                      >
                        {k === "all" ? t.compare.all : t.compare.kindsPlural[k]}
                        <span className="chip-count">{count}</span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            {ranked.length === 0 ? (
              <p className="known-empty">{t.compare.noMatch(query.trim())}</p>
            ) : (
              <ol className="card compare-list">
                {ranked.slice(0, shown).map((m, i) => (
                  <ModelRow
                    key={m.key}
                    model={m}
                    rank={i + 1}
                    top={topOf(m.kind)}
                    yours={myKeys.has(m.key)}
                  />
                ))}
              </ol>
            )}
            {ranked.length > shown && (
              <button
                type="button"
                className="button compare-more"
                onClick={() => setShown(shown + PAGE)}
              >
                {t.compare.showMore(Math.min(PAGE, ranked.length - shown))}
              </button>
            )}
          </>
        )}
        {loaded && (
          <p className="known-note">
            {loaded.offline
              ? t.compare.offline(formatDate(loaded.data.updated))
              : loaded.data.updated && t.compare.updated(formatDate(loaded.data.updated))}
            {" · "}
            {t.compare.note}
          </p>
        )}
      </Section>
    </main>
  );
}

/** Ta carte : ton autonomie sur la plage des autres utilisateurs du modèle. */
function MineCard(props: {
  mine: Mine;
  index: number;
  ready: boolean;
  sharedAt: number | undefined;
  notice: { text: string; error?: boolean } | null;
  formatDate: (d: number) => string;
  onShare: () => void;
}) {
  const { device, hours, stats } = props.mine;
  const t = useT();
  const [opening, setOpening] = useState(false);
  const top = stats ? scaleTop([stats], [hours]) : hours ? scaleTop([], [hours]) : 1;

  const share = async () => {
    setOpening(true);
    await props.onShare();
    setOpening(false);
  };

  return (
    <li className="compare-card" style={{ "--i": props.index } as CSSProperties}>
      <div className="device-head">
        <div className="device-tile">
          <Pictogram kind={device.kind} />
        </div>
        <div className="device-text">
          <div className="device-name" title={device.name}>
            {device.name}
          </div>
          <div className="device-meta">
            {hours === null
              ? t.compare.measuring
              : stats
                ? t.compare.medianOf(t.compare.hours(stats.median), stats.reports)
                : props.ready
                  ? t.compare.notInBase
                  : t.compare.yourHours(t.compare.hours(hours))}
          </div>
        </div>
        {hours !== null && (
          <div className="compare-value">
            <span className="value-badge">{t.compare.hours(hours)}</span>
            <span className="compare-unit">{t.compare.perCharge}</span>
          </div>
        )}
      </div>

      {hours !== null && (
        <Spectrum
          stats={stats}
          you={hours}
          top={top}
          label={
            stats
              ? t.compare.rangeLabel(
                  stats.name,
                  t.compare.hours(stats.median),
                  t.compare.hours(stats.p25),
                  t.compare.hours(stats.p75),
                  stats.reports,
                )
              : t.compare.yourHours(t.compare.hours(hours))
          }
        />
      )}

      <div className="compare-actions">
        <button
          type="button"
          className={`button${props.sharedAt || hours === null ? "" : " accent"}`}
          onClick={share}
          disabled={hours === null || opening}
        >
          <ExternalIcon />
          {props.sharedAt ? t.compare.shareAgain : t.compare.share}
        </button>
        <span
          className={`compare-status${props.notice?.error ? " error" : ""}`}
          role="status"
        >
          {props.notice?.text ??
            (props.sharedAt ? t.compare.shared(props.formatDate(props.sharedAt)) : "")}
        </span>
      </div>
    </li>
  );
}

/**
 * La plage d'un modèle sur une échelle en heures : moustache min-max, bande
 * p25-p75 (la moitié des utilisateurs), trait de la médiane et, sur tes
 * cartes, ton repère « toi ».
 */
function Spectrum(props: {
  stats?: ModelStats;
  you?: number;
  top: number;
  label: string;
  /** Graduations sous la barre (cartes de tes appareils seulement). */
  scale?: boolean;
}) {
  const { stats, you, top } = props;
  const t = useT();
  const pos = (h: number) => `${along(h, top)}%`;
  return (
    <div className="spectrum" role="img" aria-label={props.label}>
      <div className="spectrum-track">
        {stats && (
          <>
            <span
              className="spectrum-whisker"
              style={{ "--from": pos(stats.min), "--to": pos(stats.max) } as CSSProperties}
            />
            <span
              className="spectrum-band"
              title={t.compare.rangeTitle(t.compare.hours(stats.p25), t.compare.hours(stats.p75))}
              style={{ "--from": pos(stats.p25), "--to": pos(stats.p75) } as CSSProperties}
            />
            <span className="spectrum-median" style={{ "--at": pos(stats.median) } as CSSProperties} />
          </>
        )}
        {you !== undefined && (
          <span className="spectrum-you" style={{ "--at": pos(you) } as CSSProperties}>
            <span className="spectrum-you-label">{t.compare.you}</span>
          </span>
        )}
      </div>
      {props.scale !== false && (
        <div className="spectrum-scale" aria-hidden="true">
          <span>0</span>
          <span>{t.compare.hours(top / 2)}</span>
          <span>{t.compare.hours(top)}</span>
        </div>
      )}
    </div>
  );
}

/** Une ligne du classement. */
function ModelRow(props: { model: ModelStats; rank: number; top: number; yours: boolean }) {
  const { model, top } = props;
  const t = useT();
  const few = model.reports < FEW_REPORTS;
  const meta = [t.compare.reports(model.reports)];
  if (model.health !== null) meta.push(t.compare.health(model.health));
  return (
    <li
      className={`compare-row${few ? " few" : ""}${props.yours ? " yours" : ""}`}
      style={{ "--i": Math.min(props.rank - 1, 8) } as CSSProperties}
    >
      <span className="compare-rank" aria-hidden="true">
        {props.rank}
      </span>
      <div className="device-tile">
        <Pictogram kind={model.kind} />
      </div>
      <div className="compare-body">
        <div className="compare-line">
          <span className="device-name" title={model.name}>
            {model.name}
          </span>
          <span className="compare-median">{t.compare.hours(model.median)}</span>
        </div>
        <div className="compare-line meta">
          <span>
            {meta.join(" · ")}
            {props.yours && <span className="tag yours">{t.compare.yours}</span>}
            {few && <span className="tag">{t.compare.few}</span>}
          </span>
          <span>{t.compare.perCharge}</span>
        </div>
        <Spectrum
          stats={model}
          top={top}
          scale={false}
          label={t.compare.rangeLabel(
            model.name,
            t.compare.hours(model.median),
            t.compare.hours(model.p25),
            t.compare.hours(model.p75),
            model.reports,
          )}
        />
      </div>
    </li>
  );
}
