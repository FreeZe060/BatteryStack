// Alertes collectives de firmware : repérer une version de firmware après
// laquelle l'autonomie d'un modèle chute chez beaucoup d'utilisateurs.
//
// Les mesures sont les mêmes que celles du comparateur (issues étiquetées
// `autonomy`, voir scripts/autonomy.mjs). Depuis la version qui envoie les
// alertes, l'appli y ajoute trois lignes :
//
//   firmware: 1.04            (version installée au moment du partage)
//   firmware_hours: 38.2      (autonomie par charge mesurée sur cette version)
//   firmware_used_hours: 21.5 (heures d'usage derrière ce chiffre)
//
// `firmware_hours` ne mélange jamais deux versions : l'appli compte l'usage
// version par version (src-tauri/src/fw_alerts.rs). On peut donc comparer
// une version aux précédentes du même modèle.
//
// Une alerte est levée pour la version V d'un modèle quand :
// - au moins MIN_REPORTS utilisateurs ont mesuré V ;
// - au moins MIN_REPORTS utilisateurs ont mesuré une version plus ancienne ;
// - la médiane sur V est au moins DROP_ALERT plus basse que sur les
//   versions plus anciennes ;
// - et, si des utilisateurs ont mesuré les deux (avant et après leur mise à
//   jour), leur baisse médiane va dans le même sens (au moins PAIRED_DROP).
//   C'est la preuve la plus solide : même appareil, même personne.
//
// Le résultat est publié à côté de la synthèse : site/data/firmware.json.
// Format v1 : on ajoute des champs, on n'en retire ni n'en renomme jamais
// (l'appli le lit, src-tauri/src/fw_alerts.rs).
//
// Tout est pur et testé (scripts/firmware.test.mjs).

export const FORMAT = 1;
/** Utilisateurs minimum de chaque côté de la comparaison. */
export const MIN_REPORTS = 3;
/** Baisse de la médiane qui déclenche une alerte (15 %). */
export const DROP_ALERT = 0.15;
/** Baisse médiane exigée chez les utilisateurs mesurés avant et après. */
export const PAIRED_DROP = 0.1;
/** Au-delà de cette baisse, l'alerte est « forte ». */
export const DROP_HIGH = 0.3;
const MIN_HOURS = 0.5;
const MAX_HOURS = 2000;
const MIN_USED_HOURS = 5;

/**
 * Version lisible et comparable : sans « v » devant, sans espace. Refuse ce
 * qui ne ressemble pas à une version (texte libre, trop long).
 * Même règle que `normalize_version` dans src-tauri/src/fw_alerts.rs.
 */
export function normalizeVersion(raw) {
  if (typeof raw !== "string") return null;
  const v = raw.trim().replace(/^v(?=\d)/i, "");
  return /^[0-9][0-9a-z._-]{0,23}$/i.test(v) ? v.toLowerCase() : null;
}

/**
 * Compare deux versions morceau par morceau : « 1.10 » est plus récente que
 * « 1.9 », « 2.0.1 » que « 2.0 ». Négatif si a < b, positif si a > b.
 * Même règle que `compare_versions` dans src-tauri/src/fw_alerts.rs.
 */
export function compareVersions(a, b) {
  const pa = a.split(/[._-]/);
  const pb = b.split(/[._-]/);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const x = pa[i] ?? "";
    const y = pb[i] ?? "";
    if (x === y) continue;
    if (x === "") return -1;
    if (y === "") return 1;
    const nx = /^\d+$/.test(x) ? Number(x) : NaN;
    const ny = /^\d+$/.test(y) ? Number(y) : NaN;
    if (!Number.isNaN(nx) && !Number.isNaN(ny)) return nx - ny;
    return x < y ? -1 : 1;
  }
  return 0;
}

