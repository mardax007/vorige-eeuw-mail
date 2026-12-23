import { useCallback, useEffect, useState } from "react";
import { api } from "../../api/client";
import type { AgentAction, AgentAddress, AgentState, FoundAddress } from "../../api/types";
import { t } from "../../i18n";
import { CopyNoteText } from "../common/ErrorBox";
import { useCopyNote } from "../common/useCopyNote";
import { readableDate } from "../format";
import { useApp } from "../state/AppContext";

/** What a listed address may do, with Lezen meaning "listed". */
interface Rights {
  read: boolean;
  drafts: boolean;
  send: boolean;
}

function rightsOf(list: AgentAddress[], email: string): Rights {
  const a = list.find((x) => x.email === email);
  return a ? { read: true, drafts: a.drafts, send: a.send } : { read: false, drafts: false, send: false };
}

/** The list with one address changed: off removes it; Versturen brings Concepten maken. */
export function withRights(list: AgentAddress[], email: string, r: Rights): AgentAddress[] {
  const rest = list.filter((x) => x.email !== email);
  if (!r.read) return rest;
  return [...rest, { email, drafts: r.drafts || r.send, send: r.send }];
}

/**
 * Instellingen > Geavanceerd (decision 38, docs/agent-access.md): which own addresses an AI
 * agent may reach, and what it may do with each. Shown only after seven taps on the version in
 * Help, and only on the PC.
 */
export function AgentSection() {
  const { showError, accounts, reload, updateSettings } = useApp();
  const [state, setState] = useState<AgentState | null>(null);
  const [actions, setActions] = useState<AgentAction[]>([]);
  const configNote = useCopyNote();

  const loadActions = useCallback(() => {
    api.agentActions().then(setActions, showError);
  }, [showError]);

  useEffect(() => {
    api.agentState().then(setState, showError);
    loadActions();
  }, [showError, loadActions]);

  if (!state) return null;
  const { settings, known } = state;

  const save = async (next: AgentState["settings"]) => {
    try {
      const saved = await api.saveAgentSettings(next);
      setState({ ...state, settings: saved });
      loadActions();
    } catch (e: unknown) {
      showError(e);
    }
  };

  const setRights = (email: string, r: Rights) =>
    void save({ ...settings, addresses: withRights(settings.addresses, email, r) });

  /** Adds a found address to its mailbox's other addresses (decision 32); then it is listed above. */
  const addFound = async (f: FoundAddress) => {
    const account = accounts.find((a) => a.id === f.accountId);
    if (!account) return;
    try {
      await api.setAccountAddresses(account.id, [...account.addresses, f.email]);
      await reload();
      setState(await api.agentState());
    } catch (e: unknown) {
      showError(e);
    }
  };

  return (
    <>
      <h3>{t("agent.title")}</h3>
      <div className="button-row">
        <button type="button" aria-describedby="agent-hide-hint" onClick={() => void updateSettings({ advanced: false })}>
          {t("agent.hide")}
        </button>
      </div>
      <p className="hint" id="agent-hide-hint">
        {settings.enabled ? t("agent.hideHintOn") : t("agent.hideHint")}
      </p>
      <h4>{t("agent.access")}</h4>
      <p className="hint" id="agent-intro">
        {t("agent.intro")}
      </p>
      <label className="check-row" htmlFor="agent-enabled">
        <input
          id="agent-enabled"
          type="checkbox"
          checked={settings.enabled}
          aria-describedby="agent-intro"
          onChange={(e) => void save({ ...settings, enabled: e.target.checked })}
        />
        {t("agent.enabled")}
      </label>

      <h4>{t("agent.addresses")}</h4>
      {known.length === 0 && <p>{t("agent.noAddresses")}</p>}
      {known.map((k) => {
        const r = rightsOf(settings.addresses, k.email);
        const id = `agent-${k.email}`;
        return (
          <fieldset key={k.email} className="choice-set">
            <legend>
              {k.email} <span className="hint">{t("agent.mailbox", { mailbox: k.mailbox })}</span>
            </legend>
            <label className="check-row" htmlFor={`${id}-read`}>
              <input
                id={`${id}-read`}
                type="checkbox"
                checked={r.read}
                aria-label={t("agent.readFor", { address: k.email })}
                onChange={(e) => setRights(k.email, { read: e.target.checked, drafts: false, send: false })}
              />
              {t("agent.read")}
            </label>
            <label className="check-row" htmlFor={`${id}-drafts`}>
              <input
                id={`${id}-drafts`}
                type="checkbox"
                checked={r.drafts}
                disabled={!r.read || r.send}
                aria-label={t("agent.draftsFor", { address: k.email })}
                onChange={(e) => setRights(k.email, { ...r, drafts: e.target.checked })}
              />
              {t("agent.drafts")}
            </label>
            <label className="check-row" htmlFor={`${id}-send`}>
              <input
                id={`${id}-send`}
                type="checkbox"
                checked={r.send}
                disabled={!r.read}
                aria-label={t("agent.sendFor", { address: k.email })}
                aria-describedby="agent-send-hint"
                onChange={(e) => setRights(k.email, { ...r, send: e.target.checked })}
              />
              {t("agent.send")}
            </label>
          </fieldset>
        );
      })}
      <p className="hint" id="agent-send-hint">
        {t("agent.sendHint")}
      </p>

      {state.found.length > 0 && (
        <>
          <h4>{t("agent.found")}</h4>
          <p className="hint">{t("agent.foundHint")}</p>
          <ul className="address-list">
            {state.found.map((f) => (
              <li key={`${f.accountId}-${f.email}`}>
                {f.email} <span className="hint">{t("agent.foundLine", { count: f.messages, mailbox: f.mailbox })}</span>{" "}
                <button
                  type="button"
                  aria-label={t("agent.foundAddNamed", { address: f.email, mailbox: f.mailbox })}
                  onClick={() => void addFound(f)}
                >
                  {t("agent.foundAdd")}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}

      <p className="hint">{t("agent.copyConfigHint")}</p>
      <div className="button-row">
        <button type="button" onClick={() => void configNote.copy(() => api.agentClientConfig(), showError)}>
          {t("agent.copyConfig")}
        </button>
        <CopyNoteText result={configNote.result} copiedText={t("agent.copied")} />
      </div>

      <h4>{t("agent.actions")}</h4>
      {actions.length === 0 ? (
        <p>{t("agent.noActions")}</p>
      ) : (
        <ul className="agent-actions">
          {actions.map((a, i) => (
            <li key={`${a.at}-${i}`}>
              {t("agent.actionLine", { when: readableDate(a.at), tool: a.tool })}
              {a.subject ? ` · ${a.subject}` : ""}
              {a.error ? ` · ${t("agent.actionRefused", { code: a.error })}` : ""}
            </li>
          ))}
        </ul>
      )}
      <div className="button-row">
        <button type="button" onClick={loadActions}>
          {t("agent.refresh")}
        </button>
      </div>
    </>
  );
}
