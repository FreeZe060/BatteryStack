# Local API

Voltine can share your battery levels with other tools on your PC (Rainmeter, Stream Deck, a script) or on your home network (Home Assistant). The API is **read-only** and **off by default**.

Turn it on in **Settings > Integrations > Local API**. The same section gives ready-to-copy examples written with your own devices.

## Address

`http://127.0.0.1:22880` by default. The port can be changed in the settings (1024 to 65535).

## Routes

Every route answers `GET` only.

| Route | Answer |
| --- | --- |
| `/` | the list of routes |
| `/api/v1/devices` | every connected device shown by Voltine (hidden devices are left out) |
| `/api/v1/devices/{key}` | one device |
| `/api/v1/devices/{key}/percent` | its percentage as plain text, e.g. `82` |
| `/api/v1/lowest` | the device with the lowest battery (devices that charge come last) |
| `/api/v1/lowest/percent` | its percentage as plain text |

`{key}` is a short, stable key of 8 characters given with each device (`key`). The full `id`, URL-encoded, works too.

A device that is off or unplugged is not in the list, and its routes answer `404`.

### Example

```http
GET /api/v1/devices
```

```json
{
  "version": "0.3.1",
  "time": 1765123456,
  "devices": [
    {
      "key": "84846bd1",
      "id": "razer:1532:00e8",
      "name": "Razer Naga V3 Pro",
      "kind": "mouse",
      "source": "razer",
      "percent": 64,
      "charging": false,
      "threshold": 20,
      "low": false,
      "minutesLeft": 1260,
      "minutesToFull": null
    }
  ]
}
```

| Field | Meaning |
| --- | --- |
| `kind` | `headset`, `mouse`, `keyboard`, `controller` or `other` |
| `charging` | `true`, `false`, or `null` when the device can't tell (Bluetooth) |
| `threshold` | low battery threshold of this device, from the settings |
| `low` | at or under its threshold, and not charging |
| `minutesLeft` | time left at your pace, learned from the history; `null` until there is enough data, or while charging |
| `minutesToFull` | time until 100 % while charging |
| `time` | Unix time of the answer, in seconds |

## Local network and token

By default the API only listens on `127.0.0.1`: nothing outside your PC can reach it, and requests whose `Host` header isn't `localhost` or `127.0.0.1` are refused, so a web page can't read it either (no CORS headers, DNS rebinding blocked).

**Local network** (in the settings) makes it listen on every network card, for Home Assistant on another machine. Windows asks once to allow BatteryStack (the program name until the installer is renamed) through the firewall. Every request then needs the token shown in the settings, in a header:

```http
Authorization: Bearer <token>
```

or, for tools that can't send headers, in the address: `?token=<token>`. **New token** in the settings makes the old one stop working at once.

## Examples

The settings generate these with your real devices, addresses and token.

### Home Assistant

```yaml
# configuration.yaml
rest:
  - resource: http://192.168.1.42:22880/api/v1/devices/84846bd1
    headers:
      Authorization: "Bearer <token>"
    scan_interval: 60
    sensor:
      - name: "Razer Naga V3 Pro"
        unique_id: batterystack_84846bd1
        device_class: battery
        unit_of_measurement: "%"
        value_template: "{{ value_json.percent }}"
        json_attributes:
          - charging
          - low
          - minutesLeft
```

When the device is off, the sensor becomes unavailable.

### Rainmeter

One `WebParser` measure per device, on the plain text route:

```ini
[MeasureMouse]
Measure=WebParser
URL=http://127.0.0.1:22880/api/v1/devices/84846bd1/percent
RegExp=(\d+)
StringIndex=1
UpdateRate=60
MinValue=0
MaxValue=100
```

### Stream Deck

Use the BatteryStack plugin: one key per device, with its pictogram, percentage and gauge. See [integrations/streamdeck](../integrations/streamdeck/README.md). Any plugin that shows the answer of a web address on a key also works with the plain text routes, e.g. `http://127.0.0.1:22880/api/v1/lowest/percent`.

### PowerShell

```powershell
(Invoke-RestMethod http://127.0.0.1:22880/api/v1/devices).devices |
  Format-Table name, percent, charging, minutesLeft
```

## Versioning

Routes live under `/api/v1`. Fields may be added; a field is never removed or renamed in `v1`.