/** La partie « firmware » d'une mesure du comparateur, ou `null`. */
export function firmwareOf(measurement) {
  const extra = measurement.extra ?? {};
  const version = normalizeVersion(extra.firmware);
  const hours = Number(extra.firmware_hours);
  const used = Number(extra.firmware_used_hours);
  if (!version) return null;
  if (!Number.isFinite(hours) || hours < MIN_HOURS || hours > MAX_HOURS)
    return null;
  if (!Number.isFinite(used) || used < MIN_USED_HOURS) return null;
  return { version, hours, usedHours: used };
}

function median(values) {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = (sorted.length - 1) / 2;
  return (sorted[Math.floor(mid)] + sorted[Math.ceil(mid)]) / 2;
}

const round1 = (x) => Math.round(x * 10) / 10;

/**
 * Les mesures du comparateur (sorties de `measurementOf`) → le fichier
 * publié. Une mesure par compte, par modèle et par version (la plus récente) :
 * un utilisateur qui partage avant et après sa mise à jour compte des deux
 * côtés, et c'est justement ce qui rend la comparaison fiable.
 */
export function firmwareReport(measurements, now = new Date()) {
  const latest = new Map();
  for (const m of measurements) {
    const fw = firmwareOf(m);
    if (!fw) continue;
    const id = `${m.user.toLowerCase()}|${m.key}|${fw.version}`;
    const previous = latest.get(id);
    if (!previous || m.createdAt > previous.createdAt)
      latest.set(id, { ...m, fw });
  }

  const byModel = new Map();
  for (const m of latest.values()) {
    if (!byModel.has(m.key)) byModel.set(m.key, []);
    byModel.get(m.key).push(m);
  }

  const models = [];
  const alerts = [];
  for (const [key, list] of byModel) {
    const name = list
      .sort((a, b) => a.createdAt.localeCompare(b.createdAt))
      .at(-1).name;
    const versions = [...new Set(list.map((m) => m.fw.version))].sort(
      compareVersions,
    );
    const at = (v) => list.filter((m) => m.fw.version === v);
    models.push({
      key,
      name,
      versions: versions.map((v) => {
        const hours = at(v).map((m) => m.fw.hours);
        return {
          version: v,
          reports: hours.length,
          median: round1(median(hours)),
        };
      }),
    });

    for (const [i, version] of versions.entries()) {
      if (i === 0) continue;
      const after = at(version);
      if (after.length < MIN_REPORTS) continue;
      // Avant : pour chaque utilisateur, sa version la plus récente parmi
      // les plus anciennes (un utilisateur = une voix).
      const before = new Map();
      for (const m of list) {
        if (compareVersions(m.fw.version, version) >= 0) continue;
        const user = m.user.toLowerCase();
        const kept = before.get(user);
        if (!kept || compareVersions(m.fw.version, kept.fw.version) > 0)
          before.set(user, m);
      }
      if (before.size < MIN_REPORTS) continue;
      const medianAfter = median(after.map((m) => m.fw.hours));
      const medianBefore = median([...before.values()].map((m) => m.fw.hours));
      const drop = 1 - medianAfter / medianBefore;
      // Les utilisateurs mesurés avant et après leur mise à jour.
      const ratios = after
        .filter((m) => before.has(m.user.toLowerCase()))
        .map((m) => m.fw.hours / before.get(m.user.toLowerCase()).fw.hours);
      const pairedDrop = ratios.length ? 1 - median(ratios) : null;
      if (drop < DROP_ALERT) continue;
      if (ratios.length >= 2 && pairedDrop < PAIRED_DROP) continue;
      alerts.push({
        key,
        name,
        firmware: version,
        before: versions[i - 1],
        drop: Math.round(drop * 100),
        severity: drop >= DROP_HIGH ? "high" : "medium",
        reports: after.length,
        beforeReports: before.size,
        median: round1(medianAfter),
        beforeMedian: round1(medianBefore),
        pairs: ratios.length,
        pairedDrop: pairedDrop === null ? null : Math.round(pairedDrop * 100),
      });
    }
  }
  models.sort((a, b) => a.key.localeCompare(b.key));
  alerts.sort((a, b) => b.drop - a.drop || a.key.localeCompare(b.key));
  return { version: FORMAT, updated: now.toISOString(), alerts, models };
}
