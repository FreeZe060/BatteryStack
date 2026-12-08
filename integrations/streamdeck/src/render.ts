// Dessin d'une touche : pictogramme de l'appareil, grand pourcentage,
// jauge colorée en bas, éclair pendant la charge. Sortie : une image SVG
// en `data:` URL, que Stream Deck affiche telle quelle (`setImage`).
//
// Pur et sans dépendance : testé avec `node --test` (voir render.test.ts).

export type Kind = "headset" | "mouse" | "keyboard" | "controller" | "other";

/** Un appareil tel que l'API locale le renvoie (champs utilisés ici). */
export type ApiDevice = {
	key: string;
	id: string;
	name: string;
	kind: Kind;
	percent: number;
	charging: boolean | null;
	threshold: number;
	low: boolean;
	minutesLeft: number | null;
	minutesToFull: number | null;
};

/** Ce qu'une touche doit montrer. */
export type KeyView =
	| { state: "device"; device: ApiDevice; showName: boolean }
	/** L'appareil choisi est éteint ou débranché. */
	| { state: "away"; name: string | null; kind: Kind }
	/** BatteryStack ne répond pas : appli fermée ou API coupée. */
	| { state: "offline" };

const SIZE = 144;

// Couleurs des niveaux : celles du thème sombre de BatteryStack (styles.css),
// les touches étant toujours sombres.
const COLORS = {
	good: "#6ccb5f",
	warning: "#f2c94c",
	critical: "#ff7b88",
	text: "#ffffff",
	dim: "#9a9a9a",
	track: "rgba(255,255,255,0.14)",
	background: "#1c1c1c",
};

/**
 * Pictogrammes au trait, sur une grille 24 × 24 : les mêmes que ceux du tray
 * et des réglages (src/components/Pictogram.tsx, src-tauri/src/icon.rs).
 * `F` marque une forme pleine.
 */
const F = ' fill="currentColor" stroke="none"';
const SHAPES: Record<Kind, string> = {
	mouse: '<rect x="6" y="2.5" width="12" height="19" rx="6"/><path d="M12 2.5v6"/>',
	headset:
		'<path d="M3 17v-4.5a9 9 0 0 1 18 0V17"/>' +
		`<rect x="2.5" y="13" width="5" height="8" rx="1.5"${F}/>` +
		`<rect x="16.5" y="13" width="5" height="8" rx="1.5"${F}/>`,
	controller:
		'<rect x="2" y="6" width="20" height="13" rx="6"/><path d="M7.5 10.5v4M5.5 12.5h4"/>' +
		`<circle cx="15.5" cy="11.5" r="1.25"${F}/><circle cx="18" cy="14" r="1.25"${F}/>`,
	keyboard:
		'<rect x="2" y="5" width="20" height="14" rx="2"/>' +
		[6.5, 10, 14, 17.5].map((x) => `<circle cx="${x}" cy="9.5" r="1"${F}/>`).join("") +
		'<path d="M8.5 14.5h7"/>',
	other: '<rect x="2" y="6" width="18" height="12" rx="2"/><path d="M22 10v4"/>',
};

/** Niveau de batterie, mêmes règles que les réglages (batteryLevel). */
export function level(percent: number, threshold: number): keyof typeof COLORS {
	if (percent <= threshold) return "critical";
	if (percent <= 50) return "warning";
	return "good";
}

