// Écran « Diagnostic » de la fenêtre de réglages : la qualité de connexion
// de chaque appareil (décrochages, temps de réponse du dongle) et des
// conseils concrets pour la corriger. Côté Rust : src-tauri/src/diagnostic/.
//
// L'élément phare est le « signal » de l'en-tête : quatre barres qui
// s'allument selon le verdict global, comme l'icône réseau de Windows.
import { type CSSProperties, type ReactNode, useCallback, useEffect, useState } from "react";
import {
  type Advice,
  type Diagnostic as Report,
  type LinkEntry,
  type Placement,
  type Quality,
  type Software,
  type Wifi,
  getDiagnostic,
  openStartupApps,
  refresh,
} from "./api";
import { BackIcon } from "./screens/icons";
import { Pictogram } from "./components/Pictogram";
import { Section } from "./components/controls";
import { seenAgo } from "./known";
import { type Messages, useT } from "./i18n";

/** Relecture du diagnostic tant que l'écran est ouvert. */
const POLL_MS = 15_000;

/** Barres allumées selon le verdict. */
const BARS: Record<Quality, number> = { learning: 0, good: 4, fair: 2, poor: 1 };

/** Quatre barres de hauteur croissante, façon icône réseau. */
function SignalGlyph(props: { quality: Quality }) {
  const lit = BARS[props.quality];
  return (
    <svg
      className={`diag-signal ${props.quality}`}
      viewBox="0 0 40 40"
      width="40"
      height="40"
      aria-hidden="true"
      focusable="false"
    >
      {[0, 1, 2, 3].map((i) => (
        <rect
          key={i}
          x={4 + i * 9}
          y={30 - (i + 1) * 6.5}
          width="6"
          height={(i + 1) * 6.5 + 4}
          rx="2"
          className={i < lit ? "on" : "off"}
          style={{ "--i": i } as CSSProperties}
        />
      ))}
    </svg>
  );
}

function WifiIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M1.8 6.2a9 9 0 0 1 12.4 0M4 8.6a5.8 5.8 0 0 1 8 0M6.2 11a2.6 2.6 0 0 1 3.6 0" />
      <circle cx="8" cy="13.2" r="0.9" className="fill" />
    </svg>
  );
}

/** Dongle USB : la clé et ses ondes. */
function DongleIcon() {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false">
      <rect x="8" y="10" width="8" height="11" rx="2" />
      <path d="M10 10V7h4v3" />
      <path className="wave" d="M8.5 4.5a5 5 0 0 1 7 0M6.3 2.3a8 8 0 0 1 11.4 0" />
    </svg>
  );
}

function RouterIcon() {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false">
      <rect x="3" y="14" width="18" height="6" rx="2" />
      <path d="M7 14V9M17 14V9" />
      <path className="wave" d="M9 6.5a4.5 4.5 0 0 1 6 0M6.8 4.2a8 8 0 0 1 10.4 0" />
      <circle cx="7.5" cy="17" r="0.9" className="fill" />
    </svg>
  );
}

/** Fenêtre d'appli : les logiciels des marques. */
function AppIcon() {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false">
      <rect x="3" y="4.5" width="18" height="15" rx="2.5" />
      <path d="M3 8.5h18" />
      <path className="wave" d="m9.5 12 5 5M14.5 12l-5 5" />
    </svg>
  );
}

function CheckBadge() {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false">
      <circle cx="12" cy="12" r="9" />
      <path d="m8 12.5 2.8 2.8L16.5 9" />
    </svg>
  );
}

function PulseIcon() {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false">
      <path d="M2.5 12h4l2.5-6 4 12 2.5-6h6" />
    </svg>
  );
}

function RefreshIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9" />
      <path d="M12.5 1.8v2.6H9.9" />
    </svg>
  );
}

/** « Razer Naga V3 Pro et HyperX Cloud Alpha ». */
function joinNames(t: Messages, names: string[]) {
  return new Intl.ListFormat(t.locale, { type: "conjunction" }).format(names);
}

function wifiLabel(t: Messages, wifi: Wifi | null) {
  if (!wifi) return t.diagnostic.wifi.none;
  return t.diagnostic.wifi[wifi.band](wifi.channel);
}

/** La phrase sous le verdict : l'appareil le plus en difficulté. */
function verdictLine(t: Messages, report: Report) {
  const d = t.diagnostic;
  const connected = report.links.filter((l) => l.connected);
  const worst = [...connected].sort(
    (a, b) => BARS[a.quality] - BARS[b.quality] || b.drops - a.drops,
  )[0];
  if (report.overall === "learning" || !worst) return d.verdictLearning;
  if (report.overall === "good") return d.verdictGood(connected.length);
  if (worst.drops > 0) return d.verdictDrops(worst.name, worst.drops);
  if (worst.slow) return d.verdictSlow(worst.name);
  return d.verdictJitter(worst.name);
}

