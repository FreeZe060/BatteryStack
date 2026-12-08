// Records et badges (voir src-tauri/src/records.rs).
//
// En haut, l'étagère des badges : chacun porte une petite pile à trois
// cellules (bronze, argent, or) qui se remplit palier après palier, la
// cellule en cours remplie à hauteur de la progression. Un badge pas encore
// débloqué reste au trait, en pointillés. En dessous, une ligne par
// appareil : sa plus longue charge, sa série sans tomber à 0 % et son
// utilisation totale.
import type { CSSProperties, ReactNode } from "react";
import type { Badge, BadgeId, DeviceKind, DeviceRecords } from "../api";
import { type Messages, useT } from "../i18n";
import { Pictogram } from "./Pictogram";

const METALS = ["bronze", "silver", "gold"] as const;

/** Emblèmes au trait, sur la même grille de 24 unités que les pictogrammes. */
const EMBLEMS: Record<BadgeId, ReactNode> = {
  // Calendrier coché : des jours d'affilée.
  streak: (
    <>
      <rect x="3.5" y="5" width="17" height="15.5" rx="3" />
      <path d="M3.5 10h17M8 3v4M16 3v4" />
      <path d="m8.5 15 2.5 2.5 4.5-4.5" />
    </>
  ),
  // Drapeau d'arrivée : une charge qui va loin.
  marathon: (
    <>
      <path d="M5 21V4" />
      <path d="M5 4.5c4-2 7 2 13 0v9c-6 2-9-2-13 0" />
    </>
  ),
  // Horloge : des heures cumulées.
  faithful: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 7.5V12l3 2" />
    </>
  ),
  // Feuille : une recharge douce pour la batterie.
  zen: (
    <>
      <path d="M5 19c0-8 5-13 14-14 0 9-5 14-13 14" />
      <path d="M5 19c3-4 6-7 9-9" />
    </>
  ),
  // Éclair : rechargé juste à temps.
  closeCall: <path d="M13 2.5 5.5 13.5h6l-1 8 8-11.5h-6z" />,
};

type Named = { id: string; name: string; kind: DeviceKind };

/** Part (0 à 1) de chaque cellule : pleine si le palier est atteint, sinon la progression. */
export function cellFills(badge: Badge): number[] {
  return badge.tiers.map((goal, i) => {
    if (i < badge.tier) return 1;
    if (i > badge.tier) return 0;
    const from = i === 0 ? 0 : badge.tiers[i - 1];
    return Math.max(0, Math.min(1, (badge.value - from) / (goal - from)));
  });
}

export function Records(props: {
  badges: Badge[];
  records: DeviceRecords[];
  /** Appareils connus (connectés ou non), pour les noms et pictogrammes. */
  devices: Named[];
}) {
  const t = useT();
  const rows = props.records
    .map((r) => ({ r, device: props.devices.find((d) => d.id === r.id) }))
    .filter((x): x is { r: DeviceRecords; device: Named } => x.device !== undefined);
  const unlocked = props.badges.filter((b) => b.tier > 0).length;
  const nameOf = (id: string | null) => props.devices.find((d) => d.id === id)?.name ?? null;

  return (
    <div className="card records">
      <div className="badge-shelf-head">
        <span className="setting-title">{t.records.shelfLabel}</span>
        <span className="badge-count">{t.records.unlocked(unlocked, props.badges.length)}</span>
      </div>
      <ul className="badge-shelf">
        {props.badges.map((badge, i) => (
          <BadgeTile key={badge.id} badge={badge} index={i} holder={nameOf(badge.holder)} />
        ))}
      </ul>

      {rows.length === 0 ? (
        <p className="setting-description records-empty">{t.records.empty}</p>
      ) : (
        <ul className="records-devices">
          {rows.map(({ r, device }) => (
            <RecordRow key={r.id} device={device} r={r} />
          ))}
        </ul>
      )}
    </div>
  );
}

