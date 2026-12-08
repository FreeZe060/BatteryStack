import { useEffect, useRef, useState } from "react";
import {
  type Device,
  type DeviceWeek,
  type HealthView,
  type Estimate,
  type KnownDevice,
  type Onboarding,
  type RecordsReport,
  type Sample,
  type Settings,
  type View,
  forgetDevice,
  getAutostart,
  getDevices,
  getHealth,
  getWarranties,
  type WarrantyView,
  type Purchase,
  getEnergy,
  type EnergyView,
  getEstimates,
  getAnomalies,
  type Anomaly,
  getHistory,
  getKnownDevices,
  getOnboarding,
  onOnboardingUpdated,
  onboardingFinish,
  onboardingRestart,
  onboardingWelcome,
  getRecords,
  getSettings,
  getWeekReport,
  onDevicesUpdated,
  onShowView,
  refresh,
  saveSettings,
  setAutostart as setAutostartEnabled,
} from "./api";
import Compare from "./Compare";
import Diagnostic from "./Diagnostic";
import { DiscoveryCard, Recap, RestartRow, Welcome } from "./Onboarding";
import { useT } from "./i18n";
import { type Route, navigate, parseHash, useRoute } from "./router";
import AppSettings from "./screens/AppSettings";
import DevicePage, { type DeviceActions } from "./screens/DevicePage";
import Home from "./screens/Home";
import ReportScreen from "./screens/ReportScreen";
import type { AppData } from "./screens/data";
import { type Dataset, needsOf } from "./screens/needs";

/** Écran demandé par Rust (menu du tray, voir window.rs) → écran de la fenêtre. */
const routeOfView = (view: View): Route => parseHash(`#${view}`);

