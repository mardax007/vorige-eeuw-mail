import { useEffect, useState } from "react";
import { api } from "../../../api/client";
import type { MailingList } from "../../../api/types";
import { t } from "../../../i18n";
import { Avatar } from "../../common/Avatar";
import { dateOnly, shortDate } from "../../format";
import { useApp } from "../../state/AppContext";

/** The words under a newsletter's name: how much mail, and the choices that are on. */
function stateWords(l: MailingList): string[] {
  const words = [l.count === 1 ? t("lists.countOne") : t("lists.count", { count: l.count })];
  if (l.unread > 0) words.push(t("lists.unreadCount", { count: l.unread }));
  if (l.place === "app") words.push(t("lists.state.app"));
  if (l.place === "server") words.push(t("lists.state.server"));
  if (l.muted) words.push(t("lists.state.muted"));
  if (l.deleteNew) words.push(t("lists.state.deleteNew"));
  if (l.unsubscribedAt) words.push(t("lists.state.unsubscribed", { date: dateOnly(l.unsubscribedAt) }));
  return words;
}

/**
 * "Nieuwsbrieven" of one mailbox (decision 39): every newsletter and mailing list found in its
 * mail, newest first. Picking one opens its mail with its choices.
 */
export function NewslettersView({ accountId }: { accountId: string }) {
  const { mailVersion, setLocation, showError } = useApp();
  const [lists, setLists] = useState<MailingList[] | null>(null);

  useEffect(() => {
    let alive = true;
    api.listMailingLists(accountId).then(
      (l) => alive && setLists(l),
      (e: unknown) => alive && showError(e),
    );
    return () => {
      alive = false;
    };
  }, [accountId, mailVersion, showError]);

  return (
    <section className="message-list newsletters" aria-label={t("lists.place")}>
      <header className="list-header">
        <h2>{t("lists.place")}</h2>
      </header>
      <p className="list-intro">{t("lists.intro")}</p>
      {lists !== null && lists.length === 0 && <p className="list-note">{t("lists.none")}</p>}
      <ul className="rows">
        {(lists ?? []).map((l) => (
          <li key={l.id}>
            <button
              type="button"
              className={`message-row list-row${l.unread > 0 ? " unread" : ""}`}
              onClick={() => setLocation({ kind: "list", accountId, listId: l.id, name: l.name })}
            >
              <Avatar name={l.name} email={l.sender} />
              <span className="row-text">
                <span className="row-top">
                  <span className="row-sender">{l.name}</span>
                  {l.count > 0 && <span className="row-date">{shortDate(l.newest)}</span>}
                </span>
                <span className="row-preview">{l.sender}</span>
                <span className="row-extras">
                  {stateWords(l).map((w) => (
                    <span key={w} className="row-where">
                      {w}
                    </span>
                  ))}
                </span>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
