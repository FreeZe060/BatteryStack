// Exemples prêts à copier pour brancher d'autres outils sur l'API locale
// (voir src-tauri/src/local_api/). Ils sont générés avec les vrais appareils
// de l'utilisateur : la clé de chaque appareil, son nom, l'adresse et le jeton.
import type { Device } from "./api";

export type Tool = "rainmeter" | "homeAssistant" | "streamDeck" | "script";

export const TOOLS: Tool[] = ["rainmeter", "homeAssistant", "streamDeck", "script"];

/**
 * Clé courte d'un appareil pour les adresses : FNV-1a 32 bits de son
 * identifiant, comme `device_key` dans src-tauri/src/local_api/http.rs.
 */
export function deviceKey(id: string): string {
  let hash = 0x811c9dc5;
  for (const byte of new TextEncoder().encode(id)) {
    hash ^= byte;
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16).padStart(8, "0");
}

export type SnippetInput = {
  /** Adresse utilisée par l'outil : locale, ou celle du réseau pour Home Assistant. */
  url: string;
  /** Jeton à joindre quand l'API écoute le réseau local, sinon null. */
  token: string | null;
  devices: Device[];
  fr: boolean;
};

/** Nom d'appareil sans caractère qui casserait un fichier .ini ou YAML. */
const clean = (name: string) => name.replace(/["\r\n]/g, "").trim() || "Device";

/** Identifiant de section Rainmeter ou d'entité : lettres et chiffres seulement. */
const slug = (name: string) =>
  name
    .normalize("NFD")
    .replace(/[^A-Za-z0-9]+/g, "")
    .slice(0, 24) || "Device";

/** Au plus 4 appareils dans les exemples : au-delà, on recopie le modèle. */
const pick = (devices: Device[]) => devices.slice(0, 4);

/**
 * Skin Rainmeter : une ligne et une jauge par appareil. Chaque mesure lit
 * le pourcentage en texte brut (`/percent`), le plus simple pour WebParser.
 */
function rainmeter({ url, token, devices, fr }: SnippetInput): string {
  const query = token ? `?token=${token}` : "";
  const list = pick(devices);
  const rows = list.length
    ? list.map((d) => ({ name: clean(d.name), path: `devices/${deviceKey(d.id)}` }))
    : [{ name: fr ? "Plus bas" : "Lowest", path: "lowest" }];
  const height = 12 + rows.length * 34;
  const blocks = rows.map((row, i) => {
    const id = `${slug(row.name)}${i}`;
    const y = 10 + i * 34;
    return `[Measure${id}]
Measure=WebParser
URL=${url}/api/v1/${row.path}/percent${query}
RegExp=(\\d+)
StringIndex=1
UpdateRate=60
MinValue=0
MaxValue=100

[Meter${id}Text]
Meter=String
X=12
Y=${y}
W=196
FontFace=Segoe UI Variable Text
FontSize=10
FontColor=255,255,255,230
AntiAlias=1
Text="${row.name}"
InlineSetting=Weight | 600

[Meter${id}Value]
Meter=String
MeasureName=Measure${id}
X=208
Y=${y}
StringAlign=Right
FontFace=Segoe UI Variable Display
FontSize=10
FontColor=255,255,255,230
AntiAlias=1
Text="%1 %"

[Meter${id}Bar]
Meter=Bar
MeasureName=Measure${id}
X=12
Y=${y + 20}
W=196
H=4
BarOrientation=Horizontal
BarColor=96,205,255,255
SolidColor=255,255,255,40`;
  });
  return `; Documents\\Rainmeter\\Skins\\BatteryStack\\BatteryStack.ini
[Rainmeter]
Update=1000
BackgroundMode=2
SolidColor=32,32,32,200
W=220
H=${height}

[Metadata]
Name=BatteryStack
Information=${fr ? "Batteries lues par l'API locale de BatteryStack" : "Batteries read from the BatteryStack local API"}

${blocks.join("\n\n")}
`;
}

/**
 * Home Assistant : un capteur REST par appareil, avec la classe « battery »
 * pour avoir l'icône et l'historique. Un appareil éteint répond 404 : son
 * capteur passe « indisponible » tout seul.
 */
function homeAssistant({ url, token, devices, fr }: SnippetInput): string {
  const list = pick(devices);
  const auth = token ? `\n    headers:\n      Authorization: "Bearer ${token}"` : "";
  const sensors = list.length
    ? list.map((d) => ({ name: clean(d.name), path: `devices/${deviceKey(d.id)}`, id: deviceKey(d.id) }))
    : [{ name: "BatteryStack", path: "lowest", id: "lowest" }];
  const blocks = sensors.map(
    (s) => `  - resource: ${url}/api/v1/${s.path}${auth}
    scan_interval: 60
    sensor:
      - name: "${s.name}"
        unique_id: batterystack_${s.id}
        device_class: battery
        unit_of_measurement: "%"
        value_template: "{{ value_json.percent }}"
        json_attributes:
          - charging
          - low
          - minutesLeft
          - minutesToFull`,
  );
  return `# configuration.yaml${fr ? " (puis redémarre Home Assistant)" : " (then restart Home Assistant)"}
rest:
${blocks.join("\n")}
`;
}

/**
 * Stream Deck : le plugin BatteryStack (integrations/streamdeck) d'abord,
 * puis les adresses en texte brut pour un autre plugin.
 */
function streamDeck({ url, token, devices, fr }: SnippetInput): string {
  const query = token ? `?token=${token}` : "";
  const lines = pick(devices).map(
    (d) => `${clean(d.name)}\n  ${url}/api/v1/devices/${deviceKey(d.id)}/percent${query}`,
  );
  return `${fr ? "# Plugin BatteryStack pour Stream Deck" : "# BatteryStack plugin for Stream Deck"}
#   ${fr ? "1. Télécharge fr.freeze060.batterystack.streamDeckPlugin" : "1. Download fr.freeze060.batterystack.streamDeckPlugin"}
#      https://github.com/FreeZe060/BatteryStack/releases/latest
#   ${fr ? "2. Double-clique dessus, puis glisse BatteryStack > Batterie sur une touche" : "2. Double-click it, then drag BatteryStack > Battery onto a key"}
#   ${fr ? "3. Choisis l'appareil dans les réglages de la touche" : "3. Pick the device in the key settings"}

${fr ? "# Autre plugin : adresses en texte brut (le pourcentage seul, ex. 82)" : "# Another plugin: plain text addresses (just the percentage, e.g. 82)"}
${fr ? "Le plus bas de tous" : "Lowest of all"}
  ${url}/api/v1/lowest/percent${query}
${lines.length ? "\n" + lines.join("\n\n") + "\n" : ""}`;
}

/** PowerShell, déjà installé sur Windows : un tableau des batteries. */
function script({ url, token, fr }: SnippetInput): string {
  const headers = token ? ` -Headers @{ Authorization = "Bearer ${token}" }` : "";
  return `# PowerShell
(Invoke-RestMethod ${url}/api/v1/devices${headers}).devices |
  Format-Table name, percent, charging, minutesLeft

# ${fr ? "Le plus bas, pour une alerte maison" : "The lowest one, for your own alert"}
$low = Invoke-RestMethod ${url}/api/v1/lowest${headers}
if ($low.low) { Write-Host "$($low.name): $($low.percent) %" }
`;
}

export function snippet(tool: Tool, input: SnippetInput): string {
  switch (tool) {
    case "rainmeter":
      return rainmeter(input);
    case "homeAssistant":
      return homeAssistant(input);
    case "streamDeck":
      return streamDeck(input);
    case "script":
      return script(input);
  }
}
