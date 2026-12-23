import { useEffect, useRef, useState, type ReactNode } from "react";
import type { MessageSummary, Tag } from "../../api/types";
import { t } from "../../i18n";
import { Avatar } from "../common/Avatar";
import { TagChip } from "../common/TagChip";
import { displayName, shortDate } from "../format";

export interface ListItem {
  message: MessageSummary;
  /** Mailbox and folder, shown for search results and "Alle postvakken". */
  where?: string;
}

interface MessageRowProps {
  item: ListItem;
  tags: readonly Tag[];
  isSelected: boolean;
  onOpen: (message: MessageSummary) => void;
}

function MessageRow({ item, tags, isSelected, onOpen }: MessageRowProps) {
  const m = item.message;
  const rowTags = tags.filter((tag) => m.tagIds.includes(tag.id));
  const classes = ["message-row", m.unread ? "unread" : "", isSelected ? "selected" : ""].join(" ");
  return (
    <li>
      <button
        type="button"
        className={classes}
        data-id={m.id}
        aria-current={isSelected ? "true" : undefined}
        onClick={() => onOpen(m)}
      >
        <Avatar name={displayName(m.from)} email={m.from.email} />
        <span className="row-text">
          <span className="row-top">
            <span className="row-sender">
              {m.unread && <span className="sr-only">{t("list.unread")}: </span>}
              {displayName(m.from)}
              <span className="row-address"> &lt;{m.from.email}&gt;</span>
            </span>
            <span className="row-date">{shortDate(m.date)}</span>
          </span>
          <span className="row-subject">{m.subject || t("list.noSubject")}</span>
          {m.preview && <span className="row-preview">{m.preview}</span>}
          <span className="row-extras">
            {m.important && <span className="row-important">★ {t("list.important")}</span>}
            {m.hasAttachments && <span className="row-attachment">{t("list.attachment")}</span>}
            {rowTags.map((tag) => (
              <TagChip key={tag.id} tag={tag} />
            ))}
            {item.where && <span className="row-where">{item.where}</span>}
          </span>
        </span>
      </button>
    </li>
  );
}

interface MessageListProps {
  title: string;
  items: readonly ListItem[];
  tags: readonly Tag[];
  selectedId: string | null;
  isLoading: boolean;
  emptyText: string;
  /** Shown while the first rows load; "Berichten worden geladen…" by default. */
  loadingText?: string;
  /** Shown when nothing could be loaded; the folder's own text by default. */
  failedText?: string;
  /** The list could not be loaded; shows that, with "Opnieuw proberen". */
  loadError?: boolean;
  onRetry?: () => void;
  hasMore?: boolean;
  onLoadMore?: () => void;
  onOpen: (message: MessageSummary) => void;
  actions?: ReactNode;
  /** Shown under the title, above the rows (a newsletter's choices, decision 39). */
  intro?: ReactNode;
  /**
   * Names of the mailboxes whose mail for this place has not come from the server once. With an
   * empty list that means "being fetched", not "no mail" (the list would jump a moment later).
   */
  fetching?: readonly string[];
}

/** Loading from the PC's own index takes milliseconds: only say so when it really takes a while. */
const LOADING_NOTE_AFTER_MS = 400;

function useDelayed(on: boolean, ms: number): boolean {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (!on) {
      setShown(false);
      return;
    }
    const timer = setTimeout(() => setShown(true), ms);
    return () => clearTimeout(timer);
  }, [on, ms]);
  return on && shown;
}

/** In place of an empty list while a mailbox comes in for the first time: what happens, and that it ends. */
function FirstFetch({ names }: { names: readonly string[] }) {
  return (
    <div className="first-fetch" role="status">
      <span className="first-fetch-dots" aria-hidden="true">
        <span />
        <span />
        <span />
      </span>
      <h3>{t("list.firstFetch.title")}</h3>
      <p>{t("list.firstFetch.text")}</p>
      {names.length > 0 && <p className="first-fetch-which">{t("list.firstFetch.which", { accounts: names.join(", ") })}</p>}
    </div>
  );
}

/** The middle column: one row per message, unread in bold. */
export function MessageList({
  title,
  items,
  tags,
  selectedId,
  isLoading,
  emptyText,
  loadingText,
  failedText,
  loadError = false,
  onRetry,
  hasMore = false,
  onLoadMore,
  onOpen,
  actions,
  intro,
  fetching = [],
}: MessageListProps) {
  const isFetching = fetching.length > 0 && !loadError;
  const showLoading = useDelayed(isLoading && items.length === 0 && !isFetching, LOADING_NOTE_AFTER_MS);
  return (
    <section className="message-list" aria-label={t("list.messages")}>
      <header className="list-header">
        <h2>{title}</h2>
        {actions && <div className="button-row">{actions}</div>}
      </header>
      {intro}
      {showLoading && <p className="list-note" role="status">{loadingText ?? t("list.loading")}</p>}
      {isFetching && items.length === 0 && <FirstFetch names={fetching} />}
      {isFetching && items.length > 0 && (
        <p className="list-fetching" role="status">{t("list.stillFetching", { accounts: fetching.join(", ") })}</p>
      )}
      {!isLoading && loadError && (
        <div className="list-note" role="status">
          <p>{items.length > 0 ? t("list.reloadFailed") : (failedText ?? t("list.loadFailed"))}</p>
          {onRetry && (
            <button type="button" onClick={onRetry}>
              {t("list.retry")}
            </button>
          )}
        </div>
      )}
      {!isLoading && !loadError && !isFetching && items.length === 0 && <p className="list-note">{emptyText}</p>}
      <ul className="rows">
        {items.map((item) => (
          <MessageRow
            key={item.message.id}
            item={item}
            tags={tags}
            isSelected={item.message.id === selectedId}
            onOpen={onOpen}
          />
        ))}
      </ul>
      {hasMore && onLoadMore && <LoadMore isLoading={isLoading} count={items.length} onLoadMore={onLoadMore} />}
    </section>
  );
}

/** How far below the screen the next messages start loading, so scrolling rarely has to wait. */
const LOAD_AHEAD = "600px";

interface LoadMoreProps {
  isLoading: boolean;
  /** Rows on screen: after each load the button is looked at again. */
  count: number;
  onLoadMore: () => void;
}

/**
 * The end of the list. Scrolling near it loads the next messages by itself; the button stays for
 * the keyboard, and for a browser without IntersectionObserver.
 */
function LoadMore({ isLoading, count, onLoadMore }: LoadMoreProps) {
  const ref = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const node = ref.current;
    if (!node || isLoading || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          observer.disconnect();
          onLoadMore();
        }
      },
      { rootMargin: LOAD_AHEAD },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [isLoading, count, onLoadMore]);
  return (
    <button ref={ref} type="button" className="load-more" onClick={onLoadMore} disabled={isLoading}>
      {isLoading ? t("list.loading") : t("list.more")}
    </button>
  );
}
