// Textes de la fiche d'un appareil, en français et en anglais.
//
// À part de src/i18n.ts pour que la fiche reste un module autonome ; même
// principe : on écrit `fr`, TypeScript exige la même forme dans `en`.
import { useLang } from "../i18n";

/** Âge en langage courant, à partir d'un nombre de jours. */
function ageFr(days: number) {
  if (days < 1) return "Arrivé aujourd'hui";
  if (days < 14) return `Avec toi depuis ${days} jour${days > 1 ? "s" : ""}`;
  if (days < 60) return `Avec toi depuis ${Math.floor(days / 7)} semaines`;
  if (days < 730) return `Avec toi depuis ${Math.floor(days / 30.44)} mois`;
  const years = Math.floor(days / 365.25);
  return `Avec toi depuis ${years} ans`;
}

function ageEn(days: number) {
  if (days < 1) return "Joined you today";
  if (days < 14) return `With you for ${days} day${days > 1 ? "s" : ""}`;
  if (days < 60) return `With you for ${Math.floor(days / 7)} weeks`;
  if (days < 730) return `With you for ${Math.floor(days / 30.44)} months`;
  return `With you for ${Math.floor(days / 365.25)} years`;
}

const fr = {
  back: "Retour à tous les appareils",
  open: (name: string) => `Ouvrir la fiche de ${name}`,
  openTitle: "Voir sa fiche",
  age: ageFr,
  arrived: (date: string) => `Arrivé le ${date}`,
  firmware: (v: string) => `Firmware ${v}`,
  firmwareUnknown: "Firmware non communiqué",
  today: "aujourd'hui",
  strip: (events: number) =>
    events <= 1 ? "Sa vie en un coup d'œil" : `Sa vie en un coup d'œil, ${events} moments`,

  journal: {
    title: "Journal",
    note: "Écrit tout seul, rien à saisir. Une batterie remplacée se déduit de l'autonomie mesurée mois après mois.",
    empty: "Rien d'écrit pour l'instant : le journal se remplit tout seul à la prochaine lecture.",
    added: "Nouvel appareil",
    addedDetail: (firmware: string | null) =>
      firmware ? `Première détection, firmware ${firmware}` : "Première détection",
    renamed: "Renommé",
    renamedDetail: (from: string, to: string) => `« ${from} » devient « ${to} »`,
    firmware: "Firmware mis à jour",
    firmwareDetail: (from: string, to: string) => `De ${from} à ${to}`,
    returned: "De retour",
    returnedDetail: (days: number) => `Après ${days} jours sans nouvelles`,
    battery: "Batterie remplacée",
    batteryDetail: (before: string, after: string) =>
      `Probable : une charge tient ${after} au lieu de ${before}`,
  },
  resale: {
    title: "Valeur de revente",
    estimateLabel: (n: string) => `Estimation : ${n}`,
    range: (low: string, high: string) => `Entre ${low} et ${high} d'occasion`,
    price: "Prix d'achat",
    priceCatalog: "prix public conseillé, à corriger avec le tien",
    priceUser: "le tien",
    edit: "Modifier",
    save: "Valider",
    cancel: "Annuler",
    clear: "Effacer",
    pricePlaceholder: "ex. 149",
    askPrice: "Indique son prix d'achat pour estimer ce qu'il vaut aujourd'hui.",
    estimate: "Estimer",
    invalid: "Entre un prix entre 1 et 5 000 €.",
    age: "Âge",
    ageKeep: (keep: number, days: string) => `garde ${keep} % (${days})`,
    battery: "Batterie",
    batteryKeep: (keep: number, health: number) => `garde ${keep} % (santé ${health} %)`,
    batteryUnknown: "pas encore mesurée, fourchette plus large",
    gaugeLabel: (estimate: string, price: string) => `Vaut environ ${estimate} sur ${price} payés`,
    note: "Ordre de grandeur du marché de l'occasion, pas une cote. L'âge part de la première détection par BatteryStack.",
    report: "Créer le rapport d'état",
    reportHint: "Une image à joindre à ton annonce : santé mesurée, autonomie, âge et estimation.",
    copy: "Copier l'image",
    copied: "Image copiée",
    saveFile: "Enregistrer",
    saved: (path: string) => `Enregistré dans ${path}`,
    failed: "Impossible, réessaie",
    close: "Fermer",
    card: {
      heading: "Rapport d'état",
      age: "Âge",
      health: "Santé de la batterie",
      runtime: "Autonomie par charge",
      runtimeValue: (latest: string, best: string) => `${latest} (au mieux ${best})`,
      firmware: "Firmware",
      value: "Valeur estimée",
      unknown: "Non mesurée",
      footer: (date: string) =>
        `Mesuré par BatteryStack le ${date}. Santé = autonomie du dernier mois ÷ meilleur mois.`,
    },
    days: (n: number) =>
      n < 60
        ? `${n} jour${n > 1 ? "s" : ""}`
        : n < 730
          ? `${Math.floor(n / 30.44)} mois`
          : `${(n / 365.25).toFixed(1).replace(".", ",")} ans`,
    euros: (n: number) => `${n.toLocaleString("fr-FR")} €`,
  },
  parts: {
    title: "Batterie de rechange",
    verdict: {
      removable: "Piles ou batterie amovible",
      diy: "Remplaçable avec un guide",
      service: "Batterie interne, pas prévue pour être changée",
      unknown: "À vérifier sur ton modèle",
    },
    worn: (health: number) =>
      `Ta batterie tient ${health} % de sa meilleure autonomie : c'est le moment d'y penser.`,
    reference: "Référence",
    spec: "Type",
    effort: "Difficulté",
    unknownRef: "non publiée",
    guide: "Ouvrir le guide",
    part: "Voir la pièce",
    search: "Chercher sur iFixit",
    generic:
      "Pas encore de fiche pour ce modèle : voici ce qui vaut pour la plupart des appareils de ce type.",
    failed: "Impossible d'ouvrir le lien",
  },
};

