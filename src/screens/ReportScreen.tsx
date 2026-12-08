// « Signaler un appareil » : un appareil non reconnu part en un clic vers la
// base participative (voir src/components/ReportDevices.tsx).
import { ReportDevices } from "../components/ReportDevices";
import { navigate } from "../router";
import { BackIcon } from "./icons";
import { useScreensT } from "./messages";

export default function ReportScreen() {
  const s = useScreensT();
  return (
    <main className="app page-enter">
      <header className="header page-header">
        <button
          type="button"
          className="back-button"
          onClick={() => navigate({ screen: "accueil" })}
          aria-label={s.report.back}
          title={s.report.back}
        >
          <BackIcon />
        </button>
        <div className="page-title">
          <h1>{s.report.title}</h1>
        </div>
      </header>
      <ReportDevices />
    </main>
  );
}
