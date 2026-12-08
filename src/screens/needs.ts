// Données que chaque écran affiche. À chaque lecture des batteries (toutes
// les minutes par défaut), App.tsx ne redemande à Rust que celles de l'écran
// ouvert, au lieu des 9 registres à chaque fois ; changer d'écran charge ce
// qui lui manque. Fonction pure : facile à relire et à tester.
import type { Route } from "../router";

export type Dataset =
  | "known"
  | "history"
  | "health"
  | "warranties"
  | "energy"
  | "estimates"
  | "anomalies"
  | "weeks"
  | "records";

export function needsOf(route: Route): Dataset[] {
  switch (route.screen) {
    case "accueil":
      // Cartes, bloc « À regarder », hors ligne, chiffres de la semaine.
      return ["known", "estimates", "anomalies", "weeks", "records"];
    case "appareil":
      switch (route.tab) {
        case "apercu":
          return ["known", "estimates", "anomalies", "history", "weeks"];
        case "sante":
          return ["known", "estimates", "health", "warranties", "records", "energy"];
        default:
          return ["known", "estimates"];
      }
    case "comparer":
      return ["known", "health"];
    default:
      // Réglages, diagnostic, signaler : rien de plus que les appareils lus.
      return [];
  }
}