export type LifeMessages = typeof fr;

const en: LifeMessages = {
  back: "Back to all devices",
  open: (name) => `Open ${name}'s page`,
  openTitle: "See its page",
  age: ageEn,
  arrived: (date) => `Arrived on ${date}`,
  firmware: (v) => `Firmware ${v}`,
  firmwareUnknown: "Firmware not reported",
  today: "today",
  strip: (events) =>
    events <= 1 ? "Its life at a glance" : `Its life at a glance, ${events} moments`,

  journal: {
    title: "Journal",
    note: "Written on its own, nothing to type. A battery swap is inferred from the runtime measured month after month.",
    empty: "Nothing written yet: the journal fills itself at the next reading.",
    added: "New device",
    addedDetail: (firmware) => (firmware ? `First seen, firmware ${firmware}` : "First seen"),
    renamed: "Renamed",
    renamedDetail: (from, to) => `“${from}” became “${to}”`,
    firmware: "Firmware updated",
    firmwareDetail: (from, to) => `From ${from} to ${to}`,
    returned: "Back again",
    returnedDetail: (days) => `After ${days} days away`,
    battery: "Battery replaced",
    batteryDetail: (before, after) => `Likely: a charge lasts ${after} instead of ${before}`,
  },
  resale: {
    title: "Resale value",
    estimateLabel: (n) => `Estimate: ${n}`,
    range: (low, high) => `Between ${low} and ${high} used`,
    price: "Purchase price",
    priceCatalog: "list price, replace it with yours",
    priceUser: "yours",
    edit: "Edit",
    save: "Save",
    cancel: "Cancel",
    clear: "Clear",
    pricePlaceholder: "e.g. 149",
    askPrice: "Enter what you paid to estimate what it's worth today.",
    estimate: "Estimate",
    invalid: "Enter a price between 1 and 5,000 €.",
    age: "Age",
    ageKeep: (keep, days) => `keeps ${keep}% (${days})`,
    battery: "Battery",
    batteryKeep: (keep, health) => `keeps ${keep}% (health ${health}%)`,
    batteryUnknown: "not measured yet, wider range",
    gaugeLabel: (estimate, price) => `Worth about ${estimate} of the ${price} paid`,
    note: "A rough idea of the used market, not a price guide. Age starts when BatteryStack first saw it.",
    report: "Create condition report",
    reportHint: "An image for your listing: measured health, runtime, age and estimate.",
    copy: "Copy image",
    copied: "Image copied",
    saveFile: "Save",
    saved: (path) => `Saved to ${path}`,
    failed: "That didn't work, try again",
    close: "Close",
    card: {
      heading: "Condition report",
      age: "Age",
      health: "Battery health",
      runtime: "Runtime per charge",
      runtimeValue: (latest, best) => `${latest} (best ${best})`,
      firmware: "Firmware",
      value: "Estimated value",
      unknown: "Not measured",
      footer: (date) =>
        `Measured by BatteryStack on ${date}. Health = last month runtime ÷ best month.`,
    },
    days: (n) =>
      n < 60
        ? `${n} day${n > 1 ? "s" : ""}`
        : n < 730
          ? `${Math.floor(n / 30.44)} months`
          : `${(n / 365.25).toFixed(1)} years`,
    euros: (n) => `€${n.toLocaleString("en-US")}`,
  },
  parts: {
    title: "Spare battery",
    verdict: {
      removable: "Batteries or removable pack",
      diy: "Replaceable with a guide",
      service: "Internal battery, not meant to be swapped",
      unknown: "Check your model",
    },
    worn: (health) => `Your battery lasts ${health}% of its best runtime: time to think about it.`,
    reference: "Part number",
    spec: "Type",
    effort: "Difficulty",
    unknownRef: "not published",
    guide: "Open the guide",
    part: "See the part",
    search: "Search iFixit",
    generic: "No sheet for this model yet: here's what applies to most devices of this kind.",
    failed: "Couldn't open the link",
  },
};

const LIFE = { fr, en };

/** Textes de la fiche dans la langue active. */
export const useLifeT = () => LIFE[useLang()];
