// Génère les images PNG du plugin (icônes de la liste d'actions, de la
// catégorie, image par défaut de la touche, icône du plugin) avec le
// Chromium de Playwright : `npm run icons`. Les PNG produits sont versionnés,
// ce script ne sert qu'à les refaire après un changement de dessin.
import { chromium } from "playwright";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.join(here, "..", "fr.freeze060.batterystack.sdPlugin", "imgs");
const appIcon = readFileSync(path.join(here, "..", "..", "..", "app-icon.png")).toString("base64");

// Pile au trait avec un éclair : blanc sur transparent, comme le demandent
// les consignes d'Elgato pour les icônes de la liste d'actions.
const glyph = (size) => `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 24 24"
  fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
  <rect x="2" y="7" width="17" height="10" rx="2"/><path d="M22 10.5v3"/>
  <path d="m11.5 8.8-2.6 3.6h3.2l-2.6 3.6" /></svg>`;

// Image par défaut d'une touche, avant la première lecture.
const key = (size) => `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 144 144">
  <rect width="144" height="144" fill="#1c1c1c"/>
  <g transform="translate(42 34) scale(2.5)" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
  <rect x="2" y="7" width="17" height="10" rx="2"/><path d="M22 10.5v3"/></g>
  <rect x="16" y="118" width="112" height="8" rx="4" fill="rgba(255,255,255,0.14)"/>
  <rect x="16" y="118" width="74" height="8" rx="4" fill="#6ccb5f"/></svg>`;

const plugin = (size) => `<img src="data:image/png;base64,${appIcon}" width="${size}" height="${size}">`;

const jobs = [
	["actions/battery/icon", 20, glyph],
	["plugin/category-icon", 28, glyph],
	["actions/battery/key", 72, key],
	["plugin/marketplace", 256, plugin],
];

const browser = await chromium.launch();
for (const [name, size, draw] of jobs) {
	for (const scale of [1, 2]) {
		const page = await browser.newPage({ viewport: { width: size, height: size }, deviceScaleFactor: scale });
		await page.setContent(`<body style="margin:0;background:transparent">${draw(size)}</body>`);
		const file = path.join(root, `${name}${scale === 2 ? "@2x" : ""}.png`);
		await page.screenshot({ path: file, omitBackground: true });
		await page.close();
	}
}
await browser.close();
