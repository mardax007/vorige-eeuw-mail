import { useEffect, useState } from "react";
import { api } from "../../api/client";
import { t } from "../../i18n";
import { useApp } from "../state/AppContext";
import { qrImageSrc } from "./qrImage";

interface AppCodeProps {
  isOpen: boolean;
  onOpen: () => void;
}

/**
 * On the PC: a code that downloads the Android app, for the phone's own camera. Left out in a
 * build that has no releases to download from.
 */
export function AppCode({ isOpen, onOpen }: AppCodeProps) {
  const { showError } = useApp();
  const [qrSvg, setQrSvg] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    api.phoneAppCode().then((code) => alive && setQrSvg(code?.qrSvg ?? null), showError);
    return () => {
      alive = false;
    };
  }, [showError]);

  if (!qrSvg) return null;
  return (
    <>
      <h3>{t("phone.appTitle")}</h3>
      {isOpen ? (
        <>
          <p>{t("phone.appText")}</p>
          <img className="qr" src={qrImageSrc(qrSvg)} alt={t("phone.appQrAlt")} />
        </>
      ) : (
        <div className="button-row">
          <button type="button" onClick={onOpen}>
            {t("phone.appShow")}
          </button>
        </div>
      )}
      <h3>{t("phone.pairTitle")}</h3>
    </>
  );
}
