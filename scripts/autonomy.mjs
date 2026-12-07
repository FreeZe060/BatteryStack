// Comparateur d'autonomie : synthèse des mesures partagées par les utilisateurs.
//
// Les mesures arrivent comme issues GitHub étiquetées `autonomy`, ouvertes
// par le bouton « Partager ma mesure » de l'appli (voir
// src-tauri/src/compare.rs et .github/ISSUE_TEMPLATE/autonomy-report.yml).
// Ce script les relit toutes, garde une mesure par compte GitHub et par
// modèle (la plus récente), et écrit la synthèse par modèle dans un JSON
// publié sur GitHub Pages avec le site (workflow « Site », pages.yml).
//
//   GITHUB_TOKEN=… GITHUB_REPOSITORY=FreeZe060/BatteryStack \
//     node scripts/autonomy.mjs site/data/autonomy.json
//
// Modération : une issue étiquetée `invalid`, `spam` ou `duplicate`, ou
// fermée comme « not planned », ne compte plus. Le prochain passage du
// workflow (événement sur l'issue ou passage quotidien) met le site à jour.
//
// Format v1 du JSON publié : on ajoute des champs, on n'en retire ni n'en
// renomme jamais (l'appli et la page du site les lisent).
//
// Tout est pur et testé (scripts/autonomy.test.mjs) sauf `fetchIssues` et `main`.
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { firmwareReport } from "./firmware.mjs";

export const FORMAT = 1;
export const LABEL = "autonomy";
const EXCLUDED_LABELS = new Set(["invalid", "spam", "duplicate"]);
const KINDS = new Set(["headset", "mouse", "keyboard", "controller", "other"]);
/** Bornes de bon sens : en dehors, la mesure est fausse ou trafiquée. */
const MIN_HOURS = 0.5;
const MAX_HOURS = 2000;
const MIN_USED_HOURS = 5;
const MAX_NAME = 64;

/**
 * Clé d'un modèle : minuscules, sans accents, lettres et chiffres séparés
 * par une espace. « Razer Naga V3 Pro » et « razer  naga-v3 pro » se
 * rejoignent. Même règle que `modelKey` dans src/autonomy.ts.
 */
export function modelKey(name) {
  return name
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

/** Le texte d'une section « ### Titre » d'une issue créée par formulaire. */
export function section(body, title) {
  const lines = body.replace(/\r\n/g, "\n").split("\n");
  const start = lines.findIndex((l) => l.trim().toLowerCase() === `### ${title}`.toLowerCase());
  if (start < 0) return null;
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((l) => l.startsWith("### "));
  const text = (end < 0 ? rest : rest.slice(0, end)).join("\n").trim();
  return text === "" || text === "_No response_" ? null : text;
}

/**
 * Lit le bloc « batterystack-autonomy » d'une issue. Les clés inconnues sont
 * gardées dans `extra` sans faire échouer la lecture : on peut en ajouter
 * dans l'appli sans changer de version.
 * Renvoie `null` si le bloc manque, est d'une autre version ou est invraisemblable.
 */
export function parseReport(body) {
  if (typeof body !== "string") return null;
  const fields = {};
  for (const raw of body.replace(/\r\n/g, "\n").split("\n")) {
    const m = raw.trim().match(/^([a-z_-]+):\s*(.*)$/);
    if (m && !(m[1] in fields)) fields[m[1]] = m[2].trim();
  }
  if (Number(fields["batterystack-autonomy"]) !== FORMAT) return null;
  const hours = Number(fields.hours_per_charge);
  const months = Number(fields.months);
  const usedHours = Number(fields.used_hours);
  const health = fields.health === undefined ? null : Number(fields.health);
  const kind = fields.kind ?? "other";
  const model = (fields.model ?? "").slice(0, MAX_NAME).trim();
  if (!model || !KINDS.has(kind)) return null;
  if (!Number.isFinite(hours) || hours < MIN_HOURS || hours > MAX_HOURS) return null;
  if (!Number.isInteger(months) || months < 1 || months > 3) return null;
  if (!Number.isFinite(usedHours) || usedHours < MIN_USED_HOURS) return null;
  if (health !== null && (!Number.isInteger(health) || health < 0 || health > 100)) return null;
  const known = new Set([
    "model",
    "kind",
    "source",
    "hours_per_charge",
    "months",
    "used_hours",
    "health",
  ]);
  const extra = Object.fromEntries(
    Object.entries(fields).filter(([k]) => !known.has(k) && k !== "batterystack-autonomy"),
  );
  return { model, kind, source: fields.source ?? "", hours, months, usedHours, health, extra };
}

/** Une issue de l'API GitHub → une mesure, ou `null` si elle ne compte pas. */
export function measurementOf(issue) {
  if (issue.pull_request) return null;
  const labels = (issue.labels ?? []).map((l) => (typeof l === "string" ? l : l.name));
  if (!labels.includes(LABEL)) return null;
  if (labels.some((l) => EXCLUDED_LABELS.has(l))) return null;
  if (issue.state === "closed" && issue.state_reason === "not_planned") return null;
  const report = parseReport(issue.body ?? "");
  if (!report) return null;
  // Le nom du formulaire, corrigé par l'utilisateur, passe avant celui de l'appli.
  const device = (section(issue.body, "Device") ?? report.model).split("\n")[0].slice(0, MAX_NAME).trim();
  const key = modelKey(device);
  if (!key) return null;
  return {
    ...report,
    name: device,
    key,
    user: issue.user?.login ?? "",
    createdAt: issue.created_at ?? "",
  };
}

/** Quantile avec interpolation linéaire, sur une liste triée. */
export function quantile(sorted, q) {
  if (sorted.length === 0) return null;
  const pos = (sorted.length - 1) * q;
  const lo = Math.floor(pos);
  const hi = Math.ceil(pos);
  return sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo);
}

