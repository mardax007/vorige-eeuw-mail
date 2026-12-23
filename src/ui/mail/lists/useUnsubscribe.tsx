import { useState, type ReactNode } from "react";
import { api } from "../../../api/client";
import type { MailingList } from "../../../api/types";
import { t } from "../../../i18n";
import { ConfirmDialog } from "../../common/ConfirmDialog";
import { useApp } from "../../state/AppContext";

export interface Unsubscribe {
  /** Asks first, in the words of the way this list offers; then does it. */
  ask: (list: MailingList) => void;
  /** The question, while it is asked. */
  dialog: ReactNode;
  /** What happened, said in one line after it is done. */
  done: string | null;
  isBusy: boolean;
}

/**
 * "Afmelden" (decision 39). The way depends on the list: the app asks the sender itself (one
 * click), or sends a short message through Postvak UIT, or opens the sender's page in the browser.
 * Each says first what will happen.
 */
export function useUnsubscribe(onChanged: () => void): Unsubscribe {
  const { showError, reload } = useApp();
  const [asking, setAsking] = useState<MailingList | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);

  const run = async (list: MailingList) => {
    setAsking(null);
    setIsBusy(true);
    try {
      if (list.unsubscribe === "web") {
        await api.openUnsubscribePage(list.id);
        setDone(t("lists.done.web"));
        return;
      }
      const result = await api.unsubscribeList(list.id);
      if (result.kind === "openWeb") {
        await api.openUnsubscribePage(list.id);
        setDone(t("lists.done.web"));
      } else {
        setDone(result.kind === "mailQueued" ? t("lists.done.mail") : t("lists.done.oneClick"));
      }
      await reload();
      onChanged();
    } catch (e: unknown) {
      showError(e);
    } finally {
      setIsBusy(false);
    }
  };

  const ask = (list: MailingList) => {
    setDone(null);
    setAsking(list);
  };

  let dialog: ReactNode = null;
  if (asking?.unsubscribe) {
    const way = asking.unsubscribe;
    const text =
      way === "oneClick"
        ? t("lists.ask.oneClick", { name: asking.name })
        : way === "mail"
          ? t("lists.ask.mail", { name: asking.name })
          : t("lists.ask.web", { name: asking.name });
    dialog = (
      <ConfirmDialog
        text={text}
        confirmLabel={way === "web" ? t("lists.ask.openPage") : t("lists.ask.yes")}
        onConfirm={() => void run(asking)}
        onCancel={() => setAsking(null)}
      />
    );
  }
  return { ask, dialog, done, isBusy };
}
