// Textes des écrans « accueil », « fiche d'un appareil » et « réglages de
// l'appli », en français et en anglais.
//
// À part de src/i18n.ts, comme src/life/messages.ts : on écrit `fr`, et
// TypeScript exige la même forme dans `en`.
import { useLang } from "../i18n";
import type { DeviceTab } from "../router";

const fr = {
  home: {
    title: "Mes appareils",
    settings: "Réglages de l'appli",
    attention: "À regarder",
    low: (name: string) => `${name} à recharger`,
    lowDetail: (percent: string, left: string | null) =>
      left ? `${percent} · ≈ ${left} à ton rythme` : percent,
    anomaly: (name: string) => `${name} se vide vite`,
    anomalyDetail: (ratio: string) => `${ratio}× plus vite que d'habitude. Voir pourquoi`,
    connected: "Connectés",
    away: "Hors ligne",
    awayDetail: (seen: string, percent: string) => `Vu ${seen}, à ${percent}`,
    week: "Cette semaine",
    weekUsed: "d'utilisation",
    weekCharges: (n: number): string => (n > 1 ? "recharges" : "recharge"),
    weekStreak: "sans tomber à 0",
    hours: (h: number) => (h < 1 ? "< 1 h" : `${Math.round(h)} h`),
    /** Jours entiers écoulés, comme dans « Records et badges ». */
    days: (d: number) => `${Math.floor(d)} j`,
    missing: "Un appareil manque ?",
    report: "Le signaler",
    open: (name: string) => `Ouvrir la fiche de ${name}`,
  },
  device: {
    back: "Retour à Mes appareils",
    crumb: "Mes appareils",
    tabs: "Sections de l'appareil",
    tab: { apercu: "Aperçu", sante: "Santé", reglages: "Réglages" } as Record<DeviceTab, string>,
    offline: (seen: string) => `Hors ligne · vu ${seen}`,
    lastKnown: "Dernière batterie connue",
    missing: "Cet appareil n'est plus dans la liste.",
    week: "Cette semaine",
    weekEmpty: "Pas encore assez de mesures cette semaine.",
    battery: "Batterie",
    health: "Santé de la batterie",
    records: "Records et badges",
    energy: "Recharges et énergie",
    compare: "Face aux autres",
    life: "Sa vie",
    alert: "Alerte de batterie faible",
    useDefault: (n: number) => `Utiliser le seuil général (${n} %)`,
    useDefaultHint: "Désactive pour donner à cet appareil son propre seuil.",
    ownThreshold: "Seuil de cet appareil",
    whereShown: "Où le voir",
    tray: "Icône dans la zone de notification et pastille du widget",
    trayHint: "Coupé, il reste ici mais disparaît de la barre des tâches.",
    connection: "Connexion",
    manage: "Gérer",
    forget: "Oublier cet appareil",
    forgetHint: "Efface son historique. Il revient tout seul s'il est de nouveau détecté.",
    forgetConnected: "Éteins-le ou débranche son dongle pour pouvoir l'oublier.",
    forgetButton: "Oublier",
    forgetConfirm: "Confirmer",
    cancel: "Annuler",
  },
  settings: {
    title: "Réglages",
    intro: "Valables pour tous les appareils. Chaque fiche peut changer le seuil pour un seul.",
    back: "Retour à Mes appareils",
    shortcuts: "Raccourcis",
    about: (version: string) => `Voltine ${version}`,
  },
  report: {
    title: "Signaler un appareil",
    back: "Retour",
  },
  /** Pop-up du widget et résumé Ctrl+Alt+B : mini-fiches. */
  mini: {
    openDevice: "Ouvrir la fiche",
    openLabel: (name: string) => `Ouvrir la fiche de ${name}`,
  },
};

type ScreensMessages = typeof fr;

const en: ScreensMessages = {
  home: {
    title: "My devices",
    settings: "App settings",
    attention: "Needs a look",
    low: (name) => `${name} needs charging`,
    lowDetail: (percent, left) => (left ? `${percent} · ≈ ${left} at your pace` : percent),
    anomaly: (name) => `${name} is draining fast`,
    anomalyDetail: (ratio) => `${ratio}× faster than usual. See why`,
    connected: "Connected",
    away: "Offline",
    awayDetail: (seen, percent) => `Seen ${seen}, at ${percent}`,
    week: "This week",
    weekUsed: "of use",
    weekCharges: (n) => (n > 1 ? "charges" : "charge"),
    weekStreak: "without hitting 0",
    hours: (h) => (h < 1 ? "< 1 h" : `${Math.round(h)} h`),
    days: (d) => `${Math.floor(d)} d`,
    missing: "A device is missing?",
    report: "Report it",
    open: (name) => `Open ${name}`,
  },
  device: {
    back: "Back to My devices",
    crumb: "My devices",
    tabs: "Device sections",
    tab: { apercu: "Overview", sante: "Health", reglages: "Settings" },
    offline: (seen) => `Offline · seen ${seen}`,
    lastKnown: "Last known battery",
    missing: "This device is no longer in the list.",
    week: "This week",
    weekEmpty: "Not enough readings this week yet.",
    battery: "Battery",
    health: "Battery health",
    records: "Records and badges",
    energy: "Charging and energy",
    compare: "Compared with others",
    life: "Its life",
    alert: "Low battery alert",
    useDefault: (n) => `Use the general level (${n}%)`,
    useDefaultHint: "Turn off to give this device its own level.",
    ownThreshold: "This device's level",
    whereShown: "Where to see it",
    tray: "Notification area icon and widget badge",
    trayHint: "When off, it stays here but leaves the taskbar.",
    connection: "Connection",
    manage: "Manage",
    forget: "Forget this device",
    forgetHint: "Clears its history. It comes back by itself if it's detected again.",
    forgetConnected: "Turn it off or unplug its dongle to forget it.",
    forgetButton: "Forget",
    forgetConfirm: "Confirm",
    cancel: "Cancel",
  },
  settings: {
    title: "Settings",
    intro: "These apply to every device. Each device page can set its own alert level.",
    back: "Back to My devices",
    shortcuts: "Shortcuts",
    about: (version) => `Voltine ${version}`,
  },
  report: {
    title: "Report a device",
    back: "Back",
  },
  mini: {
    openDevice: "Open device page",
    openLabel: (name) => `Open the page for ${name}`,
  },
};

const SCREENS = { fr, en };

/** Textes des écrans dans la langue active. */
export const useScreensT = () => SCREENS[useLang()];
