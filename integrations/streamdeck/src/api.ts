// Lecture de l'API locale de BatteryStack (voir docs/local-api.md du dépôt).
// Le plugin tourne sur le même PC : pas besoin de jeton.
import type { ApiDevice } from "./render";

export const DEFAULT_PORT = 22880;

/** Temps maximal d'une requête : BatteryStack répond en quelques ms. */
const TIMEOUT_MS = 3000;

/** Les appareils affichés par BatteryStack, ou `null` s'il ne répond pas. */
export async function fetchDevices(port: number): Promise<ApiDevice[] | null> {
	try {
		const response = await fetch(`http://127.0.0.1:${port}/api/v1/devices`, {
			signal: AbortSignal.timeout(TIMEOUT_MS),
		});
		if (!response.ok) return null;
		const body = (await response.json()) as { devices?: ApiDevice[] };
		return Array.isArray(body.devices) ? body.devices : null;
	} catch {
		return null;
	}
}

/** Port valide, sinon celui par défaut. */
export function portOf(value: unknown): number {
	const port = Number(value);
	return Number.isInteger(port) && port >= 1024 && port <= 65535 ? port : DEFAULT_PORT;
}
