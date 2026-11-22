import { useCallback, useEffect, useState } from "react";
import { api } from "../../api/client";
import { ALL_INBOXES_ID } from "../../api/commands";
import type { Folder, SearchHit, SearchScope } from "../../api/types";
import { t, type MessageKey } from "../../i18n";
import { Icon } from "../common/Icon";
import type { MailLocation } from "../state/AppContext";

export const SEARCH_DEBOUNCE_MS = 150;
export const SEARCH_LIMIT = 200;

export type ScopeChoice = "all" | "account" | "folder";

const CHOICE_LABELS: Record<ScopeChoice, MessageKey> = {
  all: "search.all",
  account: "search.account",
  folder: "search.folder",
};

/** Which scope choices make sense where the user is looking. */
export function availableChoices(location: MailLocation, folder: Folder | undefined): ScopeChoice[] {
  if (location.kind !== "folder") return ["all"];
  if (location.folderId === ALL_INBOXES_ID) return ["all", "folder"];
  return folder ? ["all", "account", "folder"] : ["all"];
}

export function scopeFor(choice: ScopeChoice, location: MailLocation, folder: Folder | undefined): SearchScope {
  if (choice === "account" && folder) return { kind: "account", accountId: folder.accountId };
  if (choice === "folder" && location.kind === "folder") return { kind: "folder", folderId: location.folderId };
  return { kind: "all" };
}

interface SearchState {
  hits: SearchHit[];
  isBusy: boolean;
  /** True when the last search failed; the error itself is shown at the top. */
  loadError: boolean;
  retry: () => void;
}

/** Results while typing, a moment after the last key. */
export function useSearch(query: string, scope: SearchScope, onError: (e: unknown) => void): SearchState {
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [isBusy, setIsBusy] = useState(false);
  const [loadError, setLoadError] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const scopeKey = JSON.stringify(scope);

  useEffect(() => {
    const q = query.trim();
    if (q === "") {
      setHits([]);
      setIsBusy(false);
      setLoadError(false);
      return;
    }
    let alive = true;
    setIsBusy(true);
    const timer = setTimeout(() => {
      api
        .search(q, JSON.parse(scopeKey) as SearchScope, SEARCH_LIMIT)
        .then((found) => {
          if (!alive) return;
          setHits([...found].sort((a, b) => b.message.date.localeCompare(a.message.date)));
          setLoadError(false);
        })
        .catch((e: unknown) => {
          if (!alive) return;
          setHits([]);
          setLoadError(true);
          onError(e);
        })
        .finally(() => {
          if (alive) setIsBusy(false);
        });
    }, SEARCH_DEBOUNCE_MS);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [query, scopeKey, attempt, onError]);

  const retry = useCallback(() => setAttempt((n) => n + 1), []);
  return { hits, isBusy, loadError, retry };
}

/** Narrow to wide, so the place the user is looking at comes first. */
const CHOICE_ORDER: readonly ScopeChoice[] = ["folder", "account", "all"];

/** The words for each choice, naming the real folder and mailbox ("Postvak IN", "Alle mappen van Solcon"). */
export interface ScopeNames {
  folder: string;
  account: string;
}

export function choiceLabel(choice: ScopeChoice, names: ScopeNames): string {
  if (choice === "folder" && names.folder) return names.folder;
  if (choice === "account" && names.account) return t("search.accountNamed", { account: names.account });
  return t(CHOICE_LABELS[choice]);
}

interface SearchBarProps {
  query: string;
  choice: ScopeChoice;
  choices: readonly ScopeChoice[];
  names: ScopeNames;
  onQuery: (query: string) => void;
  onChoice: (choice: ScopeChoice) => void;
}

/**
 * One box, "Zoeken". While something is typed, a line right under it says where it looks
 * ("Zoeken in: Postvak IN · Alle mappen van Solcon · Alle mail"), so the choice reads as part of
 * the search and not as three loose buttons.
 */
export function SearchBar({ query, choice, choices, names, onQuery, onChoice }: SearchBarProps) {
  const ordered = CHOICE_ORDER.filter((c) => choices.includes(c));
  const isScopeShown = query !== "" && ordered.length > 1;
  return (
    <div className="search-bar" role="search">
      <div className="search-row">
        <label htmlFor="search-box" className="search-field">
          <Icon name="search" />
          <span className="search-label">{t("search.label")}</span>
          <input
            id="search-box"
            type="search"
            value={query}
            placeholder={t("search.placeholder")}
            spellCheck={false}
            onChange={(e) => onQuery(e.target.value)}
          />
        </label>
        {query !== "" && (
          <button type="button" onClick={() => onQuery("")}>
            {t("search.clear")}
          </button>
        )}
      </div>
      {isScopeShown && (
        <div className="scope-choice" role="radiogroup" aria-labelledby="search-scope-label">
          <span id="search-scope-label" className="scope-label">
            {t("search.where")}
          </span>
          {ordered.map((c) => (
            <label key={c} className={`scope-option${c === choice ? " current" : ""}`}>
              <input
                type="radio"
                name="search-scope"
                value={c}
                checked={c === choice}
                onChange={() => onChoice(c)}
              />
              <span>{choiceLabel(c, names)}</span>
            </label>
          ))}
        </div>
      )}
    </div>
  );
}
