import { openAppSettings } from "../../api/scanner";
import { t } from "../../i18n";
import { useApp } from "../state/AppContext";

/** While the camera runs: a hint, a frame and a big Stoppen, and nothing else. */
export function ScanOverlay({ onStop }: { onStop: () => void }) {
  return (
    <div className="scan-overlay" role="dialog" aria-label={t("phone.scan")}>
      <p className="scan-hint">{t("phone.scanHint")}</p>
      <div className="scan-frame" aria-hidden="true" />
      <button type="button" className="primary scan-stop" onClick={onStop}>
        {t("phone.scanStop")}
      </button>
    </div>
  );
}

/** After a "no" to the camera: where to allow it. */
export function CameraDenied() {
  const { appInfo, showError } = useApp();
  return (
    <div className="notice-bar" role="alert">
      <span>{appInfo?.isIphone ? t("phone.cameraDeniedIphone") : t("phone.cameraDenied")}</span>
      <button type="button" onClick={() => void openAppSettings().catch(showError)}>
        {t("phone.openSettings")}
      </button>
    </div>
  );
}
