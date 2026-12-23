import { api } from "../../api/client";
import type { Theme } from "../../api/types";
import { t, type MessageKey } from "../../i18n";
import { mailAccounts } from "../folders";
import { MAX_TEXT_SIZE, MIN_TEXT_SIZE, useApp } from "../state/AppContext";
import { AccountSettings } from "./AccountSettings";
import { AgentSection } from "./AgentSection";
import { BackupSection } from "./BackupSection";

export const TEXT_STEP = 2;
export const UNDO_SEND_CHOICES = [0, 5, 10, 20, 30] as const;

interface ToggleProps {
  id: string;
  label: string;
  isOn: boolean;
  onChange: (on: boolean) => void;
  /** The id of a text that explains the setting. */
  describedBy?: string;
}

function Toggle({ id, label, isOn, onChange, describedBy }: ToggleProps) {
  return (
    <label className="check-row" htmlFor={id}>
      <input
        id={id}
        type="checkbox"
        checked={isOn}
        aria-describedby={describedBy}
        onChange={(e) => onChange(e.target.checked)}
      />
      {label}
    </label>
  );
}

/** The looks to choose from (decision 36), light first: it is what every install starts with. */
const LOOK_CHOICES: readonly Theme[] = ["light", "dark", "system"];
const LOOK_LABELS: Record<Theme, MessageKey> = {
  light: "settings.lookLight",
  dark: "settings.lookDark",
  system: "settings.lookSystem",
};

/** "Instellingen": the few settings there are, on one page. */
export function SettingsView() {
  const { settings, updateSettings, accounts, go, showError, appInfo } = useApp();
  const size = settings.textSize;
  const setSize = (next: number) =>
    void updateSettings({ textSize: Math.min(MAX_TEXT_SIZE, Math.max(MIN_TEXT_SIZE, next)) });

  return (
    <section className="page settings">
      <h2>{t("settings.title")}</h2>

      <h3>{t("settings.textSize")}</h3>
      <div className="button-row">
        <button type="button" onClick={() => setSize(size - TEXT_STEP)} disabled={size <= MIN_TEXT_SIZE}>
          {t("settings.smaller")}
        </button>
        <button type="button" onClick={() => setSize(size + TEXT_STEP)} disabled={size >= MAX_TEXT_SIZE}>
          {t("settings.larger")}
        </button>
        <span role="status">
          {size === MIN_TEXT_SIZE ? t("settings.sizeNowNormal", { size }) : t("settings.sizeNow", { size })}
        </span>
      </div>
      <p className="text-preview" style={{ fontSize: `${size}px` }}>
        {t("settings.preview")}
      </p>

      <fieldset className="choice-set">
        <legend>{t("settings.look")}</legend>
        {LOOK_CHOICES.map((choice) => (
          <label key={choice} className="check-row">
            <input
              type="radio"
              name="set-look"
              checked={settings.theme === choice}
              onChange={() => void updateSettings({ theme: choice })}
            />
            {choice === "system" && appInfo?.isPhone ? t("settings.lookSystemPhone") : t(LOOK_LABELS[choice])}
          </label>
        ))}
      </fieldset>

      <Toggle
        id="set-notifications"
        label={t("settings.notifications")}
        isOn={settings.notifications}
        onChange={(on) => void updateSettings({ notifications: on })}
      />
      {/* An iPhone does not let an app keep looking for mail (decision 42). */}
      {appInfo?.isPhone && !appInfo.isIphone && (
        <>
          <Toggle
            id="set-background"
            label={t("settings.backgroundMail")}
            isOn={settings.backgroundMail}
            onChange={(on) => void updateSettings({ backgroundMail: on })}
            describedBy="set-background-hint"
          />
          <p className="hint" id="set-background-hint">
            {t("settings.backgroundMailHint")}
          </p>
        </>
      )}
      {!appInfo?.isPhone && (
        <Toggle
          id="set-start"
          label={t("settings.startWithWindows")}
          isOn={settings.startWithWindows}
          onChange={(on) => void updateSettings({ startWithWindows: on })}
        />
      )}
      <Toggle
        id="set-shrink"
        label={t("settings.shrinkPhotos")}
        isOn={settings.shrinkPhotos}
        onChange={(on) => void updateSettings({ shrinkPhotos: on })}
      />
      <div className="form-row">
        <label htmlFor="set-undo">{t("settings.undoSend")}</label>
        <select
          id="set-undo"
          value={settings.undoSendSeconds}
          onChange={(e) => void updateSettings({ undoSendSeconds: Number(e.target.value) })}
        >
          {UNDO_SEND_CHOICES.map((s) => (
            <option key={s} value={s}>
              {s === 0 ? t("settings.undoSendOff") : t("settings.undoSendSeconds", { seconds: s })}
            </option>
          ))}
        </select>
      </div>

      <h3>{t("settings.accounts")}</h3>
      {mailAccounts(accounts).map((a) => (
        <AccountSettings key={a.id} account={a} />
      ))}
      <div className="button-row">
        <button type="button" className="primary" onClick={() => go({ kind: "setup" })}>
          {t("settings.addAccount")}
        </button>
      </div>

      {/* The phone keeps no backup (decision 29). */}
      {!appInfo?.isPhone && <BackupSection />}

      {/* Decision 38: hidden until seven taps on the version in Help; Windows only. */}
      {settings.advanced && !appInfo?.isPhone && <AgentSection />}

      <h3>{t("nav.quit")}</h3>
      <p>{t("settings.quitText")}</p>
      <div className="button-row">
        <button type="button" onClick={() => void api.quitApp().catch(showError)}>
          {t("nav.quit")}
        </button>
      </div>
    </section>
  );
}
