import streamDeck, {
	action,
	type KeyAction,
	type KeyDownEvent,
	SingletonAction,
	type DidReceiveSettingsEvent,
	type SendToPluginEvent,
	type WillAppearEvent,
} from "@elgato/streamdeck";
import type { JsonValue } from "@elgato/utils";
import { fetchDevices, portOf } from "../api";
import { type ApiDevice, type KeyView, pickDevice, renderKey } from "../render";

/** Réglages d'une touche, modifiés dans son inspecteur (ui/battery.html). */
type BatterySettings = {
	/** Clé de l'appareil (API locale), ou « lowest » pour le plus bas. */
	device?: string;
	/** Port de l'API locale, si on l'a changé dans BatteryStack. */
	port?: number | string;
	/** Afficher le nom de l'appareil en haut de la touche. */
	showName?: boolean;
	/** Nom et type mémorisés, pour la touche d'un appareil éteint. */
	lastName?: string;
	lastKind?: ApiDevice["kind"];
};

/** Une nouvelle lecture toutes les 30 s : BatteryStack lit les batteries toutes les minutes. */
const REFRESH_MS = 30_000;

/**
 * Touche « Batterie » : le pourcentage d'un appareil choisi, ou du plus bas,
 * avec son pictogramme et une jauge colorée. Appuyer relit tout de suite.
 */
@action({ UUID: "fr.freeze060.batterystack.battery" })
export class BatteryAction extends SingletonAction<BatterySettings> {
	private timer: ReturnType<typeof setInterval> | undefined;
	/** Dernière liste lue, pour remplir le choix d'appareil de l'inspecteur. */
	private lastDevices: ApiDevice[] = [];

	override async onWillAppear(ev: WillAppearEvent<BatterySettings>): Promise<void> {
		this.startTimer();
		if (ev.action.isKey()) await this.refreshOne(ev.action, ev.payload.settings);
	}

	override async onKeyDown(ev: KeyDownEvent<BatterySettings>): Promise<void> {
		await this.refreshAll();
		if (this.lastDevices.length === 0) await ev.action.showAlert();
	}

	override async onDidReceiveSettings(ev: DidReceiveSettingsEvent<BatterySettings>): Promise<void> {
		if (ev.action.isKey()) await this.refreshOne(ev.action, ev.payload.settings);
	}

	/** L'inspecteur demande la liste des appareils (menu « Appareil »). */
	override async onSendToPlugin(ev: SendToPluginEvent<JsonValue, BatterySettings>): Promise<void> {
		const payload = ev.payload as { event?: string } | null;
		if (payload?.event !== "getDevices") return;
		const settings = await ev.action.getSettings();
		const devices = await fetchDevices(portOf(settings.port));
		if (devices) this.lastDevices = devices;
		await streamDeck.ui.sendToPropertyInspector({
			event: "getDevices",
			// `false` : l'inspecteur explique comment allumer l'API locale.
			online: devices !== null,
			items: (devices ?? []).map((d) => ({ value: d.key, label: d.name, percent: d.percent })),
		});
	}

	private startTimer(): void {
		this.timer ??= setInterval(() => void this.refreshAll(), REFRESH_MS);
	}

	private stopTimer(): void {
		if (this.timer) clearInterval(this.timer);
		this.timer = undefined;
	}

	/** Relit l'API pour toutes les touches visibles (une requête par port). */
	private async refreshAll(): Promise<void> {
		const visible = [...this.actions];
		// Plus aucune touche à l'écran : on arrête de lire jusqu'à la prochaine.
		if (visible.length === 0) return this.stopTimer();
		const cache = new Map<number, Promise<ApiDevice[] | null>>();
		for (const keyAction of visible) {
			if (!keyAction.isKey()) continue;
			const settings = await keyAction.getSettings();
			const port = portOf(settings.port);
			if (!cache.has(port)) cache.set(port, fetchDevices(port));
			await this.draw(keyAction, settings, await cache.get(port)!);
		}
	}

	private async refreshOne(keyAction: KeyAction<BatterySettings>, settings: BatterySettings): Promise<void> {
		await this.draw(keyAction, settings, await fetchDevices(portOf(settings.port)));
	}

	private async draw(
		keyAction: KeyAction<BatterySettings>,
		settings: BatterySettings,
		devices: ApiDevice[] | null,
	): Promise<void> {
		if (devices) this.lastDevices = devices;
		const choice = settings.device ?? "lowest";
		let view: KeyView;
		if (devices === null) {
			view = { state: "offline" };
		} else {
			const device = pickDevice(devices, choice);
			if (device) {
				view = { state: "device", device, showName: settings.showName ?? choice === "lowest" };
				// On retient nom et type pour l'afficher grisé quand il s'éteint.
				if (choice !== "lowest" && (settings.lastName !== device.name || settings.lastKind !== device.kind)) {
					await keyAction.setSettings({ ...settings, lastName: device.name, lastKind: device.kind });
				}
			} else {
				view = {
					state: "away",
					name: settings.showName === false ? null : (settings.lastName ?? null),
					kind: settings.lastKind ?? "other",
				};
			}
		}
		await keyAction.setTitle("");
		await keyAction.setImage(renderKey(view));
	}
}
