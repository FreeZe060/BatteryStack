// Tests des alertes collectives de firmware : node --test scripts/
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  compareVersions,
  firmwareOf,
  firmwareReport,
  normalizeVersion,
} from "./firmware.mjs";

/** Une mesure telle que la rend `measurementOf` (scripts/autonomy.mjs). */
function m(
  user,
  firmware,
  hours,
  { key = "razer naga v3 pro", day = 1, used = "20.0" } = {},
) {
  return {
    key,
    name: "Razer Naga V3 Pro",
    user,
    createdAt: `2026-12-${String(day).padStart(2, "0")}T10:00:00Z`,
    extra: {
      firmware,
      firmware_hours: String(hours),
      firmware_used_hours: used,
    },
  };
}

test("les versions se lisent sans « v » et refusent le texte libre", () => {
  assert.equal(normalizeVersion("v1.04"), "1.04");
  assert.equal(normalizeVersion(" 1.23 "), "1.23");
  assert.equal(normalizeVersion("V2.0.1-B"), "2.0.1-b");
  assert.equal(normalizeVersion("latest"), null);
  assert.equal(normalizeVersion(""), null);
  assert.equal(normalizeVersion(undefined), null);
  assert.equal(normalizeVersion("1".repeat(30)), null);
});

test("les versions se comparent morceau par morceau", () => {
  assert.ok(compareVersions("1.10", "1.9") > 0);
  assert.ok(compareVersions("1.04", "1.05") < 0);
  assert.ok(compareVersions("2.0.1", "2.0") > 0);
  assert.equal(compareVersions("1.2", "1.2"), 0);
  const sorted = ["1.10", "1.2", "1.9", "0.99"].sort(compareVersions);
  assert.deepEqual(sorted, ["0.99", "1.2", "1.9", "1.10"]);
});

test("une mesure sans firmware ou invraisemblable est ignorée", () => {
  assert.equal(firmwareOf({ extra: {} }), null);
  assert.equal(firmwareOf(m("a", "1.04", 0.1)), null);
  assert.equal(firmwareOf(m("a", "1.04", 40, { used: "2" })), null);
  assert.deepEqual(firmwareOf(m("a", "v1.04", 40)), {
    version: "1.04",
    hours: 40,
    usedHours: 20,
  });
});

test("une chute nette après une version lève une alerte", () => {
  const data = firmwareReport(
    [
      m("a", "1.04", 50),
      m("b", "1.04", 46),
      m("c", "1.04", 52),
      m("d", "1.05", 34),
      m("e", "1.05", 36),
      m("f", "1.05", 30),
    ],
    new Date("2026-12-07T00:00:00Z"),
  );
  assert.equal(data.version, 1);
  assert.equal(data.alerts.length, 1);
  const alert = data.alerts[0];
  assert.equal(alert.firmware, "1.05");
  assert.equal(alert.before, "1.04");
  assert.equal(alert.median, 34);
  assert.equal(alert.beforeMedian, 50);
  assert.equal(alert.drop, 32);
  assert.equal(alert.severity, "high");
  assert.equal(alert.reports, 3);
  assert.equal(alert.pairs, 0);
  assert.deepEqual(
    data.models[0].versions.map((v) => [v.version, v.reports]),
    [
      ["1.04", 3],
      ["1.05", 3],
    ],
  );
});

test("pas d'alerte avec trop peu de mesures d'un côté", () => {
  const data = firmwareReport([
    m("a", "1.04", 50),
    m("b", "1.04", 46),
    m("c", "1.04", 52),
    m("d", "1.05", 20),
    m("e", "1.05", 22),
  ]);
  assert.equal(data.alerts.length, 0);
});

test("pas d'alerte pour une petite baisse", () => {
  const data = firmwareReport([
    m("a", "1.04", 50),
    m("b", "1.04", 48),
    m("c", "1.04", 52),
    m("d", "1.05", 46),
    m("e", "1.05", 45),
    m("f", "1.05", 47),
  ]);
  assert.equal(data.alerts.length, 0);
});

test("les utilisateurs mesurés avant et après peuvent démentir la chute", () => {
  // Les nouveaux venus sur 1.05 ont de petites autonomies, mais ceux qui
  // ont mesuré avant et après leur mise à jour n'ont rien perdu.
  const data = firmwareReport([
    m("a", "1.04", 50, { day: 1 }),
    m("b", "1.04", 48, { day: 1 }),
    m("c", "1.04", 52, { day: 1 }),
    m("a", "1.05", 50, { day: 5 }),
    m("b", "1.05", 49, { day: 5 }),
    m("x", "1.05", 20, { day: 5 }),
    m("y", "1.05", 22, { day: 5 }),
    m("z", "1.05", 21, { day: 5 }),
  ]);
  assert.equal(data.alerts.length, 0);
});

test("les paires confirment la chute et sont comptées", () => {
  const data = firmwareReport([
    m("a", "1.04", 50, { day: 1 }),
    m("b", "1.04", 48, { day: 1 }),
    m("c", "1.04", 52, { day: 1 }),
    m("a", "1.05", 35, { day: 5 }),
    m("b", "1.05", 33, { day: 5 }),
    m("d", "1.05", 36, { day: 5 }),
  ]);
  assert.equal(data.alerts.length, 1);
  assert.equal(data.alerts[0].pairs, 2);
  assert.equal(data.alerts[0].pairedDrop, 31);
  assert.equal(data.alerts[0].severity, "high");
});

test("un utilisateur compte une fois par version, sa dernière mesure", () => {
  const data = firmwareReport([
    m("a", "1.04", 10, { day: 1 }),
    m("a", "1.04", 50, { day: 3 }),
    m("A", "1.04", 50, { day: 4 }),
  ]);
  assert.equal(data.models[0].versions[0].reports, 1);
  assert.equal(data.models[0].versions[0].median, 50);
});

test("chaque modèle est jugé à part", () => {
  const other = { key: "hyperx cloud alpha wireless" };
  const data = firmwareReport([
    m("a", "1.04", 50),
    m("b", "1.04", 48),
    m("c", "1.04", 52),
    m("d", "1.05", 30, other),
    m("e", "1.05", 30, other),
    m("f", "1.05", 30, other),
  ]);
  assert.equal(data.alerts.length, 0);
  assert.equal(data.models.length, 2);
});