export default function App() {
  const t = useT();
  const route = useRoute();
  const [devices, setDevices] = useState<Device[]>([]);
  const [readAt, setReadAt] = useState<Date | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [autostart, setAutostart] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [history, setHistory] = useState<Record<string, Sample[]>>({});
  const [health, setHealth] = useState<Record<string, HealthView>>({});
  const [warranties, setWarranties] = useState<Record<string, WarrantyView>>({});
  const [energy, setEnergy] = useState<Record<string, EnergyView>>({});
  const [estimates, setEstimates] = useState<Record<string, Estimate>>({});
  const [anomalies, setAnomalies] = useState<Record<string, Anomaly>>({});
  const [weeks, setWeeks] = useState<DeviceWeek[]>([]);
  const [records, setRecords] = useState<RecordsReport>({ devices: [], badges: [] });
  const [known, setKnown] = useState<KnownDevice[]>([]);
  // Heure de référence des « vu il y a… », avancée chaque minute.
  const [now, setNow] = useState(() => new Date());
  // Découverte au premier lancement (bienvenue, observation, récap).
  const [onboarding, setOnboarding] = useState<Onboarding | null>(null);
  const [restarting, setRestarting] = useState(false);
  // Une première lecture est arrivée : l'écran de bienvenue arrête de chercher.
  const [read, setRead] = useState(false);

  // Lecteurs de chaque registre (voir src/screens/needs.ts).
  const loaders: Record<Dataset, () => Promise<void>> = {
    known: () => getKnownDevices().then(setKnown),
    history: () => getHistory().then(setHistory),
    health: () => getHealth().then(setHealth),
    warranties: () => getWarranties().then(setWarranties),
    energy: () => getEnergy().then(setEnergy),
    estimates: () => getEstimates().then(setEstimates),
    anomalies: () => getAnomalies().then(setAnomalies),
    weeks: () => getWeekReport().then(setWeeks),
    records: () => getRecords().then(setRecords),
  };
  const load = (route: Route) => {
    for (const dataset of needsOf(route)) loaders[dataset]().catch(() => {});
  };
  // L'écran courant, lu par l'écouteur des lectures (installé une seule fois).
  const routeRef = useRef(route);
  routeRef.current = route;

  // Chargement initial + écoute des mises à jour envoyées par Rust.
  useEffect(() => {
    const receive = (list: Device[]) => {
      setDevices(list);
      setReadAt(new Date());
      if (list.length > 0) setRead(true);
      setRefreshing(false);
      // Une nouvelle lecture a pu changer la courbe, la santé, le temps
      // restant… : on relit seulement ce que l'écran ouvert affiche.
      load(routeRef.current);
      setNow(new Date());
    };
    getSettings().then(setSettings).catch((e) => setError(String(e)));
    getDevices().then(receive);
    getAutostart()
      .then(setAutostart)
      .catch(() => setAutostart(false));
    const loadOnboarding = () =>
      getOnboarding()
        .then(setOnboarding)
        .catch(() => {});
    loadOnboarding();
    // Récap prêt : les seuils ont changé côté Rust.
    const unlistenOnboarding = onOnboardingUpdated(() => {
      loadOnboarding();
      getSettings().then(setSettings).catch(() => {});
    });
    // Sans appareil, la bienvenue ne cherche pas indéfiniment.
    const searching = window.setTimeout(() => setRead(true), 6000);
    const unlisten = onDevicesUpdated(receive);
    // Menu du tray « Tous les appareils… » ou « Réglages… », fenêtre déjà ouverte.
    const unlistenView = onShowView((view) => navigate(routeOfView(view)));
    const tick = window.setInterval(() => setNow(new Date()), 60_000);
    return () => {
      unlisten.then((stop) => stop());
      unlistenView.then((stop) => stop());
      unlistenOnboarding.then((stop) => stop());
      window.clearInterval(tick);
      window.clearTimeout(searching);
    };
  }, []);

  // Chaque changement d'écran repart du haut (la fiche gère ses onglets).
  useEffect(() => {
    if (route.screen !== "appareil") window.scrollTo(0, 0);
  }, [route.screen]);

  // Nouvel écran ou nouvel onglet : on charge ce qu'il affiche.
  const routeKey = needsOf(route).join(",");
  useEffect(() => {
    load(route);
  }, [routeKey]);

  // Chaque modification est enregistrée tout de suite : pas de bouton « Valider ».
  // Garantie : recalculée par Rust quand une date d'achat change ou que la
  // santé bouge (nouvelle lecture).
  useEffect(() => {
    if (!needsOf(routeRef.current).includes("warranties")) return;
    getWarranties()
      .then(setWarranties)
      .catch(() => {});
  }, [settings?.purchases, health]);

  const setPurchase = (id: string, purchase: Purchase | undefined) => {
    if (!settings) return;
    const purchases = { ...settings.purchases };
    if (purchase) purchases[id] = purchase;
    else delete purchases[id];
    update({ purchases });
  };

  const update = async (patch: Partial<Settings>) => {
    if (!settings) return;
    try {
      setSettings(await saveSettings({ ...settings, ...patch }));
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const setShownInTray = (id: string, shown: boolean) => {
    if (!settings) return;
    const others = settings.hiddenDevices.filter((h) => h !== id);
    update({ hiddenDevices: shown ? others : [...others, id] });
  };

  const setDeviceThreshold = (id: string, value: number | undefined) => {
    if (!settings) return;
    // Copie sans l'appareil, puis on le remet s'il a un seuil propre.
    const { [id]: _previous, ...others } = settings.deviceThresholds;
    update({ deviceThresholds: value === undefined ? others : { ...others, [id]: value } });
  };

  const toggleAutostart = async (on: boolean) => {
    try {
      setAutostart(await setAutostartEnabled(on));
    } catch (e) {
      setError(String(e));
    }
  };

  const forget = async (id: string) => {
    try {
      setKnown(await forgetDevice(id));
      // Ses réglages (seuil, masqué) ont été retirés côté Rust.
      setSettings(await getSettings());
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const onRefresh = () => {
    setRefreshing(true);
    refresh().catch((e) => setError(String(e)));
    // Filet de sécurité : la rotation s'arrête même si aucune lecture n'arrive.
    window.setTimeout(() => setRefreshing(false), 4000);
  };

  if (!settings) {
    return (
      <main className="app">
        <p className="loading">{error ?? t.loading}</p>
      </main>
    );
  }

  const data: AppData = {
    devices,
    known,
    settings,
    history,
    health,
    warranties,
    energy,
    estimates,
    anomalies,
    weeks,
    records,
    now,
  };
  const actions: DeviceActions = {
    setThreshold: setDeviceThreshold,
    setShownInTray,
    setPurchase,
    forget,
  };

  const restartDiscovery = async () => {
    setRestarting(true);
    try {
      const next = await onboardingRestart();
      setOnboarding(next);
      setSettings(await getSettings());
      if (next.stage === "ready") navigate({ screen: "recap" });
    } catch (e) {
      setError(String(e));
    } finally {
      setRestarting(false);
    }
  };

  switch (route.screen) {
    case "bienvenue":
      if (!onboarding) break;
      return (
        <Welcome
          devices={devices}
          read={read}
          autostart={autostart}
          onAutostart={toggleAutostart}
          learnDays={onboarding.learnDays}
          onReport={() => navigate({ screen: "signaler" })}
          onDone={(skip) => {
            onboardingWelcome(skip)
              .then(setOnboarding)
              .catch((e) => setError(String(e)));
            navigate({ screen: "accueil" }, true);
          }}
        />
      );
    case "recap":
      if (!onboarding) break;
      return (
        <Recap
          onboarding={onboarding}
          settings={settings}
          onThreshold={setDeviceThreshold}
          onBack={() => navigate({ screen: "accueil" })}
          onDone={() => {
            onboardingFinish()
              .then(setOnboarding)
              .catch((e) => setError(String(e)));
            navigate({ screen: "accueil" }, true);
          }}
        />
      );
  }

  switch (route.screen) {
    case "appareil":
      return <DevicePage id={route.id} tab={route.tab} data={data} actions={actions} />;
    case "reglages":
      return (
        <AppSettings
          settings={settings}
          update={update}
          autostart={autostart}
          onAutostart={toggleAutostart}
          devices={devices}
          error={error}
          generalExtra={<RestartRow onRestart={restartDiscovery} busy={restarting} />}
        />
      );
    case "comparer":
      return <Compare known={known} health={health} onBack={() => window.history.back()} />;
    case "diagnostic":
      return <Diagnostic onBack={() => window.history.back()} />;
    case "signaler":
      return <ReportScreen />;
    default:
      return (
        <Home
          data={data}
          readAt={readAt}
          refreshing={refreshing}
          onRefresh={onRefresh}
          error={error}
          banner={
            onboarding && (
              <DiscoveryCard
                onboarding={onboarding}
                now={now}
                onOpenRecap={() => navigate({ screen: "recap" })}
              />
            )
          }
        />
      );
  }
}
