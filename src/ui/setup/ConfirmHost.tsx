import { useEffect, useRef } from "react";
import type { ServerSettings } from "../../api/types";
import { t } from "../../i18n";

interface ConfirmHostProps {
  settings: ServerSettings;
  onNo: () => void;
  onYes: () => void;
}

/** "Klopt dit?": the password would go to a server nobody looked up. The safe answer comes first. */
export function ConfirmHost({ settings, onNo, onYes }: ConfirmHostProps) {
  const titleRef = useRef<HTMLHeadingElement>(null);
  useEffect(() => titleRef.current?.focus(), []);
  // Both get the password, so both are named.
  const { imapHost, smtpHost } = settings;
  const host = imapHost === smtpHost ? imapHost : t("setup.confirmHosts", { first: imapHost, second: smtpHost });
  const text = settings.source === "pc" ? "setup.confirmTextPc" : "setup.confirmText";

  return (
    <div className="confirm-host" role="group" aria-labelledby="confirm-host-title">
      <h3 id="confirm-host-title" ref={titleRef} tabIndex={-1}>{t("setup.confirmTitle")}</h3>
      <p>{t(text, { host })}</p>
      <div className="button-row">
        <button type="button" onClick={onNo}>{t("setup.confirmNo")}</button>
        <button type="button" onClick={onYes}>{t("setup.confirmYes")}</button>
      </div>
    </div>
  );
}
