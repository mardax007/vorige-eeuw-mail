import { useEffect, useRef, useState } from "react";
import { api } from "../../api/client";
import type { Addr, Contact } from "../../api/types";
import { t } from "../../i18n";
import { useBackStep } from "../common/useBackStep";

/** More than this many addresses are not listed at once; the search box narrows them down. */
const MAX_SHOWN = 100;
const SEARCH_DEBOUNCE_MS = 150;

interface ContactPickerProps {
  /** The field the chosen people go into ("Aan", "CC" or "BCC"). */
  fieldLabel: string;
  /** Addresses already in that field, lower case. */
  chosen: ReadonlySet<string>;
  onToggle: (addr: Addr) => void;
  onClose: () => void;
}

function addressesOf(contacts: readonly Contact[]): Addr[] {
  return contacts
    .flatMap((c) => c.emails.map((email) => ({ name: c.name, email })))
    .sort((a, b) => (a.name ?? "").localeCompare(b.name ?? "", "nl"));
}

/**
 * Pick people from Contactpersonen without typing: a search box and one button per address.
 * A press adds the address to the field, a second press takes it out again.
 */
export function ContactPicker({ fieldLabel, chosen, onToggle, onClose }: ContactPickerProps) {
  const [query, setQuery] = useState("");
  const [people, setPeople] = useState<Addr[] | null>(null);
  const [hasFailed, setHasFailed] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  useBackStep(true, onClose, 2);

  useEffect(() => {
    searchRef.current?.focus();
  }, []);

  useEffect(() => {
    let alive = true;
    const timer = setTimeout(() => {
      api
        .listContacts(query.trim())
        .then((contacts) => {
          if (!alive) return;
          setPeople(addressesOf(contacts));
          setHasFailed(false);
        })
        .catch(() => {
          if (alive) setHasFailed(true);
        });
    }, query === "" ? 0 : SEARCH_DEBOUNCE_MS);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [query]);

  const shown = (people ?? []).slice(0, MAX_SHOWN);
  const title = t("compose.pickTitle", { field: fieldLabel });

  return (
    <div
      className="popup-panel contact-picker"
      role="group"
      aria-label={title}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          onClose();
        }
      }}
    >
      <h3>{title}</h3>
      <div className="form-row">
        <label htmlFor="contact-pick-search">{t("contacts.search")}</label>
        <input
          id="contact-pick-search"
          ref={searchRef}
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>
      {hasFailed && <p className="form-problem" role="alert">{t("compose.pickFailed")}</p>}
      {people !== null && shown.length === 0 && !hasFailed && (
        <p>{query.trim() === "" ? t("compose.pickEmpty") : t("contacts.none", { query: query.trim() })}</p>
      )}
      {shown.length > 0 && (
        <ul className="pick-list">
          {shown.map((a) => {
            const isChosen = chosen.has(a.email.toLowerCase());
            return (
              <li key={`${a.name}-${a.email}`}>
                <button type="button" className="list-button" aria-pressed={isChosen} onClick={() => onToggle(a)}>
                  <strong>{a.name}</strong> <span className="row-address">{a.email}</span>
                  {isChosen && <span className="pick-mark">{t("compose.pickChosen")}</span>}
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {people !== null && people.length > MAX_SHOWN && <p className="hint">{t("compose.pickMore")}</p>}
      <div className="button-row">
        <button type="button" className="primary" onClick={onClose}>
          {t("compose.pickDone")}
        </button>
      </div>
    </div>
  );
}
