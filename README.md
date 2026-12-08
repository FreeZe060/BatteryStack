<div align="center">

<img src="app-icon.png" width="96" alt="Voltine icon">

# Voltine

<sub>Formerly BatteryStack</sub>

**Battery monitor for wireless gaming mice, headsets, controllers and keyboards, right in the Windows 11 and Windows 10 taskbar.**

See the battery level of your Razer, Logitech, HyperX, SteelSeries, Corsair, Xbox, PlayStation and Bluetooth devices next to the clock, one tiny icon each, in the Windows 11 style.
No Synapse, G HUB, NGENUITY, SteelSeries GG or iCUE running all day, no Electron, no background browser.

[**Download for Windows**](https://github.com/FreeZe060/BatteryStack/releases/latest) ·
[Website](https://freeze060.github.io/BatteryStack/) ·
[Supported devices](#supported-devices) ·
[FAQ](#faq) ·
[Version française](README.fr.md)

![Voltine taskbar widget showing the battery of a wireless headset, mouse, controller and keyboard on Windows 11](docs/images/taskbar-widget-dark.png)

</div>

## Why

Razer Synapse, HyperX NGENUITY, Logitech G HUB, SteelSeries GG, iCUE… each brand wants its own heavy app running all day, just to tell you that your headset is about to die. Windows itself only shows Bluetooth batteries, buried in Settings.

Voltine reads the battery straight from the USB dongle or from Windows, and shows it where you look anyway: the taskbar.

## Features

- **One tray icon per device**, drawn like the native Windows 11 icons: a big line pictogram (headset, mouse, controller, keyboard) with the percentage in small, color-coded digits. Sharp at every display scale (100 %, 125 %, 150 %…), white or black depending on the taskbar theme.
- **Optional taskbar widget**: translucent pills next to the tray, like the Windows weather widget. A device that turns off keeps its spot with a red disconnected icon. Hidden when a game or video is fullscreen. Five themes: classic, Windows accent, neon, mono, or a color picked from your wallpaper.
- **Low battery alerts** with a threshold per device (15 % for the mouse, 30 % for the headset…), and a "fully charged" notification so you know when to unplug.
- **Charging indicator**: a small lightning bolt on the icon while the device charges. In the taskbar widget, the bolt and gauge turn orange above 85 % to hint that you can unplug and spare the battery.
- **Game mode**: no notification while a game, a video or a presentation is fullscreen. They arrive grouped when you exit.
- **Ctrl+Alt+B** (configurable) opens a glass panel with every battery at once.
- **Ctrl+Alt+V** (configurable) has Windows say "Headset, 40 percent. Mouse, 15 percent." aloud, handy in game without leaving the screen.
- **7-day history**: battery curve per device, real-world battery life, number of charges and a wear trend.
- **Report a missing device in one click**: "All devices" > Contribute lists the plugged-in devices Voltine can't read yet and opens a prefilled GitHub issue with their USB IDs. You review it and send it yourself; no serial number, no user name.
- **Local API for your other tools**: Rainmeter, Stream Deck, Home Assistant or a script can read your batteries over a small read-only HTTP API (off by default, localhost only unless you allow your network). The settings write ready-to-copy examples with your own devices, and a [Stream Deck plugin](integrations/streamdeck/README.md) puts a battery on a key. See [docs/local-api.md](docs/local-api.md).
- **Settings window** in the Windows 11 style: native Mica background, light and dark themes, keyboard accessible, high contrast supported.

<table>
  <tr>
    <td><img src="docs/images/tray-icons-dark.png" alt="Tray icons"></td>
    <td><img src="docs/images/summary-shortcut.png" alt="Ctrl+Alt+B summary panel"></td>
  </tr>
  <tr>
    <td align="center">Tray icons</td>
    <td align="center">Ctrl+Alt+B summary</td>
  </tr>
  <tr>
    <td><img src="docs/images/settings-dark.png" width="360" alt="Settings window"></td>
    <td><img src="docs/images/history.png" alt="7-day history"></td>
  </tr>
  <tr>
    <td align="center">Settings</td>
    <td align="center">7-day history</td>
  </tr>
</table>

> The interface is in French for now. An English translation is planned, and help is welcome.

## Lightweight by design

| | Voltine | Typical vendor app (Electron or similar) |
| --- | --- | --- |
| Runtime | Native Rust, no Node, no PowerShell | Bundled Chromium + Node |
| Window when idle | None: only the tray icons | Hidden window or background browser |
| Settings UI | WebView created on open, destroyed on close | Always loaded |
| Polling | Once a minute by default (configurable) | Varies |
| Install | Current user, no admin rights | Often a system service |

Battery values change slowly, so Voltine sleeps most of the time: a single thread wakes up, reads every source, updates the icons and goes back to sleep.

## Install

1. Download `Voltine_x.y.z_x64-setup.exe` from the [latest release](https://github.com/FreeZe060/BatteryStack/releases/latest).
2. Run it. It installs for your user only, no admin rights needed. If Windows shows a blue SmartScreen window, see the [FAQ](#windows-protected-your-pc-smartscreen).
3. Voltine starts in the notification area. Left click opens the settings, right click shows the menu.
4. To start it with Windows, open the settings and turn on **Général > Lancer au démarrage de Windows** (Launch at Windows startup).

Requirements: Windows 10 or 11, x64. WebView2 is already part of Windows 11 and up-to-date Windows 10; the installer fetches it otherwise.

Uninstall from **Windows Settings > Apps > Installed apps > Voltine**.

## Supported devices

"Tested" means confirmed on real hardware. "Not tested" means implemented from public protocol documentation and covered by unit tests, but nobody has confirmed it yet. If you own one of these, [tell us if it works](https://github.com/FreeZe060/BatteryStack/issues/new/choose)!

| Brand | Devices | Connection | Charging state | Status |
| --- | --- | --- | --- | --- |
| Razer | Naga V3 Pro | HyperSpeed dongle | Yes | ✅ Tested |
| Razer | Naga Pro | HyperSpeed dongle | Yes | ❔ Not tested |
| ASUS | ROG Keris, Keris II Ace / Origin, Gladius II / III, Chakram, Chakram X, Harpe Ace, Harpe II Ace, Pugio II, Spatha X, Strix Impact II / III, Strix Carry, TUF Gaming M4 Wireless | Dongle, Omni receiver or cable | Yes | ❔ Not tested |
| HyperX | Cloud Alpha Wireless | Dongle | Yes | ✅ Tested |
| Bluetooth | Any device whose battery shows in Windows Settings > Bluetooth & devices | Bluetooth | No (Windows does not expose it) | ✅ Tested |
| Logitech | HID++ 2.0 mice, keyboards and headsets (name and type read from the device) | Unifying, Bolt, Lightspeed receiver or USB | Yes | ❔ Not tested |
| SteelSeries | Arctis 1, 7, 7X, 7P, 9, 7+, Nova 5 / 5X, Nova 7 / 7X / 7P / 7 Gen 2, Nova Pro Wireless | Dongle | Yes | ❔ Not tested |
| Glorious | Model O, O-, D, D- Wireless (first generation) | Dongle or cable | Yes (cable) | ❔ Not tested |
| Corsair | Void, Void Pro, Void Elite, HS70, Void Wireless v2, Virtuoso Max, HS80 Max | Dongle | No | ❔ Not tested |
| Turtle Beach (ROCCAT) | Kone Pro Air | Dongle or cable | Yes (cable) | ❔ Not tested |
| Sony | DualShock 4, DualSense, DualSense Edge | USB, DS4 wireless adapter, Bluetooth\* | Yes | ❔ Not tested |
| Microsoft | Xbox controllers | Xbox Wireless Adapter, Bluetooth, cable | Yes | ❔ Not tested |

\* In Bluetooth, PlayStation controllers only report their battery once another program (Steam, for example) has enabled their full reports.

Your device is missing? In the app, open **All devices**, then **Contribute > Look for devices** and press **Report**: it opens a GitHub issue prefilled with the device's USB identifiers, ready to send. Without the app, [open a "Device not detected" issue](https://github.com/FreeZe060/BatteryStack/issues/new?template=device-not-detected.yml). With its USB identifiers, a device can often be added quickly.

## FAQ

### How do I see my Razer, Logitech or HyperX battery without the vendor app?

Install Voltine, plug in the wireless dongle and turn the device on: its battery appears in the taskbar within a minute. Voltine sends the same battery request as Razer Synapse, Logitech G HUB or HyperX NGENUITY, so you can close or uninstall them if you only used them for the battery. Brand guides: [Razer](https://freeze060.github.io/BatteryStack/razer/), [Logitech](https://freeze060.github.io/BatteryStack/logitech/), [HyperX](https://freeze060.github.io/BatteryStack/hyperx/), [SteelSeries](https://freeze060.github.io/BatteryStack/steelseries/), [Corsair](https://freeze060.github.io/BatteryStack/corsair/).

### How do I check my Xbox or PlayStation controller battery on PC?

Xbox controllers (Xbox Wireless Adapter, Bluetooth or cable) and DualShock 4, DualSense and DualSense Edge controllers each get their own tray icon with a percentage and a charging indicator, without Steam or the Xbox app open. Details: [controllers guide](https://freeze060.github.io/BatteryStack/controllers/).

### Can I see my Bluetooth headset or mouse battery in the taskbar?

Yes. Windows only shows Bluetooth batteries in Settings > Bluetooth & devices; Voltine reads the same value and puts it next to the clock, with a low battery alert.

### "Windows protected your PC" (SmartScreen)

Voltine is not signed with a paid code-signing certificate yet, so Windows does not know the file. Click **More info**, then **Run anyway**. The installer is built by [GitHub Actions](.github/workflows/release.yml) straight from the source code of the tagged version, and you can build it yourself (see [Build from source](#build-from-source)).

### The icons are hidden behind the `^` arrow

On Windows 11, every new tray icon starts hidden; no app can force it. Go to **Settings > Personalization > Taskbar > Other system tray icons** and turn on **Voltine**, or drag the icons from the `^` arrow onto the taskbar. You only do it once per device: each device keeps the same slot between launches, so Windows remembers.

### My device is not detected

Check that its dongle is plugged in and the device is on. Bluetooth devices only show up if Windows itself displays their battery. Otherwise, open an issue with the [device template](https://github.com/FreeZe060/BatteryStack/issues/new?template=device-not-detected.yml).

### Does it conflict with the vendor software?

It should not: Voltine only sends the battery request that the vendor app also sends. If you see an issue while both run, please report it.

### Does it send data anywhere?

No. Voltine has no telemetry and no account, and it never connects to the internet. The optional local API (off by default) only answers requests from your own PC, or from your home network with a token if you allow it. The only exception is up to you: **Report** on an unrecognized device opens a GitHub page in your browser, and nothing is sent until you press Create there. Settings and history stay in `%APPDATA%\fr.freeze060.batterystack`.

## Build from source

You need [Rust](https://rustup.rs/) (with the Visual Studio C++ Build Tools it offers to install) and Node.js 20+ (only to build the settings UI).

```powershell
npm install
npm run tauri dev     # run in development
npm run dev:demo      # run with fake devices that change every 3 seconds
npm run tauri build   # NSIS installer in src-tauri/target/release/bundle/nsis/
```

Architecture details are in [docs/architecture.md](docs/architecture.md).

## Contributing

The most useful contribution is **support for a new device**. Each brand is a "source" that implements the `BatterySource` trait in `src-tauri/src/sources/`.

1. Plug in the dongle and run the HID diagnostic tool:
   ```powershell
   cd src-tauri
   cargo run --example hid_scan
   ```
   It lists every HID device with its vendor ID, product ID and usage page, and tries the known battery commands.
2. Find your device's protocol in public documentation (for example [Solaar](https://github.com/pwr-Solaar/Solaar) for Logitech, [OpenRazer](https://github.com/openrazer/openrazer) for Razer, [HeadsetControl](https://github.com/Sapd/HeadsetControl) for headsets). Read and rewrite: do not copy GPL code into this MIT project.
3. Add the model to an existing source, or create `src-tauri/src/sources/<brand>/` with a struct that implements `name()` and `read()`, then register it in `all_sources()` in `sources/mod.rs`. Tray, tooltip, notifications and settings work without any other change.

Branch, commit and release conventions are in [CONTRIBUTING.md](CONTRIBUTING.md) (in French; commit messages in English are fine for outside contributions).

You can also help by testing a "Not tested" device, translating the interface, or starring the repository so more people find it.

## License

[MIT](LICENSE) © Tim Vannson
