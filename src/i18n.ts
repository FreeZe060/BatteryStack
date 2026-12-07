// Textes de l'interface, en français et en anglais.
//
// La langue est choisie côté Rust (voir src-tauri/src/i18n.rs) : celle de
// Windows par défaut, ou celle forcée dans les réglages. Le front la demande
// au démarrage (`get_language`) puis suit l'événement `language-changed`,
// pour que toutes les fenêtres ouvertes changent de langue en même temps.
//
// Ajouter un texte : l'écrire dans `fr`, puis TypeScript exige sa traduction
// dans `en` (même forme, `Messages`). Les textes qui dépendent d'un nombre ou
// d'un nom sont des fonctions.
import { createContext, createElement, type ReactNode, useContext, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DeviceKind } from "./api";

export type Lang = "fr" | "en";
/** Valeur enregistrée dans les réglages : « auto » suit Windows. */
export type LanguageChoice = "auto" | Lang;

const fr = {
  locale: "fr-FR",
  /** « 20 % » en français (espace avant %), « 20% » en anglais. */
  percent: (n: number) => `${n} %`,

  /**
   * Durée lisible, déjà arrondie côté Rust : « 40 min », « 6 h 20 »,
   * « 14 h », « 2 j 5 h ». Même rendu que `format_minutes` dans
   * src-tauri/src/estimate.rs (infobulles).
   */
  duration: (minutes: number) => {
    const d = Math.floor(minutes / 1440);
    const h = Math.floor((minutes % 1440) / 60);
    const m = minutes % 60;
    if (d > 0) return h > 0 ? `${d} j ${h} h` : `${d} j`;
    if (h === 0) return `${m} min`;
    return m === 0 ? `${h} h` : `${h} h ${String(m).padStart(2, "0")}`;
  },

  /** Temps restant « à ton rythme » (voir src-tauri/src/estimate.rs). */
  estimate: {
    left: (d: string) => `≈ ${d} restantes`,
    pace: "à ton rythme",
    lowLeft: (d: string) => `Plus que ≈ ${d}, à recharger`,
    full: (d: string) => `Plein dans ≈ ${d}`,
    chargingFull: (d: string) => `En charge, plein dans ≈ ${d}`,
    hint: "Calculé sur ta consommation des derniers jours, les plus récents comptant le plus.",
  },

  loading: "Chargement…",
  refresh: "Actualiser",
  saveFailed: "Le réglage n'a pas été enregistré.",
  /** « 2 appareils, lus à 17:08 » sous le titre. */
  summaryLine: (count: number, time: string | null) => {
    const devices =
      count === 0 ? "Aucun appareil" : count === 1 ? "1 appareil" : `${count} appareils`;
    if (!time) return devices;
    return `${devices}, ${count > 1 ? "lus" : "lu"} à ${time}`;
  },

  sections: {
    devices: "Appareils",
    week: "Cette semaine",
    history: "Historique sur 7 jours",
    health: "Santé de la batterie",
    energy: "Bilan énergie",
    alerts: "Alertes",
    display: "Affichage",
    general: "Général",
  },

  empty: {
    title: "Aucun appareil détecté",
    noneConnected: "Aucun appareil connecté",
    body: "Allume ton casque ou ta souris et vérifie que son dongle est branché. Un appareil Bluetooth doit afficher sa batterie dans Paramètres > Bluetooth et appareils.",
    short: "Allume-le ou branche son dongle.",
  },

  threshold: {
    title: "Seuil de batterie faible",
    description:
      "Pour les appareils sans seuil propre. Règle le seuil d'un appareil depuis sa carte.",
  },
  notify: {
    title: "Notification Windows",
    description: "Prévient quand un appareil passe sous le seuil.",
  },
  fullCharge: {
    title: "Charge terminée",
    label: "Notification de charge terminée",
    description: "Prévient quand un appareil en charge atteint 100 %, pour le débrancher.",
  },
  gameMode: {
    title: "Mode jeu",
    description:
      "Aucune notification pendant un jeu, une vidéo ou une présentation en plein écran. Elles arrivent à la sortie, regroupées en une seule.",
  },
  widget: {
    title: "Widget dans la barre des tâches",
    description:
      "Une pastille par appareil, à gauche de l'horloge, au lieu d'une icône par appareil dans la zone de notification.",
  },
  language: {
    title: "Langue",
    /** Description quand la langue suit Windows. */
    auto: (current: string) => `Suit la langue de Windows, ici le ${current}.`,
    forced: "Choisie ici, quelle que soit la langue de Windows.",
    autoOption: "Windows",
    /** Nom de chaque langue dans la phrase « ici le … ». */
    names: { fr: "français", en: "anglais" } as Record<Lang, string>,
  },
  interval: {
    title: "Fréquence de lecture",
    description: "Plus c'est espacé, moins l'appli consomme.",
    options: { 30: "30 secondes", 60: "1 minute", 300: "5 minutes", 900: "15 minutes" } as Record<
      number,
      string
    >,
  },
  shortcut: {
    title: "Résumé des batteries",
    description:
      "Ce raccourci affiche toutes les batteries d'un coup, de n'importe où. Retour arrière pour le désactiver.",
    recordingLabel: "Appuie sur la combinaison voulue, Échap pour annuler",
    currentLabel: (value: string) =>
      `Raccourci actuel : ${value || "aucun"}. Activer pour le changer`,
    recording: "Appuie sur les touches…",
    none: "Aucun",
    keycapsLabel: (shortcut: string) => `Raccourci ${shortcut}`,
  },
  autostart: "Lancer au démarrage de Windows",

  kinds: {
    headset: "Casque",
    mouse: "Souris",
    keyboard: "Clavier",
    controller: "Manette",
    other: "Appareil",
  } as Record<DeviceKind, string>,
  /** Façon dont on lit l'appareil ; une source absente garde son nom brut. */
  sources: {
    bluetooth: "Bluetooth",
    razer: "dongle Razer",
    hyperx: "dongle HyperX",
    demo: "démo",
  } as Record<string, string>,

  device: {
    charging: "En charge",
    charged: "Chargé, tu peux le débrancher",
    low: "Batterie faible, à recharger",
    percentLabel: (n: number) => `${n} pour cent`,
    thresholdLabel: (name: string) => `Seuil d'alerte de ${name}`,
    alreadyBelow: "Déjà sous ce seuil : l'alerte part à la prochaine lecture.",
    pointsLeft: (n: number) => `Encore ${n} point${n > 1 ? "s" : ""} avant l'alerte.`,
    reset: (n: number) => `Remettre ${n} %`,
    alertRow: "Alerte batterie faible",
    done: "Terminé",
    below: (n: number, isDefault: boolean) => `Sous ${n} %${isDefault ? " (par défaut)" : ""}`,
    trayRow: "Icône dans la zone de notification",
    trayLabel: (name: string) => `Afficher ${name} dans la zone de notification`,
  },

  history: {
    empty:
      "La courbe apparaît après quelques lectures. BatteryStack garde les 7 derniers jours de chaque appareil, sans rien envoyer nulle part.",
    tabs: "Appareil",
    charging: ", en charge",
    runtime: "Autonomie en usage",
    toMeasure: "À mesurer",
    charges: "Recharges",
    none: "Aucune",
    wear: "Usure",
    faster: (n: number) => `Se vide ${n} % plus vite`,
    slower: "Tient plus longtemps",
    stable: "Stable",
    tooEarly: "Encore trop tôt",
    /** « 14 h », « 2 j 5 h » : une durée arrondie pour être lue d'un coup d'œil. */
    hours: (hours: number) => {
      if (hours < 1) return "moins d'1 h";
      if (hours < 24) return `${Math.round(hours)} h`;
      const days = Math.floor(hours / 24);
      const rest = Math.round(hours - days * 24);
      return rest === 0 ? `${days} j` : `${days} j ${rest} h`;
    },
  },

  health: {
    empty:
      "La santé se mesure au fil des mois : BatteryStack note combien de temps chaque batterie tient sur une charge et te prévient quand elle commence à s'user.",
    note: "Autonomie réelle par charge complète, mesurée chaque mois. Ton usage compte aussi (éclairage, fréquence) : c'est une estimation.",
    measuring: "En cours de mesure, il faut quelques heures d'usage ce mois-ci",
    firstMonth: (h: string) => `Tient ${h} par charge, la santé s'affiche dès le 2e mois`,
    versus: (now: string, best: string) => `Tient ${now} par charge, ${best} au mieux`,
    pending: "À mesurer",
    grades: { new: "Comme neuve", good: "Bonne", tired: "Fatiguée", worn: "Usée" } as Record<
      "new" | "good" | "tired" | "worn",
      string
    >,
    scoreLabel: (n: number) => `Santé ${n} pour cent`,
    chartLabel: (name: string) => `Autonomie par charge de ${name}, mois par mois`,
    barTitle: (month: string, h: string, used: number) =>
      `${month} : ${h} par charge (${used} h d'usage mesurées)`,
    barPending: (month: string) => `${month} : pas encore assez d'usage`,
  },

  energy: {
    empty:
      "Le bilan se remplit à chaque recharge : combien de fois tu branches tes appareils, l'électricité que ça représente et ce que tes habitudes font à leur batterie.",
    /** kWh avec assez de décimales pour des petites quantités : « 0,042 kWh ». */
    kwh: (wh: number) => {
      const kwh = wh / 1000;
      const digits = kwh >= 1 ? 2 : kwh >= 0.1 ? 3 : 4;
      return `${kwh.toLocaleString("fr-FR", { maximumFractionDigits: digits, minimumFractionDigits: Math.min(digits, 2) })} kWh`;
    },
    wh: (wh: number) => `${wh.toLocaleString("fr-FR", { maximumFractionDigits: wh < 10 ? 1 : 0 })} Wh`,
    yearLabel: (n: number) => (n <= 1 ? "tirés de la prise ce mois-ci" : `tirés de la prise sur ${n} mois`),
    phones: (n: number) =>
      n < 1
        ? "Moins qu'une seule recharge de smartphone"
        : `Autant que ${Math.round(n)} recharge${Math.round(n) > 1 ? "s" : ""} de smartphone`,
    chartLabel: "Recharges de tous les appareils, mois par mois",
    barTitle: (month: string, n: number, wh: string) =>
      `${month} : ${n} recharge${n > 1 ? "s" : ""}, ${wh}`,
    perMonth: (n: number) => {
      const r = n < 10 ? Math.round(n * 10) / 10 : Math.round(n);
      const txt = r.toLocaleString("fr-FR");
      return `${txt} recharge${r >= 2 ? "s" : ""} par mois`;
    },
    whPerMonth: (wh: string) => `${wh} par mois`,
    thisMonth: (n: number) => `${n} recharge${n > 1 ? "s" : ""} ce mois-ci`,
    measuring: "Moyennes dès une semaine de mesures",
    deep: "Rebranché avant 10 %",
    deepValue: (share: number) => `${Math.round(share * 100)} % des recharges`,
    full: "Laissé branché à 100 %",
    fullValue: (h: number) => (h < 0.25 ? "Presque jamais" : `${h < 10 ? h.toLocaleString("fr-FR", { maximumFractionDigits: 1 }) : Math.round(h)} h par recharge`),
    life: "Durée de vie estimée",
    lifeTitle: (years: string, ideal: string) =>
      `${years} à ce rythme, ${ideal} avec des habitudes idéales`,
    years: (y: number) => {
      if (y >= 20) return "20 ans et plus";
      if (y < 1) return `${Math.max(1, Math.round(y * 12))} mois`;
      const r = Math.round(y * 10) / 10;
      return `${r.toLocaleString("fr-FR")} an${r >= 2 ? "s" : ""}`;
    },
    lost: (months: number) =>
      months < 1 ? "Tes habitudes ménagent déjà la batterie" : `Tes habitudes lui coûtent environ ${months} mois`,
    tipDeep: "Rebranche-le vers 20 % plutôt qu'à plat : les décharges profondes fatiguent le lithium.",
    tipFull: "Débranche-le une fois plein : rester à 100 % pendant des heures use la batterie.",
    tipGood: "Bonnes habitudes : continue de le rebrancher avant qu'il soit vide et de le débrancher une fois plein.",
    noCharge: "Pas encore de recharge mesurée",
    note: (capacity: string) =>
      `Estimations : la capacité exacte des batteries n'est pas connue, BatteryStack prend celle d'un appareil typique (${capacity}) et un rendement de recharge de 85 %. La durée de vie compte 500 cycles complets avant de perdre 20 % de capacité.`,
    capacityOf: (kind: string, wh: string) => `${kind} ${wh}`,
    kinds: { headset: "casque", mouse: "souris", keyboard: "clavier", controller: "manette", other: "autre" } as Record<DeviceKind, string>,
  },

  week: {
    empty:
      "Ton premier bilan arrive après quelques heures d'utilisation : temps de jeu, autonomie par charge et recharges de la semaine.",
    usedLabel: "d'utilisation sur 7 jours",
    /** « 18 h », arrondi à l'heure (« moins d'1 h » en dessous). */
    hours: (h: number) => (h < 1 ? "< 1 h" : `${Math.round(h)} h`),
    dailyLabel: (name: string) => `Heures d'utilisation de ${name}, jour par jour`,
    dayTitle: (day: string, h: string) => `${day} : ${h}`,
    on: (h: string) => `${h} d'usage`,
    /** « 3,2 jours », « 1 jour » : même rendu que la notification. */
    days: (d: number) => {
      const r = Math.round(d * 10) / 10;
      const n = Number.isInteger(r) ? String(r) : r.toFixed(1).replace(".", ",");
      return `${n} jour${r >= 2 ? "s" : ""}`;
    },
    perCharge: "par charge",
    toMeasure: "à mesurer",
    charges: (n: number) => (n === 0 ? "aucune recharge" : n === 1 ? "1 recharge" : `${n} recharges`),
    toggle: "Rapport du dimanche soir",
    toggleDescription: "Une notification résume ta semaine le dimanche à partir de 19 h.",
  },

  known: {
    title: "Tous les appareils",
    back: "Retour aux réglages",
    connectedTitle: "Connectés",
    awayTitle: "Appareils non connectés",
    awaySection: "Non connectés",
    navDescription: "Connectés ou non, avec leur dernière batterie connue",
    navMore: (n: number) =>
      `Et ${n} autre${n > 1 ? "s" : ""} non connecté${n > 1 ? "s" : ""}, à retrouver ou oublier`,
    /** « 2 connectés, 3 non connectés » sous le titre de l'écran. */
    presence: (connected: number, away: number) => {
      const c =
        connected === 0
          ? "Aucun connecté"
          : connected === 1
            ? "1 connecté"
            : `${connected} connectés`;
      if (away === 0) return c;
      return `${c}, ${away} non connecté${away > 1 ? "s" : ""}`;
    },
    emptyTitle: "Aucun appareil pour l'instant",
    emptyBody:
      "Dès qu'un casque, une souris ou une manette est détecté, BatteryStack s'en souvient et l'affiche ici, même quand il est éteint.",
    noneConnected:
      "Aucun appareil connecté. Allume-le ou branche son dongle, il passe ici à la prochaine lecture.",
    note: "La batterie affichée est la dernière lue. Un appareil oublié revient tout seul s'il est de nouveau détecté.",
    away: (seen: string) => `Non connecté · vu ${seen}`,
    lastKnown: (n: number) => `Dernière batterie connue : ${n} pour cent`,
    forgetQuestion: "Oublier ?",
    forgetGroup: (name: string) => `Oublier ${name} ?`,
    cancel: "Annuler",
    forget: "Oublier",
    forgetTitle: "Oublier cet appareil",
    forgetLabel: (name: string) => `Oublier ${name}`,
    /** Depuis quand on n'a plus vu l'appareil (voir `seenAgo` dans known.ts). */
    seen: {
      now: "à l'instant",
      minutes: (n: number) => `il y a ${n} min`,
      hours: (n: number) => `il y a ${n} h`,
      yesterday: (time: string) => `hier à ${time}`,
      weekday: (day: string, time: string) => `${day} à ${time}`,
      date: (date: string) => `le ${date}`,
    },
  },


  report: {
    section: "Contribuer",
    title: "Un appareil manque à l'appel ?",
    body: "BatteryStack apprend de nouvelles marques grâce à ceux qui l'utilisent. Cherche les appareils branchés qu'il ne sait pas encore lire, puis envoie leurs identifiants en un clic.",
    tip: "Allume l'appareil et branche son dongle avant de chercher.",
    scan: "Chercher",
    scanning: "Recherche…",
    rescan: "Chercher à nouveau",
    /** Sous le titre une fois la recherche faite. */
    found: (n: number) =>
      n === 0
        ? "Aucun appareil à signaler"
        : n === 1
          ? "1 appareil non reconnu"
          : `${n} appareils non reconnus`,
    noneLikely:
      "Rien à signaler : tout ce qui ressemble à un casque, une souris ou une manette est déjà reconnu.",
    showAll: "Montrer tous les périphériques USB",
    showAllDescription: (n: number) =>
      `${n} de plus : webcams, claviers filaires… Utile si ta marque est peu connue.`,
    listLabel: "Appareils non reconnus",
    report: "Signaler",
    reportLabel: (name: string) => `Signaler ${name}`,
    consentTitle: "Voici exactement ce qui sera envoyé",
    ticket: "Nouvelle issue · FreeZe060/BatteryStack",
    promises: [
      "Seulement ce que le fabricant a gravé dans l'appareil : aucun numéro de série, nom d'utilisateur ni fichier.",
      "La page s'ouvre sur GitHub : tu relis, tu complètes, et c'est toi qui l'envoies avec ton compte.",
      "La demande est publique, pour que n'importe quel contributeur puisse ajouter l'appareil.",
    ],
    open: "Ouvrir sur GitHub",
    cancel: "Annuler",
    sent: "Ouvert dans ton navigateur. Merci !",
    reopen: "Rouvrir",
    openFailed: "Le navigateur ne s'est pas ouvert.",
    scanFailed: "La recherche n'a pas abouti.",
    emptyLink: "Ton appareil n'est pas reconnu ? Signale-le",
  },
  diagnostic: {
    title: "Diagnostic",
    navDescription: "Décrochages, temps de réponse et conseils pour tes dongles",
    /** Sous le titre : « Mesuré depuis 14:02 ». */
    since: (time: string) => `Mesuré depuis ${time}`,
    rerun: "Analyser",
    loading: "Analyse…",
    failed: "Le diagnostic n'a pas pu être lu.",
    adviceSection: "Conseils",
    linksSection: "Qualité de connexion",
    verdict: {
      learning: "Analyse en cours",
      good: "Connexion stable",
      fair: "Connexion instable",
      poor: "Connexion fragile",
    },
    /** Pastille à droite de chaque appareil. */
    quality: {
      learning: "Analyse…",
      good: "Stable",
      fair: "Instable",
      poor: "Fragile",
    },
    verdictLearning: "Encore quelques lectures et BatteryStack pourra juger tes connexions.",
    verdictGood: (n: number): string =>
      n === 1
        ? "Ton appareil répond vite et sans coupure."
        : "Tes appareils répondent vite et sans coupure.",
    /** « HyperX Cloud Alpha : 2 décrochages en 24 h ». */
    verdictDrops: (name: string, n: number) =>
      `${name} : ${n} décrochage${n > 1 ? "s" : ""} en 24 h`,
    verdictSlow: (name: string) => `${name} répond plus lentement que d'habitude`,
    verdictJitter: (name: string) => `${name} répond de façon irrégulière`,
    response: (ms: number) => `Réponse ${ms} ms`,
    usual: (ms: number) => `d'habitude ${ms} ms`,
    drops: (n: number) =>
      n === 0 ? "Aucun décrochage en 24 h" : `${n} décrochage${n > 1 ? "s" : ""} en 24 h`,
    /** Quand a eu lieu le dernier décrochage : « il y a 7 min ». */
    lastDrop: (ago: string) => ago,
    jittery: "Réponses irrégulières",
    untimed: "Lu par Windows, pas de temps de réponse",
    away: "Non connecté pour l'instant",
    chartLabel: (name: string, median: number) =>
      `Temps de réponse de ${name} sur la dernière heure, ${median} ms en moyenne`,
    wifi: {
      ghz24: (channel: number) => `Wi-Fi 2,4 GHz · canal ${channel}`,
      ghz5: (channel: number) => `Wi-Fi 5 GHz · canal ${channel}`,
      unknown: (channel: number) => `Wi-Fi · canal ${channel}`,
      none: "Pas de Wi-Fi",
      hint24: "Même bande que tes dongles",
    },
    advice: {
      wifi24: {
        title: (many: boolean): string =>
          many
            ? "Rapproche tes dongles, ton Wi-Fi 2,4 GHz les brouille"
            : "Rapproche le dongle, ton Wi-Fi 2,4 GHz le brouille",
        body: (names: string, channel: number) =>
          `${names} perd le contact ou répond lentement. Ton PC est connecté en Wi-Fi 2,4 GHz (canal ${channel}) : la même bande que le dongle, juste à côté.`,
        steps: [
          "Branche le dongle sur la rallonge fournie et pose-la sur le bureau, à moins de 30 cm de l'appareil.",
          "Connecte le PC en 5 GHz (souvent un réseau à part dans la liste Wi-Fi) ou en câble Ethernet.",
          "Éloigne la box et les autres appareils 2,4 GHz du dongle.",
        ],
      },
      closer: {
        title: (many: boolean): string => (many ? "Rapproche tes dongles" : "Rapproche le dongle"),
        bodyDrops: (names: string) =>
          `${names} a perdu le contact alors que tu utilisais le PC. Le plus souvent, le dongle est trop loin ou caché derrière le boîtier.`,
        bodySlow: (names: string) =>
          `${names} met plus de temps que d'habitude à répondre : le signal passe mal entre le dongle et l'appareil.`,
        steps: [
          "Branche le dongle sur la rallonge fournie et pose-la sur le bureau, à moins de 30 cm, sans obstacle.",
          "Évite l'arrière de la tour : le boîtier en métal bloque une partie du signal.",
          "Écarte-le des disques et câbles USB 3, qui émettent du bruit autour de 2,4 GHz.",
        ],
      },
      wifi24Calm: {
        title: "Ton Wi-Fi partage la bande de tes dongles",
        body: (channel: number) =>
          `Le PC utilise le Wi-Fi 2,4 GHz (canal ${channel}). Tout va bien pour l'instant ; si un appareil se met à décrocher, passe le PC en 5 GHz.`,
      },
      stable: {
        title: "Rien à corriger",
        body: "Aucun décrochage et des temps de réponse réguliers : tes dongles sont bien placés.",
      },
      learning: {
        title: "Laisse tourner un peu",
        body: "Le diagnostic s'appuie sur les lectures de batterie. Allume tes appareils et utilise-les quelques minutes : chaque lecture ajoute une mesure.",
      },
    },
    note: "Mesuré depuis le lancement de BatteryStack avec les lectures de batterie habituelles : rien de plus n'est envoyé à tes appareils. Un décrochage, c'est un appareil qui ne répond plus pendant que tu utilises le PC, puis revient peu après.",
  },
  summary: {
    title: "Batteries",
    toCharge: (name: string) => `${name} à recharger`,
    readAt: (time: string) => `Lues à ${time}`,
    statusCharged: "Chargé, à débrancher",
    statusCharging: "En charge",
    statusLow: "À recharger",
    openSettings: "Ouvrir les réglages",
    escToClose: "Échap pour fermer",
  },
};

