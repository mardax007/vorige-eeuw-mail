import { useEffect, useRef } from "react";
import type { ImportSource } from "../../api/types";
import { t } from "../../i18n";
import { formatBytes } from "../format";
import { FoundAccounts, type OfferedAccount } from "./FoundAccounts";

interface SetupDoneProps {
  email: string;
  /** The phone was linked with the PC just now. */
  isLinked: boolean;
  /** The mailbox that is still needed before the phone is linked. */
  linksWith: string | null;
  /** Known addresses that are not in the app yet. */
  found: readonly OfferedAccount[];
  oldMail: readonly ImportSource[];
  onAdd: (account: OfferedAccount) => void;
  onOldMail: () => void;
  onMail: () => void;
}

/** After a mailbox was added, when this PC has more to bring over: the next address, the old mail. */
export function SetupDone({ email, isLinked, linksWith, found, oldMail, onAdd, onOldMail, onMail }: SetupDoneProps) {
  const titleRef = useRef<HTMLHeadingElement>(null);
  useEffect(() => titleRef.current?.focus(), []);

  return (
    <div className="setup-done">
      <h2 ref={titleRef} tabIndex={-1}>{t("setup.doneTitle", { email })}</h2>
      <p>{t("setup.doneText")}</p>
      {isLinked && <p>{t("phone.linked")}</p>}
      {linksWith && <p>{t("setup.linksWith", { email: linksWith })}</p>}
      <div className="button-row">
        <button type="button" className={found.length > 0 ? undefined : "primary"} onClick={onMail}>
          {t("setup.toMail")}
        </button>
      </div>

      {found.length > 0 && (
        <>
          <h3>{t("setup.anotherTitle")}</h3>
          <FoundAccounts accounts={found} isBusy={false} onAdd={onAdd} />
        </>
      )}

      {oldMail.length > 0 && (
        <>
          <h3>{t("setup.oldMailTitle")}</h3>
          <p>{t("setup.oldMailText")}</p>
          <ul>
            {oldMail.map((s) => (
              <li key={s.path}>{s.label}{s.size ? ` (${formatBytes(s.size)})` : ""}</li>
            ))}
          </ul>
          <div className="button-row">
            <button type="button" onClick={onOldMail}>{t("nav.import")}</button>
          </div>
        </>
      )}
    </div>
  );
}
