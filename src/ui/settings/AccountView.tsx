import { t } from "../../i18n";
import { useApp } from "../state/AppContext";
import { AccountSettings } from "./AccountSettings";

interface AccountViewProps {
  accountId: string;
}

/** The settings of one mailbox, behind the gear next to its name. "Instellingen" is for the rest. */
export function AccountView({ accountId }: AccountViewProps) {
  const { accounts } = useApp();
  const account = accounts.find((a) => a.id === accountId);
  if (!account) return null;
  return (
    <section className="page settings">
      <h2>{t("settings.accountTitle", { account: account.displayName })}</h2>
      <p className="row-address">{account.email}</p>
      <AccountSettings account={account} />
    </section>
  );
}