/** Mini-courbe des temps de réponse de la dernière heure, en barres. Les
 * réponses lentes (deux fois le temps habituel) passent en orange. */
function Sparkline(props: { link: LinkEntry; label: string }) {
  const { recentMs, bestMs } = props.link;
  const values = recentMs.slice(-40);
  const top = Math.max(...values, (bestMs ?? 0) * 2, 1);
  const width = 80;
  const step = width / 40;
  return (
    <svg
      className="diag-spark"
      viewBox={`0 0 ${width} 28`}
      width={width}
      height="28"
      role="img"
      aria-label={props.label}
    >
      <line x1="0" x2={width} y1="27.5" y2="27.5" className="base" />
      {values.map((ms, i) => {
        const h = Math.max(2, (ms / top) * 26);
        const slow = bestMs !== null && ms >= bestMs * 2 && ms - bestMs >= 40;
        return (
          <rect
            key={i}
            x={width - (values.length - i) * step + 0.5}
            y={27 - h}
            width={step - 1}
            height={h}
            rx="0.75"
            className={slow ? "slow" : undefined}
          />
        );
      })}
    </svg>
  );
}

function LinkRow(props: { link: LinkEntry; index: number; now: Date }) {
  const { link, now } = props;
  const t = useT();
  const d = t.diagnostic;
  const facts: ReactNode[] = [];
  if (!link.connected) {
    facts.push(d.away);
  } else if (link.timed && link.medianMs !== null) {
    facts.push(
      <span key="ms" className={link.slow ? "diag-warn" : undefined}>
        {d.response(link.medianMs)}
        {link.slow && link.bestMs !== null && ` (${d.usual(link.bestMs)})`}
      </span>,
    );
  } else if (!link.timed) {
    facts.push(d.untimed);
  }
  const drops = link.lastDrop
    ? `${d.drops(link.drops)} · ${d.lastDrop(seenAgo(t, link.lastDrop, now))}`
    : d.drops(link.drops);
  return (
    <li
      className={`diag-row ${link.quality}${link.connected ? "" : " away"}`}
      style={{ "--i": Math.min(props.index, 6) } as CSSProperties}
    >
      <div className="known-tile">
        <Pictogram kind={link.kind} size={20} />
        <span className="diag-dot" aria-hidden="true" />
      </div>
      <div className="known-text">
        <div className="known-name" title={link.name}>
          {link.name}
        </div>
        <div className="known-meta diag-facts">
          <span>
            {facts}
            {link.jittery && ` · ${d.jittery}`}
          </span>
          <span className={link.drops > 0 ? "diag-warn" : undefined}>{drops}</span>
        </div>
      </div>
      <div className="diag-side">
        <span className={`diag-pill ${link.quality}`}>{d.quality[link.quality]}</span>
        {link.timed && link.recentMs.length > 1 && link.medianMs !== null && (
          <Sparkline link={link} label={d.chartLabel(link.name, link.medianMs)} />
        )}
      </div>
    </li>
  );
}

function ExternalIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M11.5 9.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3" />
    </svg>
  );
}

/** Monogramme d'un logiciel : deux lettres, faute de logo (marques déposées). */
function monogram(name: string) {
  const words = name.split(/\s+/).filter(Boolean);
  return (words.length > 1 ? words[0][0] + words[1][0] : name.slice(0, 2)).toUpperCase();
}

function SoftwareRow(props: { app: Software; index: number }) {
  const { app } = props;
  const t = useT();
  const s = t.diagnostic.software;
  const devices = joinNames(t, app.devices);
  const line = app.status === "noDevice" ? s.status.noDevice : s.status[app.status](devices);
  return (
    <li
      className={`diag-row diag-app ${app.status}`}
      style={{ "--i": Math.min(props.index, 6) } as CSSProperties}
    >
      <div className="known-tile diag-monogram" aria-hidden="true">
        {monogram(app.name)}
      </div>
      <div className="known-text">
        <div className="known-name">{app.name}</div>
        <div className="known-meta">{line}</div>
      </div>
      <span className={`diag-pill ${app.status}`}>{s.pill[app.status]}</span>
    </li>
  );
}

/** Le chemin du dongle jusqu'au PC : PC, puis le hub s'il y en a un, puis
 * le dongle. Le maillon fautif passe en orange. */