/** Échappe un texte pour l'insérer dans du SVG. */
export function escapeXml(text: string): string {
	return text.replace(/[<>&"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

/** Coupe un nom trop long pour la touche, avec une ellipse. */
export function shorten(name: string, max = 14): string {
	const clean = name.trim();
	return clean.length <= max ? clean : `${clean.slice(0, max - 1).trimEnd()}…`;
}

function pictogram(kind: Kind, color: string, x: number, y: number, size: number): string {
	const scale = size / 24;
	return (
		`<g transform="translate(${x} ${y}) scale(${scale})" color="${color}" fill="none" ` +
		`stroke="${color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">` +
		`${SHAPES[kind] ?? SHAPES.other}</g>`
	);
}

/** Éclair de charge, comme celui du tray et du widget. */
function bolt(x: number, y: number): string {
	return `<path transform="translate(${x} ${y})" d="M9 0 0 13h7l-2 11 10-14H8l1-10z" fill="${COLORS.good}"/>`;
}

function frame(body: string): string {
	return (
		`<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">` +
		`<rect width="${SIZE}" height="${SIZE}" fill="${COLORS.background}"/>${body}</svg>`
	);
}

const FONT = `font-family="Segoe UI Variable Display, Segoe UI, sans-serif"`;

/** Le SVG complet de la touche. */
export function renderSvg(view: KeyView): string {
	if (view.state === "offline") {
		// Prise débranchée : BatteryStack fermé ou API locale coupée.
		return frame(
			`<g fill="none" stroke="${COLORS.dim}" stroke-width="6" stroke-linecap="round" stroke-linejoin="round">` +
				`<path d="M58 40v18M86 40v18"/><path d="M48 58h48v14a24 24 0 0 1-48 0z"/><path d="M72 96v14"/>` +
				`</g><path d="M40 112 104 36" stroke="${COLORS.critical}" stroke-width="6" stroke-linecap="round"/>`,
		);
	}
	if (view.state === "away") {
		const name = view.name
			? `<text x="72" y="30" ${FONT} font-size="17" fill="${COLORS.dim}" text-anchor="middle">${escapeXml(shorten(view.name))}</text>`
			: "";
		return frame(
			name +
				pictogram(view.kind, COLORS.dim, 48, view.name ? 44 : 34, 48) +
				`<text x="72" y="${view.name ? 126 : 120}" ${FONT} font-size="34" font-weight="600" fill="${COLORS.dim}" text-anchor="middle">–</text>`,
		);
	}
	const { device, showName } = view;
	const charging = device.charging === true;
	const percent = Math.max(0, Math.min(100, Math.round(device.percent)));
	const tone = charging ? "good" : level(percent, device.threshold);
	const valueColor = tone === "critical" ? COLORS.critical : COLORS.text;
	const top = showName ? 26 : 12;
	const parts: string[] = [];
	if (showName) {
		parts.push(
			`<text x="72" y="22" ${FONT} font-size="17" fill="${COLORS.dim}" text-anchor="middle">${escapeXml(shorten(device.name))}</text>`,
		);
	}
	parts.push(pictogram(device.kind, COLORS.text, 52, top + 4, 40));
	// Chiffres alignés à droite sur une colonne fixe, puis « % » ou, pendant
	// la charge, l'éclair à sa place : pas besoin de mesurer le texte, et
	// l'ensemble reste centré quelle que soit la police de Windows.
	const label = `${percent}`;
	const column = label.length === 3 ? 96 : 90;
	const baseline = top + 92;
	parts.push(
		`<text x="${column}" y="${baseline}" ${FONT} font-size="${label.length === 3 ? 42 : 46}" font-weight="600" ` +
			`fill="${valueColor}" text-anchor="end">${label}</text>`,
	);
	parts.push(
		charging
			? bolt(column + 4, baseline - 26)
			: `<text x="${column + 3}" y="${baseline}" ${FONT} font-size="22" fill="${COLORS.dim}">%</text>`,
	);
	// Jauge : piste discrète et remplissage coloré selon le niveau.
	const gaugeY = SIZE - 18;
	const fill = Math.max(6, (percent / 100) * 112);
	parts.push(
		`<rect x="16" y="${gaugeY}" width="112" height="8" rx="4" fill="${COLORS.track}"/>`,
		`<rect x="16" y="${gaugeY}" width="${fill.toFixed(1)}" height="8" rx="4" fill="${COLORS[tone]}"/>`,
	);
	return frame(parts.join(""));
}

/** Image prête pour `setImage`. */
export function renderKey(view: KeyView): string {
	return `data:image/svg+xml;charset=utf8,${encodeURIComponent(renderSvg(view))}`;
}

/**
 * L'appareil à montrer : celui choisi (par sa clé), ou le plus bas
 * (hors appareils en charge s'il y en a d'autres) avec « lowest ».
 */
export function pickDevice(devices: ApiDevice[], choice: string): ApiDevice | null {
	if (choice && choice !== "lowest") return devices.find((d) => d.key === choice) ?? null;
	return (
		[...devices].sort(
			(a, b) => Number(a.charging === true) - Number(b.charging === true) || a.percent - b.percent,
		)[0] ?? null
	);
}
