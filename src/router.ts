// Navigation de la fenêtre principale, portée par l'ancre de l'adresse
// (`index.html#appareil/<id>/sante`). Ainsi F5 garde l'écran, le bouton
// précédent de la souris revient en arrière, et Rust peut ouvrir la fenêtre
// directement sur un écran (voir `open_settings_at` dans window.rs).
import { useEffect, useState } from "react";

/** Onglets de la fiche d'un appareil. */
export type DeviceTab = "apercu" | "sante" | "reglages";
export const DEVICE_TABS: DeviceTab[] = ["apercu", "sante", "reglages"];

export type Route =
  | { screen: "accueil" }
  | { screen: "appareil"; id: string; tab: DeviceTab }
  | { screen: "reglages" }
  | { screen: "comparer" }
  | { screen: "diagnostic" }
  | { screen: "signaler" }
  // Découverte au premier lancement (voir src/Onboarding.tsx).
  | { screen: "bienvenue" }
  | { screen: "recap" };

/** Lit une ancre (« #appareil/hid%3A1532/sante ») ; tout l'inconnu mène à l'accueil. */
export function parseHash(hash: string): Route {
  const [screen, rawId, rawTab] = hash.replace(/^#/, "").split("/");
  switch (screen) {
    case "appareil": {
      if (!rawId) return { screen: "accueil" };
      let id: string;
      try {
        id = decodeURIComponent(rawId);
      } catch {
        return { screen: "accueil" };
      }
      const tab = DEVICE_TABS.includes(rawTab as DeviceTab) ? (rawTab as DeviceTab) : "apercu";
      return { screen: "appareil", id, tab };
    }
    case "reglages":
    case "comparer":
    case "diagnostic":
    case "signaler":
    case "bienvenue":
    case "recap":
      return { screen };
    // « appareils » : ancien écran « Tous les appareils », fondu dans l'accueil.
    default:
      return { screen: "accueil" };
  }
}

/** L'inverse de `parseHash`. */
export function formatHash(route: Route): string {
  switch (route.screen) {
    case "accueil":
      return "#";
    case "appareil":
      return `#appareil/${encodeURIComponent(route.id)}/${route.tab}`;
    default:
      return `#${route.screen}`;
  }
}

/** Va sur un écran. `replace` : sans ajouter d'étape à l'historique (onglets). */
export function navigate(route: Route, replace = false) {
  const hash = formatHash(route);
  if (hash === (window.location.hash || "#")) return;
  if (replace) {
    window.history.replaceState(null, "", hash);
    // replaceState ne déclenche pas hashchange : on prévient nous-mêmes.
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  } else {
    window.location.hash = hash;
  }
}

/** L'écran courant, mis à jour à chaque changement d'ancre. */
export function useRoute(): Route {
  const [route, setRoute] = useState(() => parseHash(window.location.hash));
  useEffect(() => {
    const onChange = () => setRoute(parseHash(window.location.hash));
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  return route;
}
