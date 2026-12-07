// Tests du comparateur d'autonomie : node --test scripts/
import assert from "node:assert/strict";
import { test } from "node:test";
import { aggregate, measurementOf, modelKey, parseReport, quantile, section } from "./autonomy.mjs";

/** Corps d'issue tel que GitHub le rend pour le formulaire autonomy-report.yml. */
function body({ device = "Razer Naga V3 Pro", hours = "48.0", extra = "" } = {}) {
  return [
    "### Device",
    "",
    device,
    "",
    "### Report from BatteryStack",
    "",
    "```text",
    "batterystack-autonomy: 1",
    "model: Razer Naga V3 Pro",
    "kind: mouse",
    "source: razer",
    `hours_per_charge: ${hours}`,
    "months: 3",
    "used_hours: 120.0",
    "health: 96",
    extra,
    "```",
    "",
    "### How do you use it? (optional)",
    "",
    "_No response_",
    "",
    "### BatteryStack version",
    "",
    "0.4.0",
  ].join("\n");
}

function issue(overrides = {}) {
  return {
    number: 1,
    state: "open",
    state_reason: null,
    labels: [{ name: "autonomy" }, { name: "from app" }],
    user: { login: "alice" },
    created_at: "2026-12-07T10:00:00Z",
    body: body(),
    ...overrides,
  };
}

test("la clé de modèle ignore casse, accents et ponctuation", () => {
  assert.equal(modelKey("Razer  Naga-V3 Pro"), "razer naga v3 pro");
  assert.equal(modelKey("Écouteurs Sony WF-1000XM5"), "ecouteurs sony wf 1000xm5");
  assert.equal(modelKey(" !! "), "");
});

test("lit une section du formulaire", () => {
  assert.equal(section(body(), "Device"), "Razer Naga V3 Pro");
  assert.equal(section(body(), "How do you use it? (optional)"), null);
  assert.equal(section(body(), "Absent"), null);
});

test("lit le bloc et garde les clés inconnues à part", () => {
  const r = parseReport(body({ extra: "firmware: 1.2.3" }));
  assert.equal(r.model, "Razer Naga V3 Pro");
  assert.equal(r.kind, "mouse");
  assert.equal(r.hours, 48);
  assert.equal(r.months, 3);
  assert.equal(r.health, 96);
  assert.deepEqual(r.extra, { firmware: "1.2.3" });
});

test("refuse les mesures invraisemblables ou d'une autre version", () => {
  assert.equal(parseReport(body({ hours: "0.1" })), null);
  assert.equal(parseReport(body({ hours: "9000" })), null);
  assert.equal(parseReport(body({ hours: "abc" })), null);
  assert.equal(parseReport(body().replace("batterystack-autonomy: 1", "batterystack-autonomy: 2")), null);
  assert.equal(parseReport("rien à voir"), null);
  assert.equal(parseReport(body().replace("kind: mouse", "kind: toaster")), null);
});

test("la modération écarte une issue", () => {
  assert.ok(measurementOf(issue()));
  assert.equal(measurementOf(issue({ labels: [{ name: "autonomy" }, { name: "invalid" }] })), null);
  assert.equal(measurementOf(issue({ state: "closed", state_reason: "not_planned" })), null);
  assert.ok(measurementOf(issue({ state: "closed", state_reason: "completed" })));
  assert.equal(measurementOf(issue({ labels: [{ name: "from app" }] })), null);
  assert.equal(measurementOf(issue({ pull_request: {} })), null);
});

test("le nom corrigé dans le formulaire l'emporte", () => {
  const m = measurementOf(issue({ body: body({ device: "Razer Naga V3 Pro Wireless" }) }));
  assert.equal(m.name, "Razer Naga V3 Pro Wireless");
  assert.equal(m.key, "razer naga v3 pro wireless");
});

test("quantiles interpolés", () => {
  assert.equal(quantile([10], 0.5), 10);
  assert.equal(quantile([10, 20], 0.5), 15);
  assert.equal(quantile([10, 20, 30, 40, 50], 0.25), 20);
  assert.equal(quantile([], 0.5), null);
});

test("une mesure par compte et par modèle, la plus récente", () => {
  const list = [
    issue({ user: { login: "alice" }, created_at: "2026-10-01T00:00:00Z", body: body({ hours: "30" }) }),
    issue({ user: { login: "Alice" }, created_at: "2026-12-01T00:00:00Z", body: body({ hours: "40" }) }),
    issue({ user: { login: "bob" }, body: body({ hours: "50", device: "razer naga v3 pro" }) }),
    issue({ user: { login: "carol" }, body: body({ hours: "60" }) }),
  ]
    .map(measurementOf)
    .filter(Boolean);
  const data = aggregate(list, new Date("2026-12-07T12:00:00Z"));
  assert.equal(data.version, 1);
  assert.equal(data.contributors, 3);
  assert.equal(data.models.length, 1);
  const [naga] = data.models;
  assert.equal(naga.reports, 3);
  assert.equal(naga.median, 50);
  assert.equal(naga.p25, 45);
  assert.equal(naga.p75, 55);
  assert.equal(naga.min, 40);
  assert.equal(naga.max, 60);
  assert.equal(naga.health, 96);
  assert.equal(naga.name, "Razer Naga V3 Pro");
  assert.equal(naga.kind, "mouse");
});

test("les modèles les plus mesurés d'abord", () => {
  const list = [
    issue({ user: { login: "a" }, body: body({ device: "Zeta Mouse" }) }),
    issue({ user: { login: "b" }, body: body({ device: "Alpha Mouse" }) }),
    issue({ user: { login: "c" }, body: body({ device: "Zeta Mouse" }) }),
  ]
    .map(measurementOf)
    .filter(Boolean);
  assert.deepEqual(
    aggregate(list).models.map((m) => [m.name, m.reports]),
    [
      ["Zeta Mouse", 2],
      ["Alpha Mouse", 1],
    ],
  );
});
