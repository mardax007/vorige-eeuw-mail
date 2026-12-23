import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode, type Ref } from "react";
import { api } from "../../api/client";
import type { Addr, Contact } from "../../api/types";
import { t } from "../../i18n";
import { Icon } from "../common/Icon";
import { formatAddr } from "../format";
import { ContactPicker } from "./ContactPicker";
import { lastToken, parseAddressList, replaceLastToken, toggleAddress } from "./address";

export const SUGGEST_DEBOUNCE_MS = 150;
const MAX_SUGGESTIONS = 6;

interface AddressFieldProps {
  id: string;
  label: string;
  value: string;
  onChange: (value: string) => void;
  /** What is wrong with this field, shown right under it. */
  problem?: string | null;
  /** A short explanation under the box, read out with it. */
  hint?: string;
  inputRef?: Ref<HTMLInputElement>;
  /** At the end of the line. */
  extra?: ReactNode;
}

function suggestionsFrom(contacts: readonly Contact[], typed: string): Addr[] {
  const q = typed.toLowerCase();
  return contacts
    .flatMap((c) => c.emails.map((email) => ({ name: c.name, email })))
    .filter((a) => a.name.toLowerCase().includes(q) || a.email.toLowerCase().includes(q))
    // An address typed in full needs no suggestion of itself.
    .filter((a) => a.email.toLowerCase() !== q)
    .slice(0, MAX_SUGGESTIONS);
}

/**
 * An address box that suggests contacts while typing (arrow keys walk the suggestions). Its word is
 * a button, as in Outlook: it opens Contactpersonen to pick people without typing.
 */
export function AddressField({ id, label, value, onChange, problem = null, hint, inputRef, extra }: AddressFieldProps) {
  const [suggestions, setSuggestions] = useState<Addr[]>([]);
  const [isPicking, setIsPicking] = useState(false);
  const rowRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const pickButtonRef = useRef<HTMLButtonElement>(null);
  const typed = lastToken(value);
  const problemId = `${id}-problem`;
  const hintId = `${id}-hint`;
  const describedBy = [hint ? hintId : null, problem ? problemId : null].filter(Boolean).join(" ") || undefined;

  useEffect(() => {
    if (typed.length < 2) {
      setSuggestions([]);
      return;
    }
    let alive = true;
    const timer = setTimeout(() => {
      api
        .listContacts(typed)
        .then((contacts) => {
          if (alive) setSuggestions(suggestionsFrom(contacts, typed));
        })
        // Suggestions are an extra; typing the address by hand always works.
        .catch(() => {
          if (alive) setSuggestions([]);
        });
    }, SUGGEST_DEBOUNCE_MS);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [typed]);

  const pick = (addr: Addr) => {
    onChange(replaceLastToken(value, addr));
    setSuggestions([]);
    // Back in the box, ready for the next address.
    requestAnimationFrame(() => document.getElementById(id)?.focus());
  };

  const focusInput = () => document.getElementById(id)?.focus();
  const suggestionButtons = () => Array.from(listRef.current?.querySelectorAll<HTMLButtonElement>("button") ?? []);

  // Arrow down from the box goes into the suggestions; up from the first one goes back.
  const handleListKey = (e: KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const buttons = suggestionButtons();
    const at = buttons.findIndex((b) => b === document.activeElement);
    e.preventDefault();
    if (e.key === "ArrowDown") buttons[Math.min(at + 1, buttons.length - 1)]?.focus();
    else if (at <= 0) focusInput();
    else buttons[at - 1].focus();
  };

  const closePicker = () => {
    setIsPicking(false);
    requestAnimationFrame(() => pickButtonRef.current?.focus());
  };

  return (
    <div
      className="compose-row"
      ref={rowRef}
      onBlur={(e) => {
        // Leaving the box and its suggestions closes them; moving between the two does not.
        if (!rowRef.current?.contains(e.relatedTarget as Node | null)) setSuggestions([]);
      }}
    >
      <button
        type="button"
        ref={pickButtonRef}
        className="field-button"
        aria-expanded={isPicking}
        aria-label={t("compose.pickFor", { field: label })}
        title={t("compose.pickFor", { field: label })}
        onClick={() => {
          setSuggestions([]);
          setIsPicking((v) => !v);
        }}
      >
        <Icon name="contacts" />
        {label}
      </button>
      <input
        id={id}
        ref={inputRef}
        type="text"
        aria-label={label}
        inputMode="email"
        autoComplete="off"
        autoCapitalize="off"
        autoCorrect="off"
        spellCheck={false}
        value={value}
        aria-invalid={problem ? true : undefined}
        aria-describedby={describedBy}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape" && suggestions.length > 0) {
            e.stopPropagation();
            setSuggestions([]);
          }
          if (e.key === "ArrowDown" && suggestions.length > 0) {
            e.preventDefault();
            suggestionButtons()[0]?.focus();
          }
        }}
      />
      {extra}
      {hint && (
        <p id={hintId} className="hint">
          {hint}
        </p>
      )}
      {problem && (
        <p id={problemId} className="form-problem" role="alert">
          {problem}
        </p>
      )}
      {suggestions.length > 0 && (
        <ul
          className="suggestions"
          ref={listRef}
          aria-label={t("compose.suggestions")}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.stopPropagation();
              setSuggestions([]);
              focusInput();
              return;
            }
            handleListKey(e);
          }}
        >
          {suggestions.map((a) => (
            <li key={a.email}>
              <button type="button" onClick={() => pick(a)}>
                {formatAddr(a)}
              </button>
            </li>
          ))}
        </ul>
      )}
      {isPicking && (
        <ContactPicker
          fieldLabel={label}
          chosen={new Set(parseAddressList(value).addresses.map((a) => a.email.toLowerCase()))}
          onToggle={(addr) => onChange(toggleAddress(value, addr))}
          onClose={closePicker}
        />
      )}
    </div>
  );
}