const round1 = (x) => (x === null ? null : Math.round(x * 10) / 10);

/** La valeur la plus fréquente ; à égalité, la plus récente (dernière de la liste). */
function mostCommon(values) {
  const counts = new Map();
  for (const v of values) counts.set(v, (counts.get(v) ?? 0) + 1);
  let best = values[values.length - 1];
  for (const v of values) if (counts.get(v) > counts.get(best)) best = v;
  return best;
}

/**
 * Les mesures valides → la synthèse publiée. Une mesure par compte et par
 * modèle : un utilisateur qui partage chaque mois ne pèse pas plus qu'un autre.
 */
export function aggregate(measurements, now = new Date()) {
  const latest = new Map();
  for (const m of measurements) {
    const id = `${m.user.toLowerCase()}|${m.key}`;
    const previous = latest.get(id);
    if (!previous || m.createdAt > previous.createdAt) latest.set(id, m);
  }
  const groups = new Map();
  for (const m of [...latest.values()].sort((a, b) => a.createdAt.localeCompare(b.createdAt))) {
    if (!groups.has(m.key)) groups.set(m.key, []);
    groups.get(m.key).push(m);
  }
  const models = [...groups.entries()].map(([key, list]) => {
    const hours = list.map((m) => m.hours).sort((a, b) => a - b);
    const health = list
      .map((m) => m.health)
      .filter((h) => h !== null)
      .sort((a, b) => a - b);
    return {
      key,
      name: mostCommon(list.map((m) => m.name)),
      kind: mostCommon(list.map((m) => m.kind)),
      reports: list.length,
      median: round1(quantile(hours, 0.5)),
      p25: round1(quantile(hours, 0.25)),
      p75: round1(quantile(hours, 0.75)),
      min: round1(hours[0]),
      max: round1(hours[hours.length - 1]),
      health: health.length ? Math.round(quantile(health, 0.5)) : null,
      usedHours: Math.round(list.reduce((sum, m) => sum + m.usedHours, 0)),
    };
  });
  models.sort((a, b) => b.reports - a.reports || a.name.localeCompare(b.name));
  return {
    version: FORMAT,
    updated: now.toISOString(),
    contributors: new Set([...latest.values()].map((m) => m.user.toLowerCase())).size,
    models,
  };
}

/** Toutes les issues étiquetées `autonomy`, ouvertes ou fermées. */
export async function fetchIssues(repo, token) {
  const issues = [];
  for (let page = 1; page < 100; page++) {
    const url = `https://api.github.com/repos/${repo}/issues?labels=${LABEL}&state=all&per_page=100&page=${page}`;
    const response = await fetch(url, {
      headers: {
        Accept: "application/vnd.github+json",
        "User-Agent": "batterystack-autonomy",
        ...(token ? { Authorization: `Bearer ${token}` } : {}),
      },
    });
    if (!response.ok) throw new Error(`GitHub ${response.status} sur ${url}`);
    const batch = await response.json();
    issues.push(...batch);
    if (batch.length < 100) break;
  }
  return issues;
}

async function main() {
  const out = process.argv[2] ?? "site/data/autonomy.json";
  const repo = process.env.GITHUB_REPOSITORY ?? "FreeZe060/BatteryStack";
  const issues = await fetchIssues(repo, process.env.GITHUB_TOKEN);
  const measurements = issues.map(measurementOf).filter(Boolean);
  const data = aggregate(measurements);
  await mkdir(dirname(out), { recursive: true });
  await writeFile(out, `${JSON.stringify(data)}\n`);
  console.log(
    `${issues.length} issues, ${measurements.length} mesures valides, ${data.models.length} modèles → ${out}`,
  );
  // Alertes collectives de firmware (scripts/firmware.mjs), à côté.
  const firmwareOut = join(dirname(out), "firmware.json");
  const firmware = firmwareReport(measurements);
  await writeFile(firmwareOut, `${JSON.stringify(firmware)}\n`);
  console.log(`${firmware.alerts.length} alertes de firmware → ${firmwareOut}`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  main().catch((error) => {
    // Échec franc : le workflow s'arrête et le site publié reste l'ancien.
    console.error(error);
    process.exit(1);
  });
}
