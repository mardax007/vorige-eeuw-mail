import { useEffect, useState } from "react";
import type { ServerSettings } from "../../api/types";
import { t } from "../../i18n";
import { PasswordField } from "../common/PasswordField";
import { SignInWait } from "../common/SignInWait";

export type SignInRoute = "password" | "oauth";

interface CredentialsStepProps {
  settings: ServerSettings;
  route: SignInRoute;
  isBusy: boolean;
  isWaitingForBrowser: boolean;
  /** After a refused login: the user name, which some providers make up themselves; else null. */
  username: string | null;
  onUsername: (value: string) => void;
  onPassword: (password: string) => void;
  onOAuth: () => void;
  /** "Stoppen" while the browser sign-in is open. */
  onStop: () => void;
  onBack: () => void;
}

/** Whether the app can open this kind of mailbox with a password (decision 9: Microsoft cannot). */
export function canUsePassword(settings: ServerSettings): boolean {
  return settings.signIn !== "microsoft";
}

/** Second step of "Postvak toevoegen": the Google or Microsoft button, or the password. */
export function CredentialsStep({
  settings,
  route,
  isBusy,
  isWaitingForBrowser,
  username,
  onUsername,
  onPassword,
  onOAuth,
  onStop,
  onBack,
}: CredentialsStepProps) {
  const [password, setPassword] = useState("");
  const [usernameProblem, setUsernameProblem] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  // The password is the one thing left to type: put the cursor there.
  useEffect(() => document.getElementById("setup-password")?.focus(), []);

  if (route === "oauth") {
    const label = settings.signIn === "microsoft" ? t("setup.signInMicrosoft") : t("setup.signInGoogle");
    if (isWaitingForBrowser) return <SignInWait onStop={onStop} />;
    return (
      <div className="button-row">
        <button type="button" className="primary" disabled={isBusy} onClick={onOAuth}>
          {label}
        </button>
        <button type="button" disabled={isBusy} onClick={onBack}>{t("setup.back")}</button>
      </div>
    );
  }

  // A mailbox the program cannot open yet: say so, and only offer another address.
  if (!canUsePassword(settings)) {
    return (
      <div>
        <p className="calm-line">{t("setup.microsoftNotYet")}</p>
        <div className="button-row">
          <button type="button" className="primary" onClick={onBack}>{t("setup.back")}</button>
        </div>
      </div>
    );
  }

  const handleSubmit = () => {
    if (username !== null && username.trim() === "") {
      setUsernameProblem(t("setup.missingUsername"));
      return;
    }
    if (password === "") {
      setProblem(t("setup.missingPassword"));
      return;
    }
    setProblem(null);
    onPassword(password);
  };

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (!isBusy) handleSubmit();
      }}
    >
      {settings.signIn === "google" && <p className="calm-line">{t("setup.googleAppPassword")}</p>}
      {username !== null && (
        <div className="form-row">
          <label htmlFor="setup-username">{t("setup.username")}</label>
          <span className="hint" id="setup-username-hint" role="status">{t("setup.usernameHint")}</span>
          <input
            id="setup-username"
            autoComplete="username"
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            value={username}
            aria-invalid={usernameProblem ? true : undefined}
            aria-describedby={usernameProblem ? "setup-username-problem setup-username-hint" : "setup-username-hint"}
            onChange={(e) => {
              onUsername(e.target.value);
              setUsernameProblem(null);
            }}
          />
          {usernameProblem && (
            <p className="form-problem" id="setup-username-problem" role="alert">{usernameProblem}</p>
          )}
        </div>
      )}
      <PasswordField
        id="setup-password"
        label={t("setup.password")}
        value={password}
        autoComplete="current-password"
        problem={problem}
        onChange={(value) => {
          setPassword(value);
          setProblem(null);
        }}
      />
      <div className="button-row">
        <button type="submit" className="primary" disabled={isBusy}>
          {t("setup.add")}
        </button>
        <button type="button" disabled={isBusy} onClick={onBack}>{t("setup.back")}</button>
      </div>
      {isBusy && <p role="status">{t("setup.adding")}</p>}
    </form>
  );
}
