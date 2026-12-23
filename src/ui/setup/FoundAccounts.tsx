import type { FoundAccount, MailProgram } from "../../api/types";
import { t, type MessageKey } from "../../i18n";

const PROGRAM_NAMES: Record<MailProgram, MessageKey> = {
  outlook: "setup.program.outlook",
  newOutlook: "setup.program.newOutlook",
  liveMail: "setup.program.liveMail",
  windowsMail: "setup.program.windowsMail",
  outlookExpress: "setup.program.outlookExpress",
};

interface FoundAccountsProps {
  accounts: readonly FoundAccount[];
  isBusy: boolean;
  onAdd: (account: FoundAccount) => void;
}

/** The addresses other mail programs on this PC use, each with one button to add it here. */
export function FoundAccounts({ accounts, isBusy, onAdd }: FoundAccountsProps) {
  return (
    <ul className="plain-list found-accounts">
      {accounts.map((a) => (
        <li key={a.email}>
          <span className="found-address">
            <strong>{a.email}</strong>
            <span className="hint">{t("setup.foundIn", { program: t(PROGRAM_NAMES[a.program]) })}</span>
          </span>
          <button
            type="button"
            className="primary"
            disabled={isBusy}
            aria-label={t("setup.foundAddLabel", { email: a.email })}
            onClick={() => onAdd(a)}
          >
            {t("setup.foundAdd")}
          </button>
        </li>
      ))}
    </ul>
  );
}
