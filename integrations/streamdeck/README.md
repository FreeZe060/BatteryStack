# BatteryStack for Stream Deck

![Keys: mouse, low headset, charging controller, keyboard, device off, BatteryStack closed](keys.png)

A **Battery** key for Stream Deck: the battery of one wireless device (or of the lowest one) with its pictogram, a big percentage and a color gauge. Red under the device's alert threshold, lightning bolt while charging, grayed out when the device is off, crossed-out plug when BatteryStack doesn't answer. Press the key to refresh.

The plugin reads the [local API](../../docs/local-api.md) of the BatteryStack app on the same PC: nothing else to configure, no account, no internet.

## Install

1. In BatteryStack, open **Settings > Integrations** and turn on **Local API**.
2. Download `fr.freeze060.batterystack.streamDeckPlugin` from the [latest release](https://github.com/FreeZe060/BatteryStack/releases/latest) and double-click it.
3. Drag **BatteryStack > Battery** onto a key, then pick the device in the key settings (or keep **Lowest battery**).

Requires Stream Deck 7.1 or later on Windows.

### Key settings

| Setting | |
| --- | --- |
| Device | one of your devices, or the lowest battery (devices that charge come last) |
| Name | show the device name at the top of the key |
| API port | only if you changed it in BatteryStack (22880 by default) |

## Develop

```bash
cd integrations/streamdeck
npm install
npm test          # key drawing (src/render.ts), Node 22+
npm run build     # bin/plugin.js
npx streamdeck link fr.freeze060.batterystack.sdPlugin   # install in your Stream Deck app
npm run watch     # rebuild and restart the plugin on every change
npm run pack      # dist/fr.freeze060.batterystack.streamDeckPlugin
```

| File | Role |
| --- | --- |
| `src/render.ts` | key image as SVG: pictogram, percentage, gauge, bolt (pure, tested) |
| `src/api.ts` | reads `http://127.0.0.1:<port>/api/v1/devices` |
| `src/actions/battery.ts` | the Battery action: refresh every 30 s while a key is visible, device list for the settings |
| `fr.freeze060.batterystack.sdPlugin/ui/battery.html` | key settings, in English or French like the Stream Deck app |
| `scripts/icons.mjs` | regenerates the PNG icons (`npm run icons`, needs Playwright) |

The pictograms are the same as in the tray and the settings window (`src/components/Pictogram.tsx`): change them everywhere at once.

---

**En français** : une touche « Batterie » qui affiche la batterie d'un appareil (ou du plus bas) lue dans BatteryStack. Active **Réglages > Intégrations > API locale** dans BatteryStack, installe `fr.freeze060.batterystack.streamDeckPlugin` depuis la dernière Release, puis glisse **BatteryStack > Batterie** sur une touche et choisis l'appareil.
