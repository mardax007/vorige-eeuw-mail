import type { MailProgram } from "../../api/types";
import { t, type MessageKey } from "../../i18n";

const PROGRAM_NAMES: Record<MailProgram, MessageKey> = {
  outlook: "setup.program.outlook",
  newOutlook: "setup.program.newOutlook",
  liveMail: "setup.program.liveMail",
  windowsMail: "setup.program.windowsMail",
  outlookExpress: "setup.program.outlookExpress",
};

/** An address to add with one press: from a mail program on this PC, or from the PC's code. */
export interface OfferedAccount {
  email: string;
  name?: string | null;
  program?: MailProgram;
}

interface FoundAccountsProps {
  accounts: readonly OfferedAccount[];
  isBusy: boolean;
  onAdd: (account: OfferedAccount) => void;
}

/** The addresses that are known already, each with one button to add it here. */
export function FoundAccounts({ accounts, isBusy, onAdd }: FoundAccountsProps) {
  return (
    <ul className="plain-list found-accounts">
      {accounts.map((a) => (
        <li key={a.email}>
          <span className="found-address">
            <strong>{a.email}</strong>
            {a.program && <span className="hint">{t("setup.foundIn", { program: t(PROGRAM_NAMES[a.program]) })}</span>}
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
