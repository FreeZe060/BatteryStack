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
import type { BadgeId, DeviceKind, WidgetTheme } from "./api";

/** Un chiffre après la virgule, sans « ,0 » : « 11,2 », « 6 ». */
function fmt1(v: number, sep = ","): string {
  const r = Math.round(v * 10) / 10;
  return Number.isInteger(r) ? String(r) : r.toFixed(1).replace(".", sep);
}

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
    records: "Records et badges",
    history: "Historique sur 7 jours",
    health: "Santé de la batterie",
    energy: "Bilan énergie",
    alerts: "Alertes",
    display: "Affichage",
    general: "Général",
    integrations: "Intégrations",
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
  anomaly: {
    title: "Décharge inhabituelle",
    label: "Notification de décharge inhabituelle",
    description:
      "Prévient quand un appareil se vide bien plus vite que d'habitude, avec la cause probable. Une fois par jour au plus.",
    /** Titre de l'encart sur la carte de l'appareil. */
    headline: (ratio: string) => `Se vide ${ratio}× plus vite que d'habitude`,
    rates: (now: string, usual: string) => `${now} %/h depuis 3 h, ${usual} %/h d'habitude`,
    likely: "Cause probable",
    causes: {
      battery: {
        title: "La batterie fatigue",
        body: "La jauge chute par à-coups ou l'autonomie a nettement baissé ces derniers mois.",
      },
      software: {
        title: "Firmware ou logiciel",
        body: "La hausse dure depuis plus d'un jour : une mise à jour (Synapse, NGENUITY…) a peut-être réactivé l'éclairage ou coupé la mise en veille.",
      },
      usage: {
        mouse: "Éclairage RGB à fond ou fréquence d'interrogation élevée (4000 Hz et plus).",
        headset: "Éclairage RGB, volume très fort ou réduction de bruit active.",
        other: "Éclairage RGB à fond ou usage plus intense que d'habitude.",
        title: "Usage plus intense",
      },
    },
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
  widgetTheme: {
    title: "Thème du widget",
    description:
      "Les couleurs des pastilles. Sous le seuil d'alerte, le chiffre reste rouge, quel que soit le thème.",
    names: {
      classic: "Classique",
      accent: "Accent Windows",
      neon: "Néon",
      mono: "Mono",
      wallpaper: "Fond d'écran",
    } as Record<WidgetTheme, string>,
    hints: {
      classic: "Vert, jaune ou rouge selon le niveau",
      accent: "La couleur choisie dans Windows",
      neon: "Couleurs vives qui brillent",
      mono: "Une seule couleur, tout en sobriété",
      wallpaper: "La teinte dominante de ton fond d'écran",
    } as Record<WidgetTheme, string>,
    /** Fond d'écran illisible (format inconnu, diaporama…). */
    wallpaperFallback: "Fond d'écran illisible : on prend l'accent",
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
  voice: {
    title: "Annonce vocale",
    description:
      "Ce raccourci fait dire à Windows le niveau de chaque batterie, sans quitter ton jeu. Réappuie pour couper.",
    listen: "Écouter",
    stop: "Arrêter",
    listenLabel: "Écouter l'annonce des batteries",
    stopLabel: "Arrêter l'annonce",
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
      "La courbe apparaît après quelques lectures. Voltine garde les 7 derniers jours de chaque appareil, sans rien envoyer nulle part.",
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
      "La santé se mesure au fil des mois : Voltine note combien de temps chaque batterie tient sur une charge et te prévient quand elle commence à s'user.",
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
    forecast: {
      /** « mars 2028 » est déjà formaté. */
      date: (month: string) => `Sous 70 % vers ${month}`,
      /** Compte à rebours court : « dans 15 mois », puis « dans 3 ans ». */
      within: (months: number) => {
        if (months <= 1) return "le mois prochain";
        if (months < 24) return `dans ${months} mois`;
        return `dans ${Math.round(months / 12)} ans`;
      },
      loss: (points: string) => `à ce rythme, −${points} points de santé par an`,
      far: "Pas sous 70 % avant 10 ans à ce rythme",
      stable: "Aucune usure mesurable pour l'instant",
      below: "Déjà sous 70 % de sa meilleure autonomie : fin de vie",
      belowHint: "Une batterie sous 70 % est dite en fin de vie par les fabricants.",
      waiting: "Prévision de fin de vie dès 3 mois mesurés",
      label: (name: string, text: string) => `Prévision pour ${name} : ${text}`,
    },
  },

  /** Garantie (voir src-tauri/src/warranty.rs et components/Warranty.tsx). */
  warranty: {
    title: "Garantie",
    add: "Ajouter la date d'achat",
    addHint: "pour être prévenu avant la fin si la batterie s'use trop vite",
    bought: "Date d'achat",
    duration: "Durée",
    months: (n: number) => (n % 12 === 0 ? (n === 12 ? "1 an" : `${n / 12} ans`) : `${n} mois`),
    legal: "2 ans, la garantie légale en Europe",
    save: "Enregistrer",
    cancel: "Annuler",
    remove: "Retirer",
    edit: "Modifier",
    until: (date: string) => `Garantie jusqu'au ${date}`,
    ended: (date: string) => `Garantie terminée le ${date}`,
    daysLeft: (days: number) => (days <= 1 ? "dernier jour" : `${days} j restants`),
    monthsLeft: (months: number) => `${months} mois restants`,
    unknown: "Usure évaluée dès que la santé est mesurée",
    normal: (health: number, expected: number) =>
      `Usure normale pour son âge : ${health} % de santé, ${expected} % attendus`,
    abnormal: (health: number, expected: number) =>
      `Usure anormale : ${health} % de santé, ${expected} % attendus à cet âge`,
    actNow: (date: string) => `Contacte le fabricant avant le ${date}, la batterie est couverte.`,
    willWarn: "Tu seras prévenu 60 jours avant la fin de la garantie.",
    invalid: "Date invalide",
    future: "La date d'achat est dans le futur",
    progressLabel: (percent: number) => `${percent} % de la garantie écoulés`,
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
      `Estimations : la capacité exacte des batteries n'est pas connue, Voltine prend celle d'un appareil typique (${capacity}) et un rendement de recharge de 85 %. La durée de vie compte 500 cycles complets avant de perdre 20 % de capacité.`,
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

  records: {
    empty:
      "Les records arrivent avec l'usage : plus longue autonomie sur une charge, jours d'affilée sans tomber à 0 %, et des badges à débloquer.",
    shelfLabel: "Badges",
    /** « 3 badges sur 5 ». */
    unlocked: (n: number, total: number) => `${n} badge${n > 1 ? "s" : ""} sur ${total}`,
    tiers: ["Bronze", "Argent", "Or"],
    locked: "À débloquer",
    done: "Débloqué",
    maxed: "Palier max atteint",
    next: (v: string) => `Objectif : ${v}`,
    by: (name: string) => `Avec ${name}`,
    progressLabel: (title: string, tier: string, value: string) => `${title}, ${tier}, ${value}`,
    badges: {
      streak: {
        title: "Jamais à plat",
        hint: "Jours d'affilée sans tomber à 0 %",
        value: (v: number) => `${Math.floor(v)} j sans 0 %`,
        goal: (v: number) => `${v} j`,
      },
      marathon: {
        title: "Marathon",
        hint: "Plus longue autonomie sur une seule charge",
        value: (v: number) => `${fmt1(v)} j sur une charge`,
        goal: (v: number) => `${v} j`,
      },
      faithful: {
        title: "Fidèle",
        hint: "Heures d'utilisation, tous appareils confondus",
        value: (v: number) => `${Math.floor(v)} h au total`,
        goal: (v: number) => `${v} h`,
      },
      zen: {
        title: "Recharge zen",
        hint: "Rechargé avant de passer sous 20 %, ta batterie te dit merci",
        value: (v: number) => (v < 2 ? `${v} recharge` : `${v} recharges`),
        goal: (v: number) => String(v),
      },
      closeCall: {
        title: "Sur le fil",
        hint: "Rechargé entre 2 et 5 %, juste avant la panne",
        value: (v: number) => (v === 0 ? "Pas encore" : v === 1 ? "1 sauvetage" : `${v} sauvetages`),
        goal: () => "1",
      },
    } as Record<
      BadgeId,
      { title: string; hint: string; value: (v: number) => string; goal: (v: number) => string }
    >,
    tracked: (days: number, charges: number) =>
      `Suivi depuis ${days < 1 ? "aujourd'hui" : `${Math.floor(days)} jour${days >= 2 ? "s" : ""}`}, ${
        charges === 0 ? "aucune recharge" : charges === 1 ? "1 recharge" : `${charges} recharges`
      }`,
    longest: "Plus longue charge",
    streak: "Sans tomber à 0 %",
    used: "Utilisation",
    days: (d: number) => {
      const n = Math.floor(d);
      return `${n} jour${n >= 2 ? "s" : ""}`;
    },
    longestUse: (h: string) => `${h} d'usage`,
    on: (date: string) => `le ${date}`,
    live: "en cours",
    liveTitle: "La charge en cours bat déjà le record",
    bestStreak: (d: string) => `record ${d}`,
    isBest: "c'est ton record",
    flats: (n: number) => (n === 1 ? "1 passage à 0 %" : `${n} passages à 0 %`),
    noRecord: "à mesurer",
    zen: (n: number) => (n < 2 ? `${n} recharge zen` : `${n} recharges zen`),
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
      "Dès qu'un casque, une souris ou une manette est détecté, Voltine s'en souvient et l'affiche ici, même quand il est éteint.",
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
    body: "Voltine apprend de nouvelles marques grâce à ceux qui l'utilisent. Cherche les appareils branchés qu'il ne sait pas encore lire, puis envoie leurs identifiants en un clic.",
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
    verdictLearning: "Encore quelques lectures et Voltine pourra juger tes connexions.",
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
    software: {
      section: "Logiciels des marques",
      none: "Aucun logiciel de marque ne tourne : rien ne gêne la lecture des batteries.",
      status: {
        blocking: (devices: string) => `Bloque peut-être ${devices}`,
        coexisting: (devices: string) => `Cohabite : la batterie de ${devices} est lue`,
        noDevice: "Aucun appareil de la marque branché",
      },
      pill: { blocking: "À vérifier", coexisting: "Cohabite", noDevice: "Sans effet" },
      note: "Les logiciels des marques parlent au même dongle que Voltine. La plupart cohabitent ; certains le gardent pour eux ou le questionnent en même temps.",
    },
    placement: {
      section: "Emplacement des dongles",
      none: "Aucun dongle branché que Voltine sait lire.",
      direct: "Directement sur le PC",
      onHub: (hub: string | null, count: number) =>
        `Sur ${hub ?? "un hub USB"}${count === 0 ? "" : ` avec ${count} autre${count > 1 ? "s" : ""} appareil${count > 1 ? "s" : ""}`}`,
      panel: {
        front: "en façade",
        back: "à l'arrière",
        side: "sur le côté",
        top: "sur le dessus",
        unknown: "",
      },
      pc: "PC",
      hub: "Hub",
      good: "Bien placé",
      bad: "À déplacer",
      note: "L'emplacement vient de Windows et du firmware du PC. Beaucoup de cartes mères ne disent pas si un port est en façade : dans ce cas, rien n'est affiché.",
    },
    advice: {
      placement: {
        crowdedHub: {
          title: "Ton dongle partage un hub chargé",
          body: (dongle: string, hub: string | null, count: number, heavy: string): string =>
            `${dongle} est branché sur ${hub ?? "un hub USB"} avec ${count} autre${count > 1 ? "s" : ""} appareil${count > 1 ? "s" : ""}${heavy ? `, dont ${heavy}, gourmand en débit` : ""}. Un hub chargé retarde ou coupe les réponses du dongle.`,
          steps: [
            "Branche le dongle directement sur le PC, avec la rallonge fournie pour le garder près de l'appareil.",
            "Laisse sur le hub ce qui ne craint rien : clavier filaire, chargeurs.",
            "Si tu gardes le hub, prends-en un alimenté par une prise.",
          ],
        },
        frontPanel: {
          title: "Ton dongle est branché en façade",
          body: (dongle: string) =>
            `${dongle} est sur un port en façade. Ces ports sont reliés à la carte mère par un long câble interne non blindé, plus sensible aux parasites et aux baisses de courant.`,
          steps: [
            "Branche-le à l'arrière, directement sur la carte mère.",
            "Ramène-le sur le bureau avec la rallonge fournie, près de l'appareil.",
          ],
        },
        nextToStorage: {
          title: "Un disque USB brouille peut-être ton dongle",
          body: (dongle: string, names: string) =>
            `${names} est branché sur le même hub que ${dongle}. Les disques USB 3 émettent du bruit autour de 2,4 GHz, la fréquence du dongle.`,
          steps: [
            "Branche le disque sur un autre port, loin du dongle.",
            "Ou éloigne le dongle d'au moins 20 cm avec sa rallonge.",
          ],
        },
      },
      software: {
        title: (name: string) => `${name} bloque peut-être la lecture`,
        body: (name: string, devices: string) =>
          `${devices} est branché, mais aucune batterie n'en sort pendant que ${name} tourne. Les deux interrogent le même dongle. À moins que l'appareil soit simplement éteint.`,
        steps: (name: string) => [
          `Quitte ${name} : clic droit sur son icône dans la zone de notification, puis Quitter.`,
          "Clique sur Analyser : si la batterie apparaît, c'était bien lui.",
          `Pour de bon, coupe le lancement de ${name} au démarrage et ouvre-le seulement pour régler ton appareil.`,
        ],
        tips: {
          synapse:
            "Synapse 4 laisse des processus RazerAppEngine en arrière-plan : vérifie dans le Gestionnaire des tâches qu'il n'en reste plus.",
          icue: "iCUE garde la main sur les appareils Corsair tant que son service tourne : quitte aussi « Corsair Service » si la batterie ne revient pas.",
          ghub: "G HUB relance son agent tout seul : quitte-le depuis la zone de notification plutôt que de fermer sa fenêtre.",
        } as Record<string, string>,
        startup: "Applis au démarrage",
        startupFailed: "Les Paramètres ne se sont pas ouverts.",
      },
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
    note: "Mesuré depuis le lancement de Voltine avec les lectures de batterie habituelles : rien de plus n'est envoyé à tes appareils. Un décrochage, c'est un appareil qui ne répond plus pendant que tu utilises le PC, puis revient peu après.",
  },
  integrations: {
    api: {
      title: "API locale",
      description:
        "D'autres outils lisent tes batteries : Rainmeter, Stream Deck, Home Assistant, un script. En lecture seule, rien ne peut être modifié.",
    },
    address: "Adresse",
    lanUrl: (url: string) => `Depuis le réseau : ${url}`,
    failed: (error: string) => `Pas démarrée : ${error}. Choisis un autre port.`,
    copy: "Copier",
    copied: "Copié",
    copyAddress: "Copier l'adresse",
    copyExample: "Copier l'exemple",
    port: {
      title: "Port",
      description: "Entre 1024 et 65535. Change-le si une autre appli utilise déjà celui-ci.",
    },
    lan: {
      title: "Réseau local",
      description:
        "Pour Home Assistant ou un autre appareil de la maison. Windows demandera d'autoriser Voltine dans le pare-feu, et chaque requête devra porter le jeton.",
    },
    token: {
      title: "Jeton",
      description: "Garde-le pour toi : il donne accès à tes batteries depuis le réseau.",
      show: "Afficher",
      hide: "Masquer",
      copy: "Copier le jeton",
      renew: "Nouveau jeton",
    },
    examples: {
      title: "Exemples prêts à copier",
      description: "Écrits avec tes appareils : colle-les tels quels.",
    },
    tools: {
      rainmeter: "Rainmeter",
      homeAssistant: "Home Assistant",
      streamDeck: "Stream Deck",
      script: "Script",
    },
    notes: {
      rainmeter: "Colle-le dans Voltine.ini, puis Actualiser tout dans Rainmeter",
      homeAssistant: "À ajouter dans configuration.yaml",
      homeAssistantLocal: "Home Assistant est sur un autre appareil ? Active d'abord Réseau local",
      streamDeck: "Avec le plugin Voltine (joint à chaque Release), rien à copier",
      script: "Dans PowerShell, ou tout outil qui sait lire une adresse web",
    },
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
  /** Écran « Comparer » : autonomie réelle mesurée par les utilisateurs. */
  compare: {
    title: "Autonomie réelle",
    /** Toujours en heures, pour comparer d'un coup d'œil : « 7,5 h », « 72 h ». */
    hours: (h: number) => (h < 10 ? `${h.toFixed(1).replace(".", ",")} h` : `${Math.round(h)} h`),
    navTitle: "Comparer avec les autres utilisateurs",
    navDescription: "L'autonomie mesurée chez eux, modèle par modèle, pour choisir ton prochain appareil",
    back: "Retour aux réglages",
    subtitle: (people: number, models: number) =>
      people === 0
        ? "Mesurée par les utilisateurs de Voltine"
        : `Mesurée chez ${people} utilisateur${people > 1 ? "s" : ""}, ${models} modèle${models > 1 ? "s" : ""}`,
    loadingSubtitle: "Chargement de la base…",
    mineTitle: "Tes appareils",
    mineEmpty:
      "Aucune autonomie mesurée pour l'instant. Après quelques heures d'usage sur batterie ce mois-ci, tu pourras partager la tienne.",
    you: "toi",
    yourHours: (h: string) => `Tient ${h} par charge chez toi`,
    measuring: "En cours de mesure, il faut quelques heures d'usage sur batterie",
    medianOf: (h: string, n: number) => `Médiane ${h} chez ${n} utilisateur${n > 1 ? "s" : ""}`,
    notInBase: "Personne n'a encore partagé ce modèle : la première mesure sera la tienne.",
    share: "Partager ma mesure",
    shareAgain: "Partager à nouveau",
    shared: (date: string) => `Partagée le ${date}`,
    shareOpened: "Ton navigateur s'ouvre : vérifie le nom du modèle puis envoie l'issue.",
    shareFailed: "Le partage n'a pas pu s'ouvrir.",
    shareHint:
      "Le partage ouvre une issue GitHub préremplie que tu envoies toi-même : modèle, type et autonomie par charge. Ni numéro de série, ni date, ni historique.",
    findTitle: "Trouver un appareil",
    searchLabel: "Rechercher un modèle",
    searchPlaceholder: "Rechercher un modèle, une marque…",
    all: "Tous",
    kindsPlural: {
      headset: "Casques",
      mouse: "Souris",
      keyboard: "Claviers",
      controller: "Manettes",
      other: "Autres",
    } as Record<DeviceKind, string>,
    perCharge: "par charge",
    reports: (n: number) => `${n} mesure${n > 1 ? "s" : ""}`,
    health: (n: number) => `santé ${n} %`,
    few: "peu de mesures",
    yours: "à toi",
    rangeLabel: (name: string, median: string, low: string, high: string, n: number) =>
      `${name} : médiane ${median} par charge, la moitié des utilisateurs entre ${low} et ${high}, ${n} mesure${n > 1 ? "s" : ""}`,
    rangeTitle: (low: string, high: string) => `La moitié des utilisateurs : entre ${low} et ${high}`,
    noMatch: (q: string) => `Aucun modèle ne correspond à « ${q} ».`,
    showMore: (n: number) => `Voir ${n} modèle${n > 1 ? "s" : ""} de plus`,
    emptyTitle: "La base démarre",
    emptyBody:
      "Personne n'a encore partagé d'autonomie. Partage la tienne plus haut : chaque mesure aide quelqu'un à choisir son prochain casque ou sa prochaine souris.",
    errorTitle: "Base injoignable",
    errorBody: "Vérifie ta connexion internet, puis réessaie.",
    retry: "Réessayer",
    offline: (date: string) => `Hors ligne : base du ${date}`,
    updated: (date: string) => `Mise à jour le ${date}`,
    note:
      "Autonomie par charge complète, mesurée par Voltine sur les trois derniers mois de chaque utilisateur. L'éclairage, la fréquence et le volume changent beaucoup le résultat : la barre montre l'écart entre utilisateurs. Une mesure par personne et par modèle. Aussi sur freeze060.github.io/Voltine/battery-life.",
  },

  /** Pop-up qui s'ouvre au survol d'une pastille du widget. */
  peek: {
    lastHours: "6 dernières heures",
    now: "maintenant",
    noCurve: "La courbe apparaîtra après quelques lectures.",
    micTitle: "Micro",
    micOn: "Activé",
    micOff: "Coupé partout",
    muteAll: "Couper",
    unmuteAll: "Réactiver",
    noMic: "Aucun micro détecté",
    apps: "Applis qui ont le micro",
    noApps: "Aucune appli n'utilise le micro.",
    listening: "Écoute",
    open: "Micro ouvert",
    mutedApp: "Coupé",
    silenced: "Silence",
    muteApp: (name: string) => `Couper le micro pour ${name}`,
    unmuteApp: (name: string) => `Réactiver le micro pour ${name}`,
    mutedHint: "Les applis reçoivent du silence.",
    dpiTitle: "Sensibilité",
    dpiNow: (dpi: string) => `${dpi} DPI en ce moment`,
    dpiUnknown: "Souris endormie : bouge-la pour lire sa sensibilité",
    dpiStage: (dpi: string) => `Passer à ${dpi} DPI`,
    headsetTitle: "Casque",
    sidetone: "Retour de voix",
    sidetoneHint: "T'entendre quand tu parles",
    sidetoneLevel: "Volume du retour de voix",
    autoOff: "Extinction auto",
    autoOffHint: "Après ce délai sans son",
    never: "Jamais",
    minutes: (n: number) => `${n} min`,
    voicePrompts: "Annonces vocales",
    voicePromptsHint: "« Micro coupé », « Batterie faible »…",
    emptyAt: "Vide vers",
    fullAt: "Plein vers",
    perCharge: "Par charge",
    health: "Santé",
    thisWeek: "Cette semaine",
    /** « 6 h », « 3,2 j » : autonomie d'une charge, heures au départ. */
    hoursOrDays: (hours: number) =>
      hours >= 48
        ? `${(hours / 24).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} j`
        : `${Math.round(hours)} h`,
  },
  /** Alertes collectives de firmware (écran « Comparer » et réglages). */
  firmware: {
    sectionTitle: "Alertes firmware",
    settingTitle: "Alertes de la communauté",
    settingDescription:
      "Préviens-moi quand une version de firmware écourte l'autonomie de mes appareils chez les autres utilisateurs. Un fichier public est téléchargé une fois par jour, rien n'est envoyé.",
    upcomingTitle: (v: string) => `Attends avant la ${v}`,
    installedTitle: (v: string) => `Ta version ${v} écourte l'autonomie`,
    upcomingAdvice: (mine: string) =>
      `Reste sur la ${mine} pour l'instant : coupe la mise à jour automatique dans le logiciel de la marque. L'alerte disparaîtra quand une version corrigera le tir.`,
    installedAdvice: (before: string) =>
      before
        ? `Ta batterie n'y est pour rien. Une version plus récente, ou un retour à la ${before} si le logiciel de la marque le permet, devrait te rendre l'autonomie.`
        : "Ta batterie n'y est pour rien. Une version plus récente devrait te rendre l'autonomie.",
    drop: (p: number) => `−${p} %`,
    dropLabel: (p: number, from: string, to: string) =>
      `L'autonomie médiane passe de ${from} à ${to}, soit ${p} % de moins.`,
    versionLabel: (v: string) => `Version ${v}`,
    yours: "toi",
    evidence: (after: number, before: number) =>
      `${after} utilisateurs mesurés sur cette version, ${before} avant`,
    pairs: (n: number) =>
      n === 1 ? "1 a mesuré avant et après sa mise à jour" : `${n} ont mesuré avant et après leur mise à jour`,
    clear: "Aucune alerte de firmware pour tes appareils.",
    clearNever: "Les alertes de firmware arrivent au prochain téléchargement de la base.",
    off: "Alertes de firmware coupées dans les réglages.",
    disconnected: "non connecté",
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
    records: "Records and badges",
    history: "Last 7 days",
    health: "Battery health",
    energy: "Energy report",
    alerts: "Alerts",
    display: "Display",
    general: "General",
    integrations: "Integrations",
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
  anomaly: {
    title: "Unusual drain",
    label: "Unusual drain notification",
    description:
      "Lets you know when a device drains much faster than usual, with the likely cause. At most once a day.",
    headline: (ratio) => `Draining ${ratio}× faster than usual`,
    rates: (now, usual) => `${now}%/h for the last 3 h, ${usual}%/h usually`,
    likely: "Likely cause",
    causes: {
      battery: {
        title: "The battery is wearing out",
        body: "The gauge drops in jumps, or runtime has clearly gone down over the last months.",
      },
      software: {
        title: "Firmware or software",
        body: "It has lasted more than a day: an update (Synapse, NGENUITY…) may have turned lighting back on or disabled sleep mode.",
      },
      usage: {
        mouse: "RGB lighting at full or a high polling rate (4000 Hz and up).",
        headset: "RGB lighting, very loud volume or active noise cancelling.",
        other: "RGB lighting at full or heavier use than usual.",
        title: "Heavier use",
      },
    },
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
  widgetTheme: {
    title: "Widget theme",
    description:
      "The colors of the pills. Below the alert threshold, the number stays red whatever the theme.",
    names: {
      classic: "Classic",
      accent: "Windows accent",
      neon: "Neon",
      mono: "Mono",
      wallpaper: "Wallpaper",
    },
    hints: {
      classic: "Green, yellow or red by level",
      accent: "The color picked in Windows",
      neon: "Bright colors that glow",
      mono: "One color, nothing more",
      wallpaper: "The main color of your wallpaper",
    },
    wallpaperFallback: "Wallpaper unreadable: using the accent",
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
  voice: {
    title: "Spoken battery levels",
    description:
      "This shortcut makes Windows read every battery level aloud, without leaving your game. Press again to stop.",
    listen: "Listen",
    stop: "Stop",
    listenLabel: "Listen to the battery levels",
    stopLabel: "Stop reading",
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
      "The chart shows up after a few readings. Voltine keeps the last 7 days of each device, without sending anything anywhere.",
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
      "Health is measured over months: Voltine tracks how long each battery lasts on a charge and tells you when it starts to wear out.",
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
    forecast: {
      date: (month) => `Below 70% around ${month}`,
      within: (months) => {
        if (months <= 1) return "next month";
        if (months < 24) return `in ${months} months`;
        return `in ${Math.round(months / 12)} years`;
      },
      loss: (points) => `at this pace, −${points} health points a year`,
      far: "Not below 70% within 10 years at this pace",
      stable: "No measurable wear so far",
      below: "Already below 70% of its best runtime: end of life",
      belowHint: "Manufacturers consider a battery below 70% to be at end of life.",
      waiting: "End-of-life forecast after 3 measured months",
      label: (name, text) => `Forecast for ${name}: ${text}`,
    },
  },

  warranty: {
    title: "Warranty",
    add: "Add purchase date",
    addHint: "to be warned before it ends if the battery wears out too fast",
    bought: "Purchase date",
    duration: "Length",
    months: (n) => (n % 12 === 0 ? (n === 12 ? "1 year" : `${n / 12} years`) : `${n} months`),
    legal: "2 years, the legal warranty in Europe",
    save: "Save",
    cancel: "Cancel",
    remove: "Remove",
    edit: "Edit",
    until: (date) => `Warranty until ${date}`,
    ended: (date) => `Warranty ended on ${date}`,
    daysLeft: (days) => (days <= 1 ? "last day" : `${days} days left`),
    monthsLeft: (months) => `${months} months left`,
    unknown: "Wear is assessed once health is measured",
    normal: (health, expected) => `Normal wear for its age: ${health}% health, ${expected}% expected`,
    abnormal: (health, expected) =>
      `Abnormal wear: ${health}% health, ${expected}% expected at this age`,
    actNow: (date) => `Contact the manufacturer before ${date}, the battery is covered.`,
    willWarn: "You'll be warned 60 days before the warranty ends.",
    invalid: "Invalid date",
    future: "The purchase date is in the future",
    progressLabel: (percent) => `${percent}% of the warranty elapsed`,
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
      `Estimates: the exact battery capacity isn't known, so Voltine uses a typical device's (${capacity}) and 85% charging efficiency. Lifespan counts 500 full cycles before losing 20% of capacity.`,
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

  records: {
    empty:
      "Records come with use: longest runtime on a charge, days in a row without hitting 0%, and badges to unlock.",
    shelfLabel: "Badges",
    unlocked: (n, total) => `${n} of ${total} badges`,
    tiers: ["Bronze", "Silver", "Gold"],
    locked: "Locked",
    done: "Unlocked",
    maxed: "Top tier reached",
    next: (v) => `Next: ${v}`,
    by: (name) => `With ${name}`,
    progressLabel: (title, tier, value) => `${title}, ${tier}, ${value}`,
    badges: {
      streak: {
        title: "Never flat",
        hint: "Days in a row without hitting 0%",
        value: (v) => `${Math.floor(v)} d without 0%`,
        goal: (v) => `${v} d`,
      },
      marathon: {
        title: "Marathon",
        hint: "Longest runtime on a single charge",
        value: (v) => `${fmt1(v, ".")} d on one charge`,
        goal: (v) => `${v} d`,
      },
      faithful: {
        title: "Loyal",
        hint: "Hours of use, all devices together",
        value: (v) => `${Math.floor(v)} h in total`,
        goal: (v) => `${v} h`,
      },
      zen: {
        title: "Zen charging",
        hint: "Charged before dropping under 20%, your battery says thanks",
        value: (v) => (v === 1 ? "1 charge" : `${v} charges`),
        goal: (v) => `${v} charges`,
      },
      closeCall: {
        title: "Close call",
        hint: "Charged between 2 and 5%, right before it died",
        value: (v) => (v === 0 ? "Not yet" : v === 1 ? "1 rescue" : `${v} rescues`),
        goal: () => "1",
      },
    },
    tracked: (days, charges) =>
      `Tracked ${days < 1 ? "since today" : `for ${Math.floor(days)} day${Math.floor(days) === 1 ? "" : "s"}`}, ${
        charges === 0 ? "no charge" : charges === 1 ? "1 charge" : `${charges} charges`
      }`,
    longest: "Longest charge",
    streak: "Without hitting 0%",
    used: "Use",
    days: (d) => {
      const n = Math.floor(d);
      return `${n} day${n === 1 ? "" : "s"}`;
    },
    longestUse: (h) => `${h} of use`,
    on: (date) => `on ${date}`,
    live: "ongoing",
    liveTitle: "The current charge already beats the record",
    bestStreak: (d) => `record ${d}`,
    isBest: "your record",
    flats: (n) => (n === 1 ? "hit 0% once" : `hit 0% ${n} times`),
    noRecord: "measuring",
    zen: (n) => (n === 1 ? "1 zen charge" : `${n} zen charges`),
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
      "As soon as a headset, mouse or controller is found, Voltine remembers it and shows it here, even when it's off.",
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
    body: "Voltine learns new brands from the people who use it. Look for plugged-in devices it can't read yet, then send their IDs in one click.",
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
    verdictLearning: "A few more readings and Voltine will be able to judge your connections.",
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
    software: {
      section: "Brand software",
      none: "No brand software is running: nothing gets in the way of battery readings.",
      status: {
        blocking: (devices) => `May be blocking ${devices}`,
        coexisting: (devices) => `Gets along: ${devices} battery is read`,
        noDevice: "No device of this brand plugged in",
      },
      pill: { blocking: "Check", coexisting: "Gets along", noDevice: "No effect" },
      note: "Brand software talks to the same dongle as Voltine. Most get along; some keep it to themselves or query it at the same time.",
    },
    placement: {
      section: "Dongle placement",
      none: "No dongle that Voltine can read is plugged in.",
      direct: "Plugged directly into the PC",
      onHub: (hub, count) =>
        `On ${hub ?? "a USB hub"}${count === 0 ? "" : ` with ${count} other device${count > 1 ? "s" : ""}`}`,
      panel: {
        front: "front panel",
        back: "back panel",
        side: "side",
        top: "top",
        unknown: "",
      },
      pc: "PC",
      hub: "Hub",
      good: "Well placed",
      bad: "Move it",
      note: "Placement comes from Windows and the PC firmware. Many motherboards don't say whether a port is on the front: nothing is shown then.",
    },
    advice: {
      placement: {
        crowdedHub: {
          title: "Your dongle shares a busy hub",
          body: (dongle, hub, count, heavy) =>
            `${dongle} is plugged into ${hub ?? "a USB hub"} with ${count} other device${count > 1 ? "s" : ""}${heavy ? `, including ${heavy}, which uses a lot of bandwidth` : ""}. A busy hub delays or drops the dongle's answers.`,
          steps: [
            "Plug the dongle directly into the PC, with the supplied extension to keep it close to the device.",
            "Leave on the hub what doesn't mind: wired keyboard, chargers.",
            "If you keep the hub, pick one with its own power supply.",
          ],
        },
        frontPanel: {
          title: "Your dongle is on the front panel",
          body: (dongle) =>
            `${dongle} is on a front-panel port. These ports reach the motherboard through a long unshielded internal cable, more sensitive to interference and power dips.`,
          steps: [
            "Plug it into the back, directly on the motherboard.",
            "Bring it back onto the desk with the supplied extension, close to the device.",
          ],
        },
        nextToStorage: {
          title: "A USB drive may be jamming your dongle",
          body: (dongle, names) =>
            `${names} is plugged into the same hub as ${dongle}. USB 3 drives emit noise around 2.4 GHz, the dongle's frequency.`,
          steps: [
            "Plug the drive into another port, away from the dongle.",
            "Or move the dongle at least 20 cm (8 in) away with its extension.",
          ],
        },
      },
      software: {
        title: (name) => `${name} may be blocking the reading`,
        body: (name, devices) =>
          `${devices} is plugged in, but no battery comes out of it while ${name} is running. Both query the same dongle. Unless the device is simply off.`,
        steps: (name) => [
          `Quit ${name}: right-click its icon in the notification area, then Quit.`,
          "Click Analyze: if the battery shows up, that was it.",
          `For good, stop ${name} from starting with Windows and open it only to configure your device.`,
        ],
        tips: {
          synapse:
            "Synapse 4 leaves RazerAppEngine processes in the background: check Task Manager that none are left.",
          icue: "iCUE keeps hold of Corsair devices while its service runs: also quit \"Corsair Service\" if the battery doesn't come back.",
          ghub: "G HUB restarts its agent on its own: quit it from the notification area rather than closing its window.",
        },
        startup: "Startup apps",
        startupFailed: "Settings did not open.",
      },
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
    note: "Measured since Voltine started, from the usual battery readings: nothing extra is sent to your devices. A dropout is a device that stops answering while you are using the PC, then comes back shortly after.",
  },
  integrations: {
    api: {
      title: "Local API",
      description:
        "Let other tools read your batteries: Rainmeter, Stream Deck, Home Assistant, a script. Read-only, nothing can be changed.",
    },
    address: "Address",
    lanUrl: (url) => `From your network: ${url}`,
    failed: (error) => `Not started: ${error}. Pick another port.`,
    copy: "Copy",
    copied: "Copied",
    copyAddress: "Copy the address",
    copyExample: "Copy the example",
    port: {
      title: "Port",
      description: "Between 1024 and 65535. Change it if another app already uses this one.",
    },
    lan: {
      title: "Local network",
      description:
        "For Home Assistant or another device at home. Windows will ask you to allow Voltine through the firewall, and every request must carry the token.",
    },
    token: {
      title: "Token",
      description: "Keep it to yourself: it gives access to your batteries from the network.",
      show: "Show",
      hide: "Hide",
      copy: "Copy the token",
      renew: "New token",
    },
    examples: {
      title: "Ready-to-copy examples",
      description: "Written with your devices: paste them as they are.",
    },
    tools: {
      rainmeter: "Rainmeter",
      homeAssistant: "Home Assistant",
      streamDeck: "Stream Deck",
      script: "Script",
    },
    notes: {
      rainmeter: "Paste it into Voltine.ini, then Refresh all in Rainmeter",
      homeAssistant: "Add it to configuration.yaml",
      homeAssistantLocal: "Home Assistant on another device? Turn on Local network first",
      streamDeck: "With the Voltine plugin (attached to each release), nothing to copy",
      script: "In PowerShell, or any tool that can read a web address",
    },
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
  compare: {
    title: "Real battery life",
    hours: (h) => (h < 10 ? `${h.toFixed(1)} h` : `${Math.round(h)} h`),
    navTitle: "Compare with other users",
    navDescription: "Battery life measured on their devices, model by model, to pick your next one",
    back: "Back to settings",
    subtitle: (people, models) =>
      people === 0
        ? "Measured by Voltine users"
        : `Measured by ${people} user${people > 1 ? "s" : ""}, ${models} model${models > 1 ? "s" : ""}`,
    loadingSubtitle: "Loading the database…",
    mineTitle: "Your devices",
    mineEmpty:
      "No battery life measured yet. After a few hours on battery this month, you'll be able to share yours.",
    you: "you",
    yourHours: (h) => `Lasts ${h} per charge for you`,
    measuring: "Measuring, it needs a few hours of use on battery",
    medianOf: (h, n) => `Median ${h} across ${n} user${n > 1 ? "s" : ""}`,
    notInBase: "Nobody has shared this model yet: yours will be the first measurement.",
    share: "Share my measurement",
    shareAgain: "Share again",
    shared: (date) => `Shared on ${date}`,
    shareOpened: "Your browser is opening: check the model name, then submit the issue.",
    shareFailed: "Sharing couldn't open.",
    shareHint:
      "Sharing opens a prefilled GitHub issue that you submit yourself: model, type and runtime per charge. No serial number, no date, no history.",
    findTitle: "Find a device",
    searchLabel: "Search a model",
    searchPlaceholder: "Search a model or brand…",
    all: "All",
    kindsPlural: {
      headset: "Headsets",
      mouse: "Mice",
      keyboard: "Keyboards",
      controller: "Controllers",
      other: "Other",
    },
    perCharge: "per charge",
    reports: (n) => `${n} measurement${n > 1 ? "s" : ""}`,
    health: (n) => `health ${n}%`,
    few: "few measurements",
    yours: "yours",
    rangeLabel: (name, median, low, high, n) =>
      `${name}: median ${median} per charge, half of users between ${low} and ${high}, ${n} measurement${n > 1 ? "s" : ""}`,
    rangeTitle: (low, high) => `Half of users: between ${low} and ${high}`,
    noMatch: (q) => `No model matches "${q}".`,
    showMore: (n) => `Show ${n} more model${n > 1 ? "s" : ""}`,
    emptyTitle: "The database is just starting",
    emptyBody:
      "Nobody has shared their battery life yet. Share yours above: every measurement helps someone pick their next headset or mouse.",
    errorTitle: "Can't reach the database",
    errorBody: "Check your internet connection, then try again.",
    retry: "Try again",
    offline: (date) => `Offline: database from ${date}`,
    updated: (date) => `Updated on ${date}`,
    note:
      "Runtime per full charge, measured by Voltine over each user's last three months. Lighting, polling rate and volume change it a lot: the bar shows the spread between users. One measurement per person and model. Also on freeze060.github.io/Voltine/battery-life.",
  },

  peek: {
    lastHours: "Last 6 hours",
    now: "now",
    noCurve: "The curve shows up after a few readings.",
    micTitle: "Microphone",
    micOn: "On",
    micOff: "Muted everywhere",
    muteAll: "Mute",
    unmuteAll: "Unmute",
    noMic: "No microphone found",
    apps: "Apps using the mic",
    noApps: "No app is using the mic.",
    listening: "Listening",
    open: "Mic open",
    mutedApp: "Muted",
    silenced: "Silenced",
    muteApp: (name) => `Mute the mic for ${name}`,
    unmuteApp: (name) => `Unmute the mic for ${name}`,
    mutedHint: "Apps receive silence.",
    dpiTitle: "Sensitivity",
    dpiNow: (dpi) => `${dpi} DPI right now`,
    dpiUnknown: "Mouse asleep: move it to read its sensitivity",
    dpiStage: (dpi) => `Switch to ${dpi} DPI`,
    headsetTitle: "Headset",
    sidetone: "Sidetone",
    sidetoneHint: "Hear yourself when you talk",
    sidetoneLevel: "Sidetone volume",
    autoOff: "Auto power off",
    autoOffHint: "After this long without sound",
    never: "Never",
    minutes: (n) => `${n} min`,
    voicePrompts: "Voice prompts",
    voicePromptsHint: "\"Mic muted\", \"Battery low\"…",
    emptyAt: "Empty by",
    fullAt: "Full by",
    perCharge: "Per charge",
    health: "Health",
    thisWeek: "This week",
    hoursOrDays: (hours) =>
      hours >= 48
        ? `${(hours / 24).toLocaleString("en-US", { maximumFractionDigits: 1 })} d`
        : `${Math.round(hours)} h`,
  },
  firmware: {
    sectionTitle: "Firmware alerts",
    settingTitle: "Community alerts",
    settingDescription:
      "Warn me when a firmware version shortens my devices' battery life for other users. A public file is downloaded once a day, nothing is sent.",
    upcomingTitle: (v) => `Hold off on ${v}`,
    installedTitle: (v) => `Your version ${v} shortens battery life`,
    upcomingAdvice: (mine) =>
      `Stay on ${mine} for now: turn off automatic updates in the brand's software. This alert goes away once a version fixes it.`,
    installedAdvice: (before) =>
      before
        ? `It's not your battery. A newer version, or going back to ${before} if the brand's software allows it, should bring the battery life back.`
        : "It's not your battery. A newer version should bring the battery life back.",
    drop: (p) => `−${p}%`,
    dropLabel: (p, from, to) => `Median battery life goes from ${from} to ${to}, ${p}% less.`,
    versionLabel: (v) => `Version ${v}`,
    yours: "you",
    evidence: (after, before) => `${after} users measured on this version, ${before} before`,
    pairs: (n) =>
      n === 1 ? "1 measured before and after updating" : `${n} measured before and after updating`,
    clear: "No firmware alerts for your devices.",
    clearNever: "Firmware alerts arrive with the next database download.",
    off: "Firmware alerts are off in the settings.",
    disconnected: "not connected",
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
