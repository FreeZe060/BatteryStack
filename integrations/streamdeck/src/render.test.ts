// Tests du dessin des touches : `npm test` (Node 22+, sans compilation).
import assert from "node:assert/strict";
import { test } from "node:test";
import { type ApiDevice, escapeXml, level, pickDevice, renderKey, renderSvg, shorten } from "./render.ts";

const device = (over: Partial<ApiDevice> = {}): ApiDevice => ({
	key: "84846bd1",
	id: "razer:1532:00e8",
	name: "Razer Naga V3 Pro",
	kind: "mouse",
	percent: 64,
	charging: false,
	threshold: 20,
	low: false,
	minutesLeft: null,
	minutesToFull: null,
	...over,
});

test("niveaux identiques aux réglages", () => {
	assert.equal(level(15, 20), "critical");
	assert.equal(level(20, 20), "critical");
	assert.equal(level(45, 20), "warning");
	assert.equal(level(80, 20), "good");
});

test("le plus bas passe avant ceux qui chargent", () => {
	const list = [
		device({ key: "a", percent: 40 }),
		device({ key: "b", percent: 5, charging: true }),
		device({ key: "c", percent: 12 }),
	];
	assert.equal(pickDevice(list, "lowest")?.key, "c");
	assert.equal(pickDevice(list, "")?.key, "c");
	assert.equal(pickDevice(list, "a")?.key, "a");
	assert.equal(pickDevice(list, "zz"), null);
	assert.equal(pickDevice([], "lowest"), null);
});

test("noms échappés et raccourcis", () => {
	assert.equal(escapeXml('<a & "b">'), "&#60;a &#38; &#34;b&#34;&#62;");
	assert.equal(shorten("HyperX Cloud Alpha Wireless"), "HyperX Cloud…");
	assert.equal(shorten("MX Master"), "MX Master");
});

test("une touche d'appareil montre le pourcentage et la jauge", () => {
	const svg = renderSvg({ state: "device", device: device(), showName: true });
	assert.match(svg, /^<svg /);
	assert.match(svg, />64<\/text>/);
	assert.match(svg, /Razer Naga V3…/);
	assert.match(svg, /#6ccb5f/); // jauge verte
	assert.doesNotMatch(svg, /M9 0 0 13h7/); // pas d'éclair
});

test("batterie faible en rouge, charge avec éclair", () => {
	const low = renderSvg({ state: "device", device: device({ percent: 12 }), showName: false });
	assert.match(low, /fill="#ff7b88" text-anchor="end">12</);
	const charging = renderSvg({ state: "device", device: device({ percent: 12, charging: true }), showName: false });
	assert.match(charging, /M9 0 0 13h7/);
	assert.doesNotMatch(charging, /#ff7b88/);
});

test("un nom piégé ne casse pas le SVG", () => {
	const svg = renderSvg({ state: "device", device: device({ name: '</text><script>x</script>' }), showName: true });
	assert.doesNotMatch(svg, /<script>/);
});

test("appareil éteint et BatteryStack absent", () => {
	assert.match(renderSvg({ state: "away", name: "Casque", kind: "headset" }), /Casque/);
	assert.match(renderSvg({ state: "offline" }), /#ff7b88/);
});

test("image prête pour setImage", () => {
	const url = renderKey({ state: "offline" });
	assert.ok(url.startsWith("data:image/svg+xml;charset=utf8,%3Csvg"));
});
