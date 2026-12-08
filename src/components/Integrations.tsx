// Section « Intégrations » des réglages : l'API locale (voir
// src-tauri/src/local_api/) et des exemples prêts à copier pour Rainmeter,
// Home Assistant, Stream Deck ou un script, générés avec les vrais appareils.
import { useEffect, useState } from "react";
import { type ApiStatus, type Device, type Settings, getApiStatus } from "../api";
import { type Tool, TOOLS, snippet } from "../integrations";
import { useLang, useT } from "../i18n";
import { Segmented, SettingRow, Switch } from "./controls";

function CopyIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <rect x="5.5" y="5.5" width="8" height="8" rx="1.5" />
      <path d="M10.5 3.5v-.5a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h.5" />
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

/** Bouton « Copier » qui devient « Copié » pendant deux secondes. */
function CopyButton(props: { text: string; label?: string }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timer);
  }, [copied]);
  const copy = () =>
    navigator.clipboard
      .writeText(props.text)
      .then(() => setCopied(true))
      .catch(() => {});
  return (
    <button
      type="button"
      className={`button copy-button${copied ? " copied" : ""}`}
      onClick={copy}
      aria-label={props.label}
    >
      {copied ? <CheckIcon /> : <CopyIcon />}
      <span aria-live="polite">{copied ? t.integrations.copied : t.integrations.copy}</span>
    </button>
  );
}

/** Champ du port : enregistré quand on quitte le champ ou qu'on appuie sur Entrée. */
function PortField(props: { value: number; onCommit: (port: number) => void; label: string }) {
  const [draft, setDraft] = useState(String(props.value));
  useEffect(() => setDraft(String(props.value)), [props.value]);
  const commit = () => {
    const port = Number(draft);
    if (Number.isInteger(port) && port >= 1024 && port <= 65535 && port !== props.value) {
      props.onCommit(port);
    } else {
      setDraft(String(props.value));
    }
  };
  return (
    <input
      className="text-field port-field"
      inputMode="numeric"
      aria-label={props.label}
      value={draft}
      maxLength={5}
      onChange={(e) => setDraft(e.target.value.replace(/\D/g, ""))}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape") setDraft(String(props.value));
      }}
    />
  );
}

export function Integrations(props: {
  settings: Settings;
  devices: Device[];
  update: (patch: Partial<Settings>) => void;
}) {
  const t = useT();
  const lang = useLang();
  const { settings } = props;
  const [status, setStatus] = useState<ApiStatus | null>(null);
  const [tool, setTool] = useState<Tool>("rainmeter");
  const [showToken, setShowToken] = useState(false);

  // L'état du serveur suit chaque changement de ses réglages.
  useEffect(() => {
    getApiStatus()
      .then(setStatus)
      .catch(() => {});
  }, [settings.localApi, settings.localApiPort, settings.localApiLan, settings.localApiToken]);

  const on = settings.localApi;
  const running = on && status?.running;
  const localUrl = status?.url ?? `http://127.0.0.1:${settings.localApiPort}`;
  const token = settings.localApiLan ? settings.localApiToken : null;
  // Home Assistant tourne presque toujours sur un autre appareil : il prend
  // l'adresse du réseau quand elle existe. Les autres outils sont sur le PC.
  const toolUrl = tool === "homeAssistant" && status?.lanUrl ? status.lanUrl : localUrl;
  const code = snippet(tool, {
    url: toolUrl,
    token,
    devices: props.devices,
    fr: lang === "fr",
  });
  const note =
    tool === "homeAssistant" && !settings.localApiLan
      ? t.integrations.notes.homeAssistantLocal
      : t.integrations.notes[tool];

  return (
    <div className="card integrations">
      <SettingRow
        title={t.integrations.api.title}
        description={t.integrations.api.description}
        control={
          <Switch
            label={t.integrations.api.title}
            checked={on}
            onChange={(localApi) => props.update({ localApi })}
          />
        }
      />
      {on && (
        <>
          <SettingRow
            title={t.integrations.address}
            description={
              status?.error ? (
                <span className="api-error">{t.integrations.failed(status.error)}</span>
              ) : status?.lanUrl ? (
                t.integrations.lanUrl(status.lanUrl)
              ) : undefined
            }
            below={
              <span className="api-address">
                <span
                  className={`api-pulse${running ? " live" : status?.error ? " down" : ""}`}
                  aria-hidden="true"
                />
                <code className="api-url">{localUrl}</code>
                <CopyButton text={localUrl} label={t.integrations.copyAddress} />
              </span>
            }
          />
          <SettingRow
            title={t.integrations.port.title}
            description={t.integrations.port.description}
            control={
              <PortField
                label={t.integrations.port.title}
                value={settings.localApiPort}
                onCommit={(localApiPort) => props.update({ localApiPort })}
              />
            }
          />
          <SettingRow
            title={t.integrations.lan.title}
            description={t.integrations.lan.description}
            control={
              <Switch
                label={t.integrations.lan.title}
                checked={settings.localApiLan}
                onChange={(localApiLan) => props.update({ localApiLan })}
              />
            }
          />
          {settings.localApiLan && (
            <SettingRow
              title={t.integrations.token.title}
              description={t.integrations.token.description}
              below={
                <div className="api-token">
                  <code className="api-url token-value">
                    {showToken
                      ? settings.localApiToken
                      : `${"•".repeat(12)}${settings.localApiToken.slice(-4)}`}
                  </code>
                  <button type="button" className="button" onClick={() => setShowToken(!showToken)}>
                    {showToken ? t.integrations.token.hide : t.integrations.token.show}
                  </button>
                  <CopyButton text={settings.localApiToken} label={t.integrations.token.copy} />
                  <button
                    type="button"
                    className="button"
                    onClick={() => props.update({ localApiToken: "" })}
                  >
                    {t.integrations.token.renew}
                  </button>
                </div>
              }
            />
          )}
          <SettingRow
            title={t.integrations.examples.title}
            description={t.integrations.examples.description}
            below={
              <div className="api-examples">
                <Segmented<Tool>
                  label={t.integrations.examples.title}
                  value={tool}
                  onChange={setTool}
                  options={TOOLS.map((value) => ({ value, label: t.integrations.tools[value] }))}
                />
                <div className="report-ticket api-ticket" key={tool}>
                  <div className="report-ticket-head">
                    <span className="api-ticket-note">{note}</span>
                    <CopyButton text={code} label={t.integrations.copyExample} />
                  </div>
                  <pre className="report-preview api-code" tabIndex={0}>
                    {code}
                  </pre>
                </div>
              </div>
            }
          />
        </>
      )}
    </div>
  );
}