function tierName(t: Messages, badge: Badge) {
  if (badge.tier === 0) return t.records.locked;
  if (badge.tiers.length === 1) return t.records.done;
  return t.records.tiers[badge.tier - 1];
}

function BadgeTile(props: { badge: Badge; index: number; holder: string | null }) {
  const { badge } = props;
  const t = useT();
  const text = t.records.badges[badge.id];
  const metal = badge.tier === 0 ? "locked" : METALS[badge.tiers.length === 1 ? 2 : badge.tier - 1];
  const maxed = badge.tier === badge.tiers.length;
  const next = maxed ? t.records.maxed : t.records.next(text.goal(badge.tiers[badge.tier]));
  const value = text.value(badge.value);
  const tier = tierName(t, badge);

  return (
    <li
      className={`badge ${metal}`}
      style={{ "--i": props.index } as CSSProperties}
      title={[text.hint, props.holder && t.records.by(props.holder), next].filter(Boolean).join("\n")}
      aria-label={t.records.progressLabel(text.title, tier, value)}
    >
      <div className="badge-top">
        <span className="badge-emblem" aria-hidden="true">
          <svg viewBox="0 0 24 24" className="pictogram">
            {EMBLEMS[badge.id]}
          </svg>
        </span>
        <span className="badge-tier">{tier}</span>
      </div>
      <div className="badge-title">{text.title}</div>
      <div className="badge-value">{value}</div>
      <div className="badge-cells" aria-hidden="true">
        {cellFills(badge).map((fill, i) => (
          <span
            key={i}
            className={`badge-cell ${METALS[badge.tiers.length === 1 ? 2 : i]}`}
            style={{ "--fill": fill, "--c": i } as CSSProperties}
          />
        ))}
        <span className="badge-nub" />
      </div>
      <div className="badge-next">{next}</div>
    </li>
  );
}

function RecordRow(props: { device: Named; r: DeviceRecords }) {
  const { device, r } = props;
  const t = useT();
  const dateFormat = new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "short" });
  const date = (unix: number | null) => (unix === null ? "" : dateFormat.format(new Date(unix * 1000)).replace(/ /g, "\u00a0"));
  const streakIsBest = r.bestStreakDays - r.streakDays < 1 / 24;

  const longestSub = r.longestDaysLive
    ? null
    : [r.longestHours !== null ? t.records.longestUse(t.week.hours(r.longestHours)) : null, t.records.on(date(r.longestDaysAt)).replace(" ", "\u00a0")]
        .filter(Boolean)
        .join(", ");

  return (
    <li className="records-device">
      <div className="records-head">
        <div className="device-tile">
          <Pictogram kind={device.kind} />
        </div>
        <div className="device-text">
          <div className="device-name" title={device.name}>
            {device.name}
          </div>
          <div className="device-meta">{t.records.tracked(r.trackedDays, r.charges)}</div>
        </div>
      </div>
      <dl className="records-facts">
        <div className={r.longestDays === null ? "pending" : ""}>
          <dt>{t.records.longest}</dt>
          <dd>
            <strong>{r.longestDays === null ? t.records.noRecord : t.week.days(r.longestDays)}</strong>
            {r.longestDaysLive && (
              <span className="record-live" title={t.records.liveTitle}>
                {t.records.live}
              </span>
            )}
            {longestSub && <span className="record-sub">{longestSub}</span>}
          </dd>
        </div>
        <div>
          <dt>{t.records.streak}</dt>
          <dd>
            <strong>{t.records.days(r.streakDays)}</strong>
            <span className="record-sub">
              {streakIsBest
                ? t.records.isBest
                : t.records.bestStreak(t.records.days(r.bestStreakDays))}
              {r.flats > 0 && `, ${t.records.flats(r.flats)}`}
            </span>
          </dd>
        </div>
        <div>
          <dt>{t.records.used}</dt>
          <dd>
            <strong>{t.week.hours(r.usedHours)}</strong>
            <span className="record-sub">{t.records.zen(r.zenCharges)}</span>
          </dd>
        </div>
      </dl>
    </li>
  );
}
