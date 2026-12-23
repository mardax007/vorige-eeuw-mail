import { useCallback, useEffect, useState } from "react";
import { api } from "../../../api/client";
import type { ListPlace, MailingList } from "../../../api/types";
import { t } from "../../../i18n";
import { ConfirmDialog } from "../../common/ConfirmDialog";
import { Icon } from "../../common/Icon";
import { dateOnly } from "../../format";
import { useApp } from "../../state/AppContext";
import { useUnsubscribe } from "./useUnsubscribe";

interface ListBarProps {
  listId: string;
  accountId: string;
}

const PLACES: readonly ListPlace[] = ["inbox", "app", "server"];

const PLACE_LABELS = {
  inbox: "lists.where.inbox",
  app: "lists.where.app",
  server: "lists.where.server",
} as const;

/**
 * Above one newsletter's mail (decision 39): who sends it, where it shows, Stil, Alles
 * verwijderen and Afmelden. Every choice can be turned back here.
 */
export function ListBar({ listId, accountId }: ListBarProps) {
  const { mailVersion, reload, showError, showUndo, setLocation } = useApp();
  const [list, setList] = useState<MailingList | null>(null);
  const [isConfirmingDelete, setIsConfirmingDelete] = useState(false);
  const [alsoNew, setAlsoNew] = useState(false);
  const [isBusy, setIsBusy] = useState(false);

  const load = useCallback(() => {
    api.getMailingList(listId).then(setList, showError);
  }, [listId, showError]);
  useEffect(load, [load, mailVersion]);
  const unsubscribe = useUnsubscribe(load);

  if (!list) return null;

  const act = async (work: () => Promise<unknown>) => {
    if (isBusy) return;
    setIsBusy(true);
    try {
      await work();
      await reload();
      load();
    } catch (e: unknown) {
      showError(e);
    } finally {
      setIsBusy(false);
    }
  };

  const deleteAll = async () => {
    setIsConfirmingDelete(false);
    const withNew = alsoNew;
    await act(async () => {
      const result = await api.deleteListMail(list.id, withNew);
      const text = result.count === 1 ? t("undo.deletedOne") : t("undo.deletedMany", { count: result.count });
      showUndo(text, async () => {
        await api.undo(result.token);
        if (withNew) await api.setListDeleteNew(list.id, false);
        await reload();
        load();
      });
    });
  };

  const places = PLACES.filter((p) => p !== "server" || !list.isLocal);

  return (
    <div className="list-bar">
      <button type="button" className="link-button" onClick={() => setLocation({ kind: "lists", accountId })}>
        <Icon name="back" />
        {t("lists.backToAll")}
      </button>
      <p className="list-sender">{t("lists.from", { address: list.sender })}</p>
      {list.unsubscribedAt && <p className="calm-line">{t("lists.unsubscribedOn", { date: dateOnly(list.unsubscribedAt) })}</p>}
      {unsubscribe.done && (
        <p className="calm-line" role="status">
          {unsubscribe.done}
        </p>
      )}
      {list.deleteNew && (
        <p className="calm-line list-rule">
          {t("lists.deleteNewOn")}{" "}
          <button type="button" disabled={isBusy} onClick={() => void act(() => api.setListDeleteNew(list.id, false))}>
            {t("lists.deleteNewStop")}
          </button>
        </p>
      )}
      {list.muted && <p className="calm-line">{t("lists.mutedNote")}</p>}
      <div className="button-row">
        {list.unsubscribe && !list.unsubscribedAt && (
          <button type="button" className="primary" disabled={unsubscribe.isBusy} onClick={() => unsubscribe.ask(list)}>
            {unsubscribe.isBusy ? t("lists.unsubscribing") : t("lists.unsubscribe")}
          </button>
        )}
        <button
          type="button"
          aria-pressed={list.muted}
          disabled={isBusy}
          onClick={() => void act(() => api.setListMuted(list.id, !list.muted))}
        >
          {list.muted ? t("lists.unmute") : t("lists.mute")}
        </button>
        <button
          type="button"
          className="danger-outline"
          disabled={isBusy || list.count === 0}
          onClick={() => {
            setAlsoNew(false);
            setIsConfirmingDelete(true);
          }}
        >
          <Icon name="trash" />
          {t("lists.deleteAll")}
        </button>
      </div>
      {!list.unsubscribe && !list.unsubscribedAt && <p className="calm-line">{t("lists.noWay")}</p>}
      <fieldset className="choice-set list-where" disabled={isBusy}>
        <legend>{t("lists.where")}</legend>
        {places.map((p) => (
          <label key={p} className="check-row">
            <input
              type="radio"
              name={`place-${list.id}`}
              checked={list.place === p}
              onChange={() => void act(() => api.setListPlace(list.id, p))}
            />
            <span>
              {t(PLACE_LABELS[p])}
              {p === "app" && <span className="hint list-hint">{t("lists.where.appNote")}</span>}
              {p === "server" && <span className="hint list-hint">{t("lists.where.serverNote")}</span>}
            </span>
          </label>
        ))}
        {list.isLocal && <p className="hint">{t("lists.where.local")}</p>}
      </fieldset>
      {unsubscribe.dialog}
      {isConfirmingDelete && (
        <ConfirmDialog
          text={
            list.count === 1
              ? t("lists.deleteConfirmOne", { name: list.name })
              : t("lists.deleteConfirm", { count: list.count, name: list.name })
          }
          confirmLabel={t("lists.deleteYes")}
          onConfirm={() => void deleteAll()}
          onCancel={() => setIsConfirmingDelete(false)}
        >
          <label className="check-row">
            <input type="checkbox" checked={alsoNew} onChange={(e) => setAlsoNew(e.target.checked)} />
            <span>{t("lists.deleteAlsoNew")}</span>
          </label>
        </ConfirmDialog>
      )}
    </div>
  );
}