function PortPath(props: { placement: Placement }) {
  const { placement } = props;
  const t = useT();
  const p = t.diagnostic.placement;
  const hubIssue = placement.issues.some((i) => i.code !== "frontPanel");
  const front = placement.panel === "front";
  return (
    <div className="diag-path" aria-hidden="true">
      <span className={`diag-node${front ? " warn" : ""}`}>
        {p.pc}
        {placement.panel !== "unknown" && <small>{p.panel[placement.panel]}</small>}
      </span>
      <span className="diag-link" />
      {placement.onHub && (
        <>
          <span className={`diag-node${hubIssue ? " warn" : ""}`}>
            {p.hub}
            <small>+{placement.neighbors.length}</small>
          </span>
          <span className="diag-link" />
        </>
      )}
      <span className="diag-node dongle">
        <DongleIcon />
      </span>
    </div>
  );
}

function PlacementRow(props: { placement: Placement; index: number }) {
  const { placement } = props;
  const t = useT();
  const p = t.diagnostic.placement;
  const ok = placement.issues.length === 0;
  const where = placement.onHub ? p.onHub(placement.hubName, placement.neighbors.length) : p.direct;
  const panel = placement.panel === "unknown" ? "" : `, ${p.panel[placement.panel]}`;
  return (
    <li
      className={`diag-place${ok ? " good" : " fair"}`}
      style={{ "--i": Math.min(props.index, 6) } as CSSProperties}
    >
      <div className="diag-place-head">
        <div className="known-text">
          <div className="known-name" title={placement.name}>
            {placement.name}
          </div>
          <div className="known-meta">
            {where}
            {panel}
          </div>
        </div>
        <span className={`diag-pill ${ok ? "good" : "fair"}`}>{ok ? p.good : p.bad}</span>
      </div>
      <PortPath placement={placement} />
      {placement.onHub && placement.neighbors.length > 0 && (
        <ul className="diag-neighbors">
          {placement.neighbors.map((n, i) => (
            <li key={i} className={n.kind === "other" || n.kind === "hub" ? undefined : "heavy"}>
              {n.name}
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

function AdviceCard(props: {
  advice: Advice;
  report: Report;
  index: number;
  onError: (message: string) => void;
}) {
  const { advice, report } = props;
  const t = useT();
  const a = t.diagnostic.advice;
  const namesOf = (ids: string[]) =>
    joinNames(
      t,
      ids.map((id) => report.links.find((l) => l.id === id)?.name ?? id),
    );
  let tone: "warning" | "good" | "info" = "info";
  let icon: ReactNode;
  let title: string;
  let body: string;
  let steps: string[] = [];
  let extra: ReactNode = null;
  switch (advice.code) {
    case "placement": {
      tone = "warning";
      icon = <DongleIcon />;
      const p = a.placement;
      const issue = advice.issue;
      if (issue.code === "crowdedHub") {
        const hub = report.placement.find((d) => d.name === advice.dongle)?.hubName ?? null;
        title = p.crowdedHub.title;
        body = p.crowdedHub.body(advice.dongle, hub, issue.count, joinNames(t, issue.heavy));
        steps = p.crowdedHub.steps;
      } else if (issue.code === "frontPanel") {
        title = p.frontPanel.title;
        body = p.frontPanel.body(advice.dongle);
        steps = p.frontPanel.steps;
      } else {
        title = p.nextToStorage.title;
        body = p.nextToStorage.body(advice.dongle, joinNames(t, issue.names));
        steps = p.nextToStorage.steps;
      }
      break;
    }
    case "software": {
      tone = "warning";
      icon = <AppIcon />;
      title = a.software.title(advice.name);
      body = a.software.body(advice.name, joinNames(t, advice.devices));
      steps = a.software.steps(advice.name);
      const tip = a.software.tips[advice.app];
      extra = (
        <div className="diag-advice-foot">
          {tip && <p className="diag-tip">{tip}</p>}
          <button
            type="button"
            className="button"
            onClick={() => openStartupApps().catch(() => props.onError(a.software.startupFailed))}
          >
            {a.software.startup}
            <ExternalIcon />
          </button>
        </div>
      );
      break;
    }
    case "wifi24":
      tone = "warning";
      icon = <RouterIcon />;
      title = a.wifi24.title(advice.devices.length > 1);
      body = a.wifi24.body(namesOf(advice.devices), advice.channel);
      steps = a.wifi24.steps;
      break;
    case "closer":
      tone = "warning";
      icon = <DongleIcon />;
      title = a.closer.title(advice.devices.length > 1);
      body = advice.slowOnly
        ? a.closer.bodySlow(namesOf(advice.devices))
        : a.closer.bodyDrops(namesOf(advice.devices));
      steps = a.closer.steps;
      break;
    case "wifi24Calm":
      icon = <RouterIcon />;
      title = a.wifi24Calm.title;
      body = a.wifi24Calm.body(advice.channel);
      break;
    case "stable":
      tone = "good";
      icon = <CheckBadge />;
      title = a.stable.title;
      body = a.stable.body;
      break;
    case "learning":
      icon = <PulseIcon />;
      title = a.learning.title;
      body = a.learning.body;
      break;
  }
  return (
    <article className={`card diag-advice ${tone}`} style={{ "--i": props.index } as CSSProperties}>
      <div className="diag-advice-head">
        <div className="diag-advice-icon">{icon}</div>
        <div>
          <h3 className="setting-title">{title}</h3>
          <p className="setting-description">{body}</p>
        </div>
      </div>
      {steps.length > 0 && (
        <ol className="diag-steps">
          {steps.map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      )}
      {extra}
    </article>
  );
}

export default function Diagnostic(props: { onBack: () => void }) {
  const t = useT();
  const d = t.diagnostic;
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [now, setNow] = useState(() => new Date());

  const load = useCallback(() => {
    getDiagnostic()
      .then((r) => {
        setReport(r);
        setError(null);
        setNow(new Date());
      })
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    load();
    const timer = window.setInterval(load, POLL_MS);
    return () => window.clearInterval(timer);
  }, [load]);

  // « Analyser » : une lecture tout de suite, puis le diagnostic qui en tient compte.
  const rerun = () => {
    setBusy(true);
    refresh().catch(() => {});
    window.setTimeout(() => {
      load();
      setBusy(false);
    }, 2500);
  };

  const timeFormat = new Intl.DateTimeFormat(t.locale, { hour: "2-digit", minute: "2-digit" });
  const subtitle = report?.since
    ? d.since(timeFormat.format(new Date(report.since * 1000)))
    : d.loading;
  const wifi24 = report?.wifi?.band === "ghz24";

  return (
    <main className="app page-enter">
      <header className="header page-header">
        <button
          type="button"
          className="back-button"
          onClick={props.onBack}
          aria-label={t.known.back}
          title={t.known.back}
        >
          <BackIcon />
        </button>
        <div className="page-title">
          <h1>{d.title}</h1>
          <p className="subtitle">{subtitle}</p>
        </div>
        <button
          type="button"
          className={`button diag-rerun${busy ? " spinning" : ""}`}
          onClick={rerun}
          disabled={busy}
        >
          <RefreshIcon />
          {d.rerun}
        </button>
      </header>

      {error && (
        <div className="info-bar" role="alert">
          <strong>{d.failed}</strong> {error}
        </div>
      )}

      {!report ? (
        <p className="loading">{d.loading}</p>
      ) : (
        <>
          <section className={`card diag-hero ${report.overall}`} aria-live="polite">
            <div className="diag-hero-glyph">
              <SignalGlyph quality={report.overall} />
            </div>
            <div className="diag-hero-text">
              <h2 className="diag-verdict">{d.verdict[report.overall]}</h2>
              <p className="setting-description">{verdictLine(t, report)}</p>
              <span className={`diag-chip${wifi24 ? " warning" : ""}`}>
                <WifiIcon />
                {wifiLabel(t, report.wifi)}
              </span>
              {wifi24 && <span className="diag-chip-hint">{d.wifi.hint24}</span>}
            </div>
          </section>

          <Section title={d.adviceSection}>
            <div className="diag-advice-list">
              {report.advice.map((advice, i) => (
                <AdviceCard
                  key={
                    advice.code === "software"
                      ? advice.app
                      : advice.code === "placement"
                        ? `${advice.dongle}-${advice.issue.code}`
                        : advice.code
                  }
                  advice={advice}
                  report={report}
                  index={i}
                  onError={setError}
                />
              ))}
            </div>
          </Section>

          <Section title={d.placement.section}>
            {report.placement.length === 0 ? (
              <div className="card diag-none muted">
                <DongleIcon />
                <p>{d.placement.none}</p>
              </div>
            ) : (
              <>
                <ul className="card known-list">
                  {report.placement.map((pl, i) => (
                    <PlacementRow key={pl.name} placement={pl} index={i} />
                  ))}
                </ul>
                <p className="known-note">{d.placement.note}</p>
              </>
            )}
          </Section>

          <Section title={d.software.section}>
            {report.software.length === 0 ? (
              <div className="card diag-none">
                <CheckBadge />
                <p>{d.software.none}</p>
              </div>
            ) : (
              <>
                <ul className="card known-list">
                  {report.software.map((app, i) => (
                    <SoftwareRow key={app.key} app={app} index={i} />
                  ))}
                </ul>
                <p className="known-note">{d.software.note}</p>
              </>
            )}
          </Section>

          {report.links.length > 0 && (
            <Section title={d.linksSection}>
              <ul className="card known-list diag-links">
                {report.links.map((link, i) => (
                  <LinkRow key={link.id} link={link} index={i} now={now} />
                ))}
              </ul>
              <p className="known-note">{d.note}</p>
            </Section>
          )}
        </>
      )}
    </main>
  );
}
