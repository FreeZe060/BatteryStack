// Textes de la découverte (écrans « Bienvenue » et « Ton récap »), en
// français et en anglais. Rangés à part de src/i18n.ts pour garder ce
// fichier lisible ; même principe : `fr` d'abord, puis TypeScript exige la
// même forme dans `en`.
import { useLang } from "./i18n";

const fr = {
  welcome: {
    eyebrow: "Premier lancement",
    title: "Bienvenue dans BatteryStack",
    scanning: "Je cherche tes appareils sans fil…",
    found: (n: number) =>
      n === 1 ? "J'ai reconnu 1 appareil" : `J'ai reconnu ${n} appareils`,
    nothingYet: "Allume ta souris, ton casque ou ta manette : ils apparaîtront ici tout de suite.",
    unknown: (n: number) =>
      n === 1
        ? "1 autre appareil est branché, mais je ne sais pas encore le lire."
        : `${n} autres appareils sont branchés, mais je ne sais pas encore les lire.`,
    unknownLink: "Le signaler",
    nextTitle: "La suite, sans rien faire",
    steps: [
      { title: "Reconnaissance", body: "Tes appareils sont repérés, marque et modèle compris." },
      {
        title: "J'observe ton usage",
        body: (days: number) =>
          `Pendant ${days} jours, je regarde combien de temps tu joues et à quelle vitesse chaque batterie se vide.`,
      },
      {
        title: "Tes alertes sur mesure",
        body: "Je choisis pour chaque appareil le seuil qui te laisse finir ta partie, puis je te montre le récap.",
      },
    ],
    autostart: "Lancer au démarrage de Windows",
    autostartHint: "Pour que je puisse observer sans que tu y penses.",
    start: "C'est parti",
    skip: "Je préfère régler mes seuils moi-même",
    privacy: "Tout reste sur ce PC : rien n'est envoyé nulle part.",
  },
  learning: {
    title: (day: number, days: number) => `J'apprends ton usage · jour ${day} sur ${days}`,
    body: (date: string) => `Je choisirai tes seuils d'alerte vers le ${date}, puis je te montrerai le récap.`,
    waiting: "J'attends encore un peu d'usage pour choisir tes seuils.",
    readyTitle: "Ton récap est prêt",
    readyBody: "Tes seuils d'alerte ont été choisis selon ton usage réel.",
    see: "Voir",
  },
  recap: {
    eyebrow: "Découverte terminée",
    title: "Ton récap",
    subtitle: (days: number, n: number) =>
      `${days === 1 ? "1 jour observé" : `${days} jours observés`} · ${n === 1 ? "1 appareil" : `${n} appareils`}`,
    session: "session type",
    perHour: "par heure",
    perDay: "allumé par jour",
    hoursPerDay: (h: number) => `${h.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} h`,
    drain: (r: number) => `${r.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %`,
    alertAt: "Alerte à",
    why: {
      sessions: (cost: number, session: string, threshold: number) =>
        `Une session type de ${session} te coûte environ ${cost} % : je te préviens à ${threshold} %, de quoi la finir tranquille.`,
      pace: (cost: number, threshold: number) =>
        `Deux heures d'usage te coûtent environ ${cost} % : je te préviens à ${threshold} % pour te laisser de la marge.`,
      notEnoughData: (threshold: number) =>
        `Pas assez servi pour en juger : il garde le seuil par défaut (${threshold} %).`,
    },
    kept: (yours: number, ours: number) =>
      `Tu avais choisi ${yours} %, je n'y ai pas touché. Selon ton usage, je proposerais ${ours} %.`,
    useOurs: (n: number) => `Passer à ${n} %`,
    adjust: "Ajuster",
    done: "C'est noté",
    note: "Tu peux changer chaque seuil plus tard dans les réglages, ou relancer la découverte.",
    empty: "Aucun appareil n'a servi pendant l'observation.",
  },
  restart: {
    title: "Découverte automatique",
    description: "Réobserve ton usage pour rechoisir les seuils d'alerte. Tes seuils réglés à la main sont gardés.",
    button: "Relancer",
  },
};

type OnboardingMessages = typeof fr;

const en: OnboardingMessages = {
  welcome: {
    eyebrow: "First launch",
    title: "Welcome to BatteryStack",
    scanning: "Looking for your wireless devices…",
    found: (n) => (n === 1 ? "I found 1 device" : `I found ${n} devices`),
    nothingYet: "Turn on your mouse, headset or controller: it will show up here right away.",
    unknown: (n) =>
      n === 1
        ? "1 more device is plugged in, but I can't read it yet."
        : `${n} more devices are plugged in, but I can't read them yet.`,
    unknownLink: "Report it",
    nextTitle: "What happens next, hands-free",
    steps: [
      { title: "Recognition", body: "Your devices are detected, brand and model included." },
      {
        title: "I learn how you play",
        body: (days) =>
          `For ${days} days, I watch how long you play and how fast each battery drains.`,
      },
      {
        title: "Alerts that fit you",
        body: "I pick, for each device, the threshold that lets you finish your game, then show you a recap.",
      },
    ],
    autostart: "Start with Windows",
    autostartHint: "So I can keep watching without you thinking about it.",
    start: "Let's go",
    skip: "I'd rather set my thresholds myself",
    privacy: "Everything stays on this PC: nothing is sent anywhere.",
  },
  learning: {
    title: (day, days) => `Learning how you play · day ${day} of ${days}`,
    body: (date) => `I'll pick your alert thresholds around ${date}, then show you the recap.`,
    waiting: "I need a bit more use before picking your thresholds.",
    readyTitle: "Your recap is ready",
    readyBody: "Your alert thresholds were picked from how you really use your devices.",
    see: "View",
  },
  recap: {
    eyebrow: "Discovery complete",
    title: "Your recap",
    subtitle: (days, n) => `${days === 1 ? "1 day" : `${days} days`} watched · ${n === 1 ? "1 device" : `${n} devices`}`,
    session: "typical session",
    perHour: "per hour",
    perDay: "on per day",
    hoursPerDay: (h) => `${h.toLocaleString("en-US", { maximumFractionDigits: 1 })} h`,
    drain: (r) => `${r.toLocaleString("en-US", { maximumFractionDigits: 1 })}%`,
    alertAt: "Alert at",
    why: {
      sessions: (cost, session, threshold) =>
        `A typical ${session} session costs you about ${cost}%: I'll warn you at ${threshold}%, enough to finish it calmly.`,
      pace: (cost, threshold) =>
        `Two hours of use cost you about ${cost}%: I'll warn you at ${threshold}% to leave you some room.`,
      notEnoughData: (threshold) =>
        `Not used enough to tell: it keeps the default threshold (${threshold}%).`,
    },
    kept: (yours, ours) =>
      `You had picked ${yours}%, so I left it alone. Based on your use, I'd suggest ${ours}%.`,
    useOurs: (n) => `Switch to ${n}%`,
    adjust: "Adjust",
    done: "Got it",
    note: "You can change each threshold later in the settings, or restart the discovery.",
    empty: "No device was used during the discovery.",
  },
  restart: {
    title: "Automatic discovery",
    description: "Watch your usage again to re-pick alert thresholds. Thresholds you set by hand are kept.",
    button: "Restart",
  },
};

export const useOnboardingText = () => (useLang() === "fr" ? fr : en);
