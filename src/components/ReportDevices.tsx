// Base d'appareils participative : l'utilisateur cherche les appareils
// branchés que BatteryStack ne sait pas encore lire, puis en signale un en
// un clic. Rien ne part tout seul : la ligne s'ouvre d'abord sur le texte
// exact du rapport et ce qu'il contient (ou pas), puis le bouton ouvre une
// issue GitHub préremplie que l'utilisateur relit et envoie lui-même.
// Côté Rust : src-tauri/src/contribute.rs.
import { type CSSProperties, useState } from "react";
import { type UnknownDevice, openDeviceReport, scanUnknownDevices } from "../api";
import { useT } from "../i18n";
import { Switch } from "./controls";
import { Pictogram } from "./Pictogram";

/** Un appareil qui émet : pictogramme de l'invitation à chercher. */
function SignalIcon() {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" focusable="false">
      <circle cx="12" cy="12" r="2" className="fill" />
      <path className="wave wave-1" d="M8.5 8.5a5 5 0 0 0 0 7M15.5 8.5a5 5 0 0 1 0 7" />
      <path className="wave wave-2" d="M5.6 5.6a9 9 0 0 0 0 12.8M18.4 5.6a9 9 0 0 1 0 12.8" />
    </svg>
  );
}

function SearchIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <circle cx="7" cy="7" r="4.5" />
      <path d="m10.5 10.5 3 3" />
    </svg>
  );
}

/** Flèche « sort de l'appli » : le bouton ouvre le navigateur. */
function ExternalIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M11.5 9.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3" />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="m3.5 8.5 3 3 6-7" />
    </svg>
  );
}

/** Une ligne : l'appareil, puis le panneau de consentement quand on l'ouvre. */
function UnknownRow(props: {
  device: UnknownDevice;
  index: number;
  open: boolean;
  sent: boolean;
  onToggle: () => void;
  onSent: () => void;
  onError: (message: string) => void;
}) {
  const { device, open, sent } = props;
  const t = useT();
  const [opening, setOpening] = useState(false);
  const meta = [device.manufacturer, device.key.toUpperCase()].filter(Boolean).join(" · ");
  const panelId = `report-${device.key.replace(":", "-")}`;

  const send = async () => {
    setOpening(true);
    try {
      await openDeviceReport(device.issueUrl);
      props.onSent();
    } catch (e) {
      props.onError(`${t.report.openFailed} ${String(e)}`);
    } finally {
      setOpening(false);
    }
  };

  return (
    <li
      className={`report-row${open ? " open" : ""}${sent ? " sent" : ""}`}
      style={{ "--i": Math.min(props.index, 6) } as CSSProperties}
    >
      <div className="report-line">
        <div className="known-tile report-tile">
          {sent ? <CheckIcon /> : <Pictogram kind={device.kind} size={20} />}
        </div>
        <div className="known-text">
          <div className="known-name" title={device.name}>
            {device.name}
          </div>
          <div className="known-meta">{sent ? t.report.sent : meta}</div>
        </div>
        {!open && (
          <button
            type="button"
            className="button"
            aria-expanded={false}
            aria-controls={panelId}
            aria-label={t.report.reportLabel(device.name)}
            onClick={props.onToggle}
          >
            {sent ? t.report.reopen : t.report.report}
          </button>
        )}
      </div>

      {open && (
        <div className="report-consent" id={panelId} role="group" aria-label={t.report.consentTitle}>
          <div className="report-ticket">
            <div className="report-ticket-head">
              <span className="report-ticket-dot" aria-hidden="true" />
              {t.report.ticket}
            </div>
            <pre className="report-preview" tabIndex={0}>
              {device.report}
            </pre>
          </div>
          <ul className="report-promises">
            {t.report.promises.map((promise) => (
              <li key={promise}>
                <CheckIcon />
                <span>{promise}</span>
              </li>
            ))}
          </ul>
          <div className="report-actions">
            <button type="button" className="button" onClick={props.onToggle}>
              {t.report.cancel}
            </button>
            <button
              type="button"
              className="button accent"
              onClick={send}
              disabled={opening}
              autoFocus
            >
              {t.report.open}
              <ExternalIcon />
            </button>
          </div>
        </div>
      )}
    </li>
  );
}

/** La section « Contribuer » de l'écran « Tous les appareils ». */
export function ReportDevices() {
  const t = useT();
  const [devices, setDevices] = useState<UnknownDevice[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [showAll, setShowAll] = useState(false);
  const [openKey, setOpenKey] = useState<string | null>(null);
  const [sent, setSent] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);

  const scan = async () => {
    setScanning(true);
    setError(null);
    try {
      const list = await scanUnknownDevices();
      setDevices(list);
      // Un appareil ouvert qui a disparu (débranché) se referme.
      setOpenKey((key) => (list.some((d) => d.key === key) ? key : null));
    } catch (e) {
      setError(`${t.report.scanFailed} ${String(e)}`);
    } finally {
      setScanning(false);
    }
  };

  const likely = devices?.filter((d) => d.likely) ?? [];
  const others = devices?.filter((d) => !d.likely) ?? [];
  const shown = showAll ? [...likely, ...others] : likely;

  return (
    <div className="card report-card">
      <div className="report-hero">
        <div className={`report-beacon${scanning ? " scanning" : ""}`}>
          <SignalIcon />
        </div>
        <div className="report-intro">
          <div className="setting-title">{t.report.title}</div>
          <p className="setting-description">
            {devices === null ? t.report.body : t.report.found(shown.length)}
          </p>
          {devices === null && <p className="report-tip">{t.report.tip}</p>}
        </div>
        <button
          type="button"
          className={`button${devices === null ? " accent" : ""}${scanning ? " spinning-search" : ""}`}
          onClick={scan}
          disabled={scanning}
        >
          <SearchIcon />
          {scanning ? t.report.scanning : devices === null ? t.report.scan : t.report.rescan}
        </button>
      </div>

      {error && (
        <div className="info-bar report-error" role="alert">
          {error}
        </div>
      )}

      {devices !== null && (
        <>
          {shown.length === 0 ? (
            <p className="report-none">{t.report.noneLikely}</p>
          ) : (
            <ul className="known-list report-list" aria-label={t.report.listLabel}>
              {shown.map((d, index) => (
                <UnknownRow
                  key={d.key}
                  device={d}
                  index={index}
                  open={openKey === d.key}
                  sent={sent.includes(d.key)}
                  onToggle={() => setOpenKey((key) => (key === d.key ? null : d.key))}
                  onSent={() => {
                    setSent((list) => (list.includes(d.key) ? list : [...list, d.key]));
                    setOpenKey(null);
                  }}
                  onError={setError}
                />
              ))}
            </ul>
          )}
          {others.length > 0 && (
            <div className="setting-row report-all">
              <div className="setting-text">
                <div className="setting-title">{t.report.showAll}</div>
                <div className="setting-description">
                  {t.report.showAllDescription(others.length)}
                </div>
              </div>
              <div className="setting-control">
                <Switch label={t.report.showAll} checked={showAll} onChange={setShowAll} />
              </div>
            </div>
          )}
        </>
      )}
    </div>
  );
}
