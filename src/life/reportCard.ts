// Image du rapport d'état (valeur de revente), dessinée sur un canvas.
//
// 1200 × 675 px : le format des aperçus de liens et des photos d'annonce.
// Tout est dessiné ici, sans dépendance : un fond sombre, le nom de
// l'appareil, les mesures en colonne à gauche, et l'estimation à droite,
// comme une étiquette de prix.

export type ReportData = {
  heading: string;
  device: string;
  /** Lignes de mesures : libellé, valeur. */
  rows: [string, string][];
  valueLabel: string;
  value: string;
  range: string;
  /** Santé en % pour l'anneau, null si non mesurée. */
  health: number | null;
  footer: string;
};

const W = 1200;
const H = 675;
const FONT = '"Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif';

function ellipsize(ctx: CanvasRenderingContext2D, text: string, max: number) {
  if (ctx.measureText(text).width <= max) return text;
  let t = text;
  while (t.length > 1 && ctx.measureText(`${t}…`).width > max) t = t.slice(0, -1);
  return `${t}…`;
}

/** Couleur de l'anneau selon la santé, comme les niveaux de batterie. */
function healthColor(health: number | null) {
  if (health === null) return "#8a9bb0";
  if (health >= 85) return "#4cc24c";
  if (health >= 75) return "#f0a830";
  return "#ef5a4b";
}

export function drawReport(canvas: HTMLCanvasElement, data: ReportData) {
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext("2d")!;

  // Fond : bleu nuit, avec une lueur dans le coin de l'étiquette.
  const bg = ctx.createLinearGradient(0, 0, W, H);
  bg.addColorStop(0, "#0d1622");
  bg.addColorStop(1, "#122a40");
  ctx.fillStyle = bg;
  ctx.fillRect(0, 0, W, H);
  const glow = ctx.createRadialGradient(930, 300, 20, 930, 300, 420);
  glow.addColorStop(0, "rgba(76, 160, 255, 0.28)");
  glow.addColorStop(1, "rgba(76, 160, 255, 0)");
  ctx.fillStyle = glow;
  ctx.fillRect(0, 0, W, H);

  // En-tête.
  ctx.fillStyle = "#7fb6ff";
  ctx.font = `600 26px ${FONT}`;
  ctx.textBaseline = "alphabetic";
  ctx.fillText(`BatteryStack  ·  ${data.heading}`, 72, 96);
  ctx.fillStyle = "#ffffff";
  ctx.font = `700 60px ${FONT}`;
  ctx.fillText(ellipsize(ctx, data.device, W - 144), 72, 170);

  // Mesures, à gauche.
  let y = 250;
  for (const [label, value] of data.rows) {
    ctx.fillStyle = "#8ea3ba";
    ctx.font = `400 24px ${FONT}`;
    ctx.fillText(label, 72, y);
    ctx.fillStyle = "#f2f6fa";
    ctx.font = `600 32px ${FONT}`;
    ctx.fillText(ellipsize(ctx, value, 560), 72, y + 40);
    y += 84;
  }

  // Étiquette de prix, à droite : anneau de santé autour de l'estimation.
  const cx = 930;
  const cy = 310;
  const r = 150;
  ctx.lineCap = "round";
  ctx.lineWidth = 16;
  ctx.strokeStyle = "rgba(255, 255, 255, 0.1)";
  ctx.beginPath();
  ctx.arc(cx, cy, r, 0, Math.PI * 2);
  ctx.stroke();
  if (data.health !== null) {
    ctx.strokeStyle = healthColor(data.health);
    ctx.beginPath();
    const start = -Math.PI / 2;
    ctx.arc(cx, cy, r, start, start + (Math.PI * 2 * Math.min(100, data.health)) / 100);
    ctx.stroke();
  }
  ctx.textAlign = "center";
  ctx.fillStyle = "#8ea3ba";
  ctx.font = `400 24px ${FONT}`;
  ctx.fillText(data.valueLabel, cx, cy - 40);
  ctx.fillStyle = "#ffffff";
  ctx.font = `700 76px ${FONT}`;
  ctx.fillText(data.value, cx, cy + 34);
  ctx.fillStyle = "#b9c8d8";
  ctx.font = `400 22px ${FONT}`;
  ctx.fillText(ellipsize(ctx, data.range, 420), cx, cy + r + 48);
  ctx.textAlign = "left";

  // Pied : comment c'est mesuré.
  ctx.fillStyle = "rgba(255, 255, 255, 0.08)";
  ctx.fillRect(72, H - 92, W - 144, 1);
  ctx.fillStyle = "#8ea3ba";
  ctx.font = `400 20px ${FONT}`;
  ctx.fillText(ellipsize(ctx, data.footer, W - 144), 72, H - 52);
}

/** Le canvas en octets PNG. */
export function toPng(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((resolve, reject) =>
    canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error("png"))), "image/png"),
  );
}
