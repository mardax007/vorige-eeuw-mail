import { t } from "../../i18n";

/** A problem with the name or the address, shown under that field. */
export interface AddressProblem {
  field: "name" | "email";
  text: string;
}

interface AddressFormProps {
  name: string;
  email: string;
  problem: AddressProblem | null;
  /** Nothing can be changed while settings are looked up: they belong to what was typed. */
  isBusy: boolean;
  /** The settings of the typed address are being looked up. */
  isLooking: boolean;
  /** False when addresses found on this computer are offered above the form. */
  isMain: boolean;
  onName: (value: string) => void;
  onEmail: (value: string) => void;
  onSubmit: () => void;
  cancelLabel: string;
  /** Absent on the very first start, where there is nothing to go back to. */
  onCancel?: () => void;
}

/** The first step of "Postvak toevoegen": the user's name and e-mail address. */
export function AddressForm({
  name,
  email,
  problem,
  isBusy,
  isLooking,
  isMain,
  onName,
  onEmail,
  onSubmit,
  cancelLabel,
  onCancel,
}: AddressFormProps) {
  return (
    <form
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        onSubmit();
      }}
    >
      <div className="form-row">
        <label htmlFor="setup-name">{t("setup.name")}</label>
        <input
          id="setup-name"
          autoComplete="name"
          autoCapitalize="words"
          enterKeyHint="next"
          value={name}
          readOnly={isBusy}
          aria-invalid={problem?.field === "name" || undefined}
          aria-describedby={problem?.field === "name" ? "setup-name-problem setup-name-hint" : "setup-name-hint"}
          onChange={(e) => {
            onName(e.target.value);
          }}
        />
        <span className="hint" id="setup-name-hint">{t("setup.nameHint")}</span>
        {problem?.field === "name" && (
          <p className="form-problem" id="setup-name-problem" role="alert">{problem.text}</p>
        )}
      </div>
      <div className="form-row">
        <label htmlFor="setup-email">{t("setup.email")}</label>
        <input
          id="setup-email"
          type="email"
          inputMode="email"
          autoComplete="email"
          autoCapitalize="off"
          autoCorrect="off"
          spellCheck={false}
          enterKeyHint="go"
          value={email}
          readOnly={isBusy}
          aria-invalid={problem?.field === "email" || undefined}
          aria-describedby={problem?.field === "email" ? "setup-email-problem" : undefined}
          onChange={(e) => {
            onEmail(e.target.value);
          }}
        />
        {problem?.field === "email" && (
          <p className="form-problem" id="setup-email-problem" role="alert">{problem.text}</p>
        )}
      </div>
      <div className="button-row">
        <button type="submit" className={isMain ? "primary" : undefined} disabled={isBusy}>{t("setup.next")}</button>
        {onCancel && (
          <button type="button" onClick={onCancel}>{cancelLabel}</button>
        )}
      </div>
      {isLooking && <p role="status">{t("setup.looking")}</p>}
    </form>
  );
}