export type Messages = typeof fr;

const en: Messages = {
  locale: "en-US",
  percent: (n) => `${n}%`,

  duration: (minutes) => {
    const d = Math.floor(minutes / 1440);
    const h = Math.floor((minutes % 1440) / 60);
    const m = minutes % 60;
    if (d > 0) return h > 0 ? `${d}d ${h}h` : `${d}d`;
    if (h === 0) return `${m} min`;
    return m === 0 ? `${h}h` : `${h}h ${String(m).padStart(2, "0")}m`;
  },

  estimate: {
    left: (d) => `≈ ${d} left`,
    pace: "at your pace",
    lowLeft: (d) => `Only ≈ ${d} left, charge it`,
    full: (d) => `Full in ≈ ${d}`,
    chargingFull: (d) => `Charging, full in ≈ ${d}`,
    hint: "Based on how you used it over the last few days, recent days counting most.",
  },

  loading: "Loading…",
  refresh: "Refresh",
  saveFailed: "The setting wasn't saved.",
  summaryLine: (count, time) => {
    const devices = count === 0 ? "No devices" : count === 1 ? "1 device" : `${count} devices`;
    return time ? `${devices}, read at ${time}` : devices;
  },

  sections: {
    devices: "Devices",
    week: "This week",
    history: "Last 7 days",
    health: "Battery health",
    energy: "Energy report",
    alerts: "Alerts",
    display: "Display",
    general: "General",
  },

  empty: {
    title: "No devices found",
    noneConnected: "No device connected",
    body: "Turn on your headset or mouse and check that its dongle is plugged in. A Bluetooth device must show its battery in Settings > Bluetooth & devices.",
    short: "Turn it on or plug in its dongle.",
  },

  threshold: {
    title: "Low battery level",
    description: "For devices without their own level. Set a device's level from its card.",
  },
  notify: {
    title: "Windows notification",
    description: "Lets you know when a device drops below the level.",
  },
  fullCharge: {
    title: "Fully charged",
    label: "Fully charged notification",
    description: "Lets you know when a charging device reaches 100%, so you can unplug it.",
  },
  gameMode: {
    title: "Game mode",
    description:
      "No notifications during a full-screen game, video or presentation. They arrive when you leave, grouped into one.",
  },
  widget: {
    title: "Taskbar widget",
    description:
      "One pill per device, left of the clock, instead of one icon per device in the notification area.",
  },
  language: {
    title: "Language",
    auto: (current) => `Follows the Windows language, currently ${current}.`,
    forced: "Set here, whatever the Windows language is.",
    autoOption: "Windows",
    names: { fr: "French", en: "English" },
  },
  interval: {
    title: "Reading frequency",
    description: "The less often, the less power the app uses.",
    options: { 30: "30 seconds", 60: "1 minute", 300: "5 minutes", 900: "15 minutes" },
  },
  shortcut: {
    title: "Battery summary",
    description:
      "This shortcut shows every battery at once, from anywhere. Backspace turns it off.",
    recordingLabel: "Press the keys you want, Esc to cancel",
    currentLabel: (value) => `Current shortcut: ${value || "none"}. Activate to change it`,
    recording: "Press the keys…",
    none: "None",
    keycapsLabel: (shortcut) => `Shortcut ${shortcut}`,
  },
  autostart: "Start with Windows",

  kinds: {
    headset: "Headset",
    mouse: "Mouse",
    keyboard: "Keyboard",
    controller: "Controller",
    other: "Device",
  },
  sources: {
    bluetooth: "Bluetooth",
    razer: "Razer dongle",
    hyperx: "HyperX dongle",
    demo: "demo",
  },

  device: {
    charging: "Charging",
    charged: "Charged, you can unplug it",
    low: "Low battery, needs charging",
    percentLabel: (n) => `${n} percent`,
    thresholdLabel: (name) => `Alert level for ${name}`,
    alreadyBelow: "Already below this level: the alert goes off at the next reading.",
    pointsLeft: (n) => `${n} point${n > 1 ? "s" : ""} left before the alert.`,
    reset: (n) => `Reset to ${n}%`,
    alertRow: "Low battery alert",
    done: "Done",
    below: (n, isDefault) => `Below ${n}%${isDefault ? " (default)" : ""}`,
    trayRow: "Icon in the notification area",
    trayLabel: (name) => `Show ${name} in the notification area`,
  },

  history: {
    empty:
      "The chart shows up after a few readings. BatteryStack keeps the last 7 days of each device, without sending anything anywhere.",
    tabs: "Device",
    charging: ", charging",
    runtime: "Battery life in use",
    toMeasure: "Not measured yet",
    charges: "Charges",
    none: "None",
    wear: "Wear",
    faster: (n) => `Drains ${n}% faster`,
    slower: "Lasts longer",
    stable: "Stable",
    tooEarly: "Too early to tell",
    hours: (hours) => {
      if (hours < 1) return "under 1 h";
      if (hours < 24) return `${Math.round(hours)} h`;
      const days = Math.floor(hours / 24);
      const rest = Math.round(hours - days * 24);
      return rest === 0 ? `${days} d` : `${days} d ${rest} h`;
    },
  },

  health: {
    empty:
      "Health is measured over months: BatteryStack tracks how long each battery lasts on a charge and tells you when it starts to wear out.",
    note: "Real runtime per full charge, measured every month. How you use it matters too (lighting, polling rate): this is an estimate.",
    measuring: "Measuring, it needs a few hours of use this month",
    firstMonth: (h) => `Lasts ${h} per charge, health shows from the 2nd month`,
    versus: (now, best) => `Lasts ${now} per charge, ${best} at best`,
    pending: "Measuring",
    grades: { new: "Like new", good: "Good", tired: "Tired", worn: "Worn" },
    scoreLabel: (n) => `Health ${n} percent`,
    chartLabel: (name) => `${name} runtime per charge, month by month`,
    barTitle: (month, h, used) => `${month}: ${h} per charge (${used} h of use measured)`,
    barPending: (month) => `${month}: not enough use yet`,
  },

  energy: {
    empty:
      "The report fills in with every charge: how often you plug your devices in, the electricity it takes and what your habits do to their battery.",
    kwh: (wh) => {
      const kwh = wh / 1000;
      const digits = kwh >= 1 ? 2 : kwh >= 0.1 ? 3 : 4;
      return `${kwh.toLocaleString("en-US", { maximumFractionDigits: digits, minimumFractionDigits: Math.min(digits, 2) })} kWh`;
    },
    wh: (wh) => `${wh.toLocaleString("en-US", { maximumFractionDigits: wh < 10 ? 1 : 0 })} Wh`,
    yearLabel: (n) => (n <= 1 ? "drawn from the wall this month" : `drawn from the wall over ${n} months`),
    phones: (n) =>
      n < 1
        ? "Less than a single smartphone charge"
        : `As much as ${Math.round(n)} smartphone charge${Math.round(n) > 1 ? "s" : ""}`,
    chartLabel: "Charges of all devices, month by month",
    barTitle: (month, n, wh) => `${month}: ${n} charge${n === 1 ? "" : "s"}, ${wh}`,
    perMonth: (n) => {
      const r = n < 10 ? Math.round(n * 10) / 10 : Math.round(n);
      return `${r.toLocaleString("en-US")} charge${r === 1 ? "" : "s"} a month`;
    },
    whPerMonth: (wh) => `${wh} a month`,
    thisMonth: (n) => `${n} charge${n === 1 ? "" : "s"} this month`,
    measuring: "Averages after a week of measurements",
    deep: "Plugged in below 10%",
    deepValue: (share) => `${Math.round(share * 100)}% of charges`,
    full: "Left plugged in at 100%",
    fullValue: (h) => (h < 0.25 ? "Almost never" : `${h < 10 ? h.toLocaleString("en-US", { maximumFractionDigits: 1 }) : Math.round(h)} h per charge`),
    life: "Estimated lifespan",
    lifeTitle: (years, ideal) => `${years} at this pace, ${ideal} with ideal habits`,
    years: (y) => {
      if (y >= 20) return "20 years or more";
      if (y < 1) return `${Math.max(1, Math.round(y * 12))} months`;
      const r = Math.round(y * 10) / 10;
      return `${r.toLocaleString("en-US")} year${r === 1 ? "" : "s"}`;
    },
    lost: (months) =>
      months < 1 ? "Your habits already go easy on the battery" : `Your habits cost it about ${months} months`,
    tipDeep: "Plug it in around 20% instead of when it's empty: deep discharges wear lithium out.",
    tipFull: "Unplug it once it's full: hours at 100% wear the battery.",
    tipGood: "Good habits: keep plugging it in before it's empty and unplugging it once it's full.",
    noCharge: "No charge measured yet",
    note: (capacity) =>
      `Estimates: the exact battery capacity isn't known, so BatteryStack uses a typical device's (${capacity}) and 85% charging efficiency. Lifespan counts 500 full cycles before losing 20% of capacity.`,
    capacityOf: (kind, wh) => `${kind} ${wh}`,
    kinds: { headset: "headset", mouse: "mouse", keyboard: "keyboard", controller: "controller", other: "other" },
  },

  week: {
    empty:
      "Your first recap shows up after a few hours of use: play time, runtime per charge and charges over the week.",
    usedLabel: "of use over 7 days",
    hours: (h) => (h < 1 ? "< 1 h" : `${Math.round(h)} h`),
    dailyLabel: (name) => `${name} hours of use, day by day`,
    dayTitle: (day, h) => `${day}: ${h}`,
    on: (h) => `${h} of use`,
    days: (d) => {
      const r = Math.round(d * 10) / 10;
      const n = Number.isInteger(r) ? String(r) : r.toFixed(1);
      return `${n} day${r === 1 ? "" : "s"}`;
    },
    perCharge: "per charge",
    toMeasure: "measuring",
    charges: (n) => (n === 0 ? "no charge" : n === 1 ? "1 charge" : `${n} charges`),
    toggle: "Sunday evening recap",
    toggleDescription: "A notification sums up your week on Sunday from 7 pm.",
  },

  known: {
    title: "All devices",
    back: "Back to settings",
    connectedTitle: "Connected",
    awayTitle: "Devices not connected",
    awaySection: "Not connected",
    navDescription: "Connected or not, with their last known battery",
    navMore: (n) => `And ${n} more not connected, to find or forget`,
    presence: (connected, away) => {
      const c = connected === 0 ? "None connected" : `${connected} connected`;
      return away === 0 ? c : `${c}, ${away} not connected`;
    },
    emptyTitle: "No devices yet",
    emptyBody:
      "As soon as a headset, mouse or controller is found, BatteryStack remembers it and shows it here, even when it's off.",
    noneConnected:
      "No device connected. Turn it on or plug in its dongle, it moves here at the next reading.",
    note: "The battery shown is the last one read. A forgotten device comes back on its own if it's found again.",
    away: (seen) => `Not connected · seen ${seen}`,
    lastKnown: (n) => `Last known battery: ${n} percent`,
    forgetQuestion: "Forget?",
    forgetGroup: (name) => `Forget ${name}?`,
    cancel: "Cancel",
    forget: "Forget",
    forgetTitle: "Forget this device",
    forgetLabel: (name) => `Forget ${name}`,
    seen: {
      now: "just now",
      minutes: (n) => `${n} min ago`,
      hours: (n) => `${n} h ago`,
      yesterday: (time) => `yesterday at ${time}`,
      weekday: (day, time) => `${day} at ${time}`,
      date: (date) => `on ${date}`,
    },
  },


  report: {
    section: "Contribute",
    title: "Missing a device?",
    body: "BatteryStack learns new brands from the people who use it. Look for plugged-in devices it can't read yet, then send their IDs in one click.",
    tip: "Turn the device on and plug in its dongle before you look.",
    scan: "Look for devices",
    scanning: "Looking…",
    rescan: "Look again",
    found: (n) =>
      n === 0 ? "Nothing to report" : n === 1 ? "1 unrecognized device" : `${n} unrecognized devices`,
    noneLikely:
      "Nothing to report: everything that looks like a headset, mouse or controller is already supported.",
    showAll: "Show every USB device",
    showAllDescription: (n) =>
      `${n} more: webcams, wired keyboards… Useful if your brand is less known.`,
    listLabel: "Unrecognized devices",
    report: "Report",
    reportLabel: (name) => `Report ${name}`,
    consentTitle: "Here's exactly what will be sent",
    ticket: "New issue · FreeZe060/BatteryStack",
    promises: [
      "Only what the manufacturer built into the device: no serial number, user name or file.",
      "The page opens on GitHub: you check it, add to it, and send it yourself with your account.",
      "The request is public, so any contributor can add the device.",
    ],
    open: "Open on GitHub",
    cancel: "Cancel",
    sent: "Opened in your browser. Thank you!",
    reopen: "Reopen",
    openFailed: "The browser didn't open.",
    scanFailed: "The search didn't work.",
    emptyLink: "Device not recognized? Report it",
  },
  diagnostic: {
    title: "Diagnostics",
    navDescription: "Dropouts, response times and tips for your dongles",
    since: (time) => `Measured since ${time}`,
    rerun: "Analyze",
    loading: "Analyzing…",
    failed: "Diagnostics could not be read.",
    adviceSection: "Tips",
    linksSection: "Connection quality",
    verdict: {
      learning: "Analyzing",
      good: "Stable connection",
      fair: "Unstable connection",
      poor: "Weak connection",
    },
    quality: {
      learning: "Analyzing…",
      good: "Stable",
      fair: "Unstable",
      poor: "Weak",
    },
    verdictLearning: "A few more readings and BatteryStack will be able to judge your connections.",
    verdictGood: (n) =>
      n === 1
        ? "Your device answers quickly, with no dropouts."
        : "Your devices answer quickly, with no dropouts.",
    verdictDrops: (name, n) => `${name}: ${n} dropout${n > 1 ? "s" : ""} in 24 h`,
    verdictSlow: (name) => `${name} answers more slowly than usual`,
    verdictJitter: (name) => `${name} answers irregularly`,
    response: (ms) => `${ms} ms response`,
    usual: (ms) => `usually ${ms} ms`,
    drops: (n) => (n === 0 ? "No dropouts in 24 h" : `${n} dropout${n > 1 ? "s" : ""} in 24 h`),
    lastDrop: (ago) => ago,
    jittery: "Irregular responses",
    untimed: "Read by Windows, no response time",
    away: "Not connected right now",
    chartLabel: (name, median) =>
      `Response time of ${name} over the last hour, ${median} ms on average`,
    wifi: {
      ghz24: (channel) => `2.4 GHz Wi-Fi · channel ${channel}`,
      ghz5: (channel) => `5 GHz Wi-Fi · channel ${channel}`,
      unknown: (channel) => `Wi-Fi · channel ${channel}`,
      none: "No Wi-Fi",
      hint24: "Same band as your dongles",
    },
    advice: {
      wifi24: {
        title: (many) =>
          many
            ? "Move your dongles closer, your 2.4 GHz Wi-Fi is jamming them"
            : "Move the dongle closer, your 2.4 GHz Wi-Fi is jamming it",
        body: (names, channel) =>
          `${names} loses contact or answers slowly. Your PC is on 2.4 GHz Wi-Fi (channel ${channel}): the same band as the dongle, right next to it.`,
        steps: [
          "Plug the dongle into the supplied extension and put it on the desk, within 30 cm (1 ft) of the device.",
          "Connect the PC over 5 GHz (often a separate network in the Wi-Fi list) or an Ethernet cable.",
          "Keep the router and other 2.4 GHz devices away from the dongle.",
        ],
      },
      closer: {
        title: (many) => (many ? "Move your dongles closer" : "Move the dongle closer"),
        bodyDrops: (names) =>
          `${names} lost contact while you were using the PC. Most of the time, the dongle is too far away or hidden behind the case.`,
        bodySlow: (names) =>
          `${names} takes longer than usual to answer: the signal struggles between the dongle and the device.`,
        steps: [
          "Plug the dongle into the supplied extension and put it on the desk, within 30 cm (1 ft), with nothing in between.",
          "Avoid the back of the tower: the metal case blocks part of the signal.",
          "Keep it away from USB 3 drives and cables, which emit noise around 2.4 GHz.",
        ],
      },
      wifi24Calm: {
        title: "Your Wi-Fi shares your dongles' band",
        body: (channel) =>
          `The PC is on 2.4 GHz Wi-Fi (channel ${channel}). All good for now; if a device starts dropping out, switch the PC to 5 GHz.`,
      },
      stable: {
        title: "Nothing to fix",
        body: "No dropouts and steady response times: your dongles are well placed.",
      },
      learning: {
        title: "Give it a few minutes",
        body: "Diagnostics rely on battery readings. Turn your devices on and use them for a few minutes: each reading adds a measurement.",
      },
    },
    note: "Measured since BatteryStack started, from the usual battery readings: nothing extra is sent to your devices. A dropout is a device that stops answering while you are using the PC, then comes back shortly after.",
  },
  summary: {
    title: "Batteries",
    toCharge: (name) => `${name} needs charging`,
    readAt: (time) => `Read at ${time}`,
    statusCharged: "Charged, unplug it",
    statusCharging: "Charging",
    statusLow: "Needs charging",
    openSettings: "Open settings",
    escToClose: "Esc to close",
  },
};

export const MESSAGES: Record<Lang, Messages> = { fr, en };

/** Langue de secours avant la réponse de Rust (ou dans un simple navigateur). */
function browserLang(): Lang {
  return navigator.language.toLowerCase().startsWith("fr") ? "fr" : "en";
}

const LangContext = createContext<Lang>("fr");

/** Fournit la langue à toute la page et la suit quand elle change. */
export function LanguageProvider(props: { children: ReactNode }) {
  const [lang, setLang] = useState<Lang>(browserLang);
  useEffect(() => {
    invoke<Lang>("get_language")
      .then(setLang)
      .catch(() => {});
    const unlisten = listen<Lang>("language-changed", (event) => setLang(event.payload));
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  return createElement(LangContext.Provider, { value: lang }, props.children);
}

/** Langue active : `"fr"` ou `"en"`. */
export const useLang = () => useContext(LangContext);

/** Textes dans la langue active : `const t = useT(); t.refresh`. */
export const useT = () => MESSAGES[useLang()];
