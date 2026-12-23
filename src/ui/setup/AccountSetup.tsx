import { useEffect, useRef, useState } from "react";
import { api } from "../../api/client";
import { ALL_INBOXES_ID } from "../../api/commands";
import { isStoppedSignIn, toVemError } from "../../api/errors";
import type { Account, ServerSettings, VemError } from "../../api/types";
import { t } from "../../i18n";
import { BackToMail } from "../common/BackToMail";
import { ErrorBox } from "../common/ErrorBox";
import { useBackStep } from "../common/useBackStep";
import { isEmail } from "../compose/address";
import { CameraDenied, ScanOverlay } from "../phone/ScanScreens";
import { useCodeScan } from "../phone/useCodeScan";
import { oauthDonePage } from "../settings/signIn";
import { useApp } from "../state/AppContext";
import { addMailbox, refusedLogin, usernameFor, withUsername, type RefusedLogin } from "./addMailbox";
import { AddressForm, type AddressProblem } from "./AddressForm";
import { ConfirmHost } from "./ConfirmHost";
import { CredentialsStep, type SignInRoute } from "./CredentialsStep";
import { FoundAccounts, type OfferedAccount } from "./FoundAccounts";
import { SetupDone } from "./SetupDone";
import { useFoundOnPc } from "./useFoundOnPc";
import { usePcPairing } from "./usePcPairing";

/**
 * address → (confirm a guessed host) → credentials → adding or waiting for the browser → done,
 * when this computer has more to bring over.
 */
type Step = "address" | "looking" | "confirm" | "credentials" | "adding" | "waiting" | "done";

/** The advice of a sending error is about a message in Postvak UIT; here there is none yet. */
function adviceFor(error: VemError): string | undefined {
  if (!error.code.startsWith("VEM-SMTP-")) return undefined;
  return refusedLogin(error) ? t("setup.sendLoginNext") : t("setup.sendNext");
}

interface AccountSetupProps {
  isFirstRun: boolean;
  /** The page Annuleren goes back to, when that is not Instellingen. */
  from?: "import" | "phone";
  /** The PC's code, read on "Telefoon koppelen" before this phone had its mailbox. */
  pairText?: string;
}

/**
 * "Postvak toevoegen": an address found on this computer or a typed one, then a password or the
 * Google/Microsoft sign-in.
 */
export function AccountSetup({ isFirstRun: isFirstRunNow, from = undefined, pairText = undefined }: AccountSetupProps) {
  const { reload, go, setLocation, appInfo, showError } = useApp();
  // Once the first mailbox is in, the app no longer counts as empty; this visit still is the first.
  const [isFirstRun] = useState(isFirstRunNow);
  const [hasAdded, setHasAdded] = useState(false);
  const isWelcome = isFirstRun && !hasAdded;
  const isPhone = appInfo?.isPhone === true;
  const { addresses: onPc, oldMail, added } = useFoundOnPc(!isPhone, isFirstRun);
  const pairing = usePcPairing(showError);
  const addresses: readonly OfferedAccount[] | null = isPhone ? pairing.addresses : onPc;
  const [name, setName] = useState("");
  // Only what the user typed: a name from another program belongs to that one address.
  const [typedName, setTypedName] = useState("");
  const [email, setEmail] = useState("");
  const [step, setStep] = useState<Step>("address");
  const [found, setFound] = useState<ServerSettings | null>(null);
  const [route, setRoute] = useState<SignInRoute>("password");
  const [problem, setProblem] = useState<AddressProblem | null>(null);
  const [isFromList, setIsFromList] = useState(false);
  // After a refused login the user name is asked too: of that login, as it was tried.
  const [refused, setRefused] = useState<{ login: RefusedLogin; username: string } | null>(null);
  const [error, setError] = useState<VemError | null>(null);
  const isStopping = useRef(false);
  const hasLeft = useRef(false);
  const isWaiting = useRef(false);
  // Going back while settings are looked up: the answer that comes later is for nobody.
  const lookupNumber = useRef(0);
  const errorRef = useRef<HTMLDivElement>(null);
  const camera = useCodeScan((e) => setError(toVemError(e)));
  const isAtStart = step === "address" || step === "looking";
  const hasFound = addresses !== null && addresses.length > 0;

  // A failure is said at the top; on a small screen the top may be out of view after pressing.
  useEffect(() => {
    if (error) errorRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [error]);

  useEffect(() => {
    isWaiting.current = step === "waiting";
  }, [step]);

  // Left for another page: the browser sign-in stops; a mailbox being added is finished quietly.
  useEffect(() => {
    hasLeft.current = false;
    return () => {
      hasLeft.current = true;
      if (isWaiting.current) {
        isStopping.current = true;
        api.cancelSignIn().catch(() => undefined);
      }
    };
  }, []);

  // Android's back key: from the first step back to Instellingen (as Annuleren), from a later
  // step back to the first. Not on the very first start, where there is nothing to go back to.
  const leave = () => go({ kind: hasAdded ? "mail" : (from ?? "settings") });
  useBackStep(!isWelcome || step !== "address", () => {
    if (step === "adding" || step === "waiting") return;
    if (step === "done") go({ kind: "mail" });
    else if (step === "address") leave();
    else back();
  }, 1);

  /** The PC's code: one mailbox goes straight on, more are listed. */
  const takeCode = async (text: string) => {
    setError(null);
    try {
      const offered = await pairing.read(text);
      if (offered.length === 1) handleFound(offered[0]);
    } catch (e: unknown) {
      setError(toVemError(e));
    }
  };
  const scanCode = async () => {
    const text = await camera.scan();
    if (text !== null) await takeCode(text);
  };
  const hasTakenCode = useRef(false);
  useEffect(() => {
    if (!pairText || hasTakenCode.current) return;
    hasTakenCode.current = true;
    void takeCode(pairText);
  });

  const finish = async (account: Account) => {
    const hasPcNews = await pairing.added(account.email);
    await reload();
    if (hasLeft.current) return;
    const folders = await api.listFolders(account.id);
    const inbox = folders.find((f) => f.role === "inbox");
    if (inbox) setLocation({ kind: "folder", folderId: inbox.id });
    // Its folders are often not in yet. The first mailbox opens by itself once they are; next to
    // others the new mail shows under Alle postvakken, not under the folder that was open before.
    else if (!isWelcome) setLocation({ kind: "folder", folderId: ALL_INBOXES_ID });
    setHasAdded(true);
    setTypedName("");
    const left = await added(account.email);
    if (hasPcNews || left.addresses.length > 0 || left.oldMail.length > 0) setStep("done");
    else go({ kind: "mail" });
  };

  const run = async (busy: Step, add: () => Promise<Account>) => {
    setError(null);
    isStopping.current = false;
    setStep(busy);
    try {
      await finish(await add());
    } catch (e: unknown) {
      const err = toVemError(e);
      // Stoppen pressed: just go back to the choice, without an error.
      if (!isStopping.current && !isStoppedSignIn(err)) (hasLeft.current ? showError : setError)(err);
      setStep("credentials");
    }
  };

  const addWithPassword = async (settings: ServerSettings, password: string): Promise<Account> => {
    const box = { name: name.trim(), email: email.trim(), password };
    const result = await addMailbox(box, settings, refused === null);
    if ("account" in result) return result.account;
    const login = refusedLogin(result.error);
    setFound(result.settings);
    if (login) setRefused({ login, username: usernameFor(result.settings, login) });
    throw result.error;
  };

  const stopSignIn = async () => {
    isStopping.current = true;
    try {
      await api.cancelSignIn();
    } catch (e: unknown) {
      setError(toVemError(e));
    }
  };

  /** Chooses the sign-in way for the settings that were found. */
  const toCredentials = async (settings: ServerSettings) => {
    let next: SignInRoute = "password";
    if (settings.signIn !== "password") {
      try {
        next = (await api.oauthAvailable(settings.signIn)) ? "oauth" : "password";
      } catch (e: unknown) {
        setError(toVemError(e));
      }
    }
    setRoute(next);
    setStep("credentials");
  };

  const showProblem = (next: AddressProblem) => {
    setProblem(next);
    requestAnimationFrame(() => document.getElementById(next.field === "name" ? "setup-name" : "setup-email")?.focus());
  };

  const handleLookup = () => {
    setProblem(null);
    setError(null);
    setIsFromList(false);
    if (name.trim() === "") return showProblem({ field: "name", text: t("setup.missingName") });
    if (email.trim() === "") return showProblem({ field: "email", text: t("setup.missingEmail") });
    if (!isEmail(email.trim())) return showProblem({ field: "email", text: t("setup.badEmail") });
    void lookup(email.trim());
  };

  /** "Toevoegen" at a found address. The name is only asked when the other program has none. */
  const handleFound = (account: OfferedAccount) => {
    setProblem(null);
    setError(null);
    setEmail(account.email);
    const known = account.name?.trim() || typedName.trim();
    setName(known);
    if (known === "") {
      setStep("address");
      return showProblem({ field: "name", text: t("setup.missingName") });
    }
    setIsFromList(true);
    void lookup(account.email);
  };

  const lookup = async (address: string) => {
    setRefused(null);
    setStep("looking");
    const mine = ++lookupNumber.current;
    try {
      const settings = await api.lookupSettings(address);
      if (mine !== lookupNumber.current) return;
      setFound(settings);
      if (settings.needsConfirmation) setStep("confirm");
      else await toCredentials(settings);
    } catch (e: unknown) {
      if (mine !== lookupNumber.current) return;
      setError(toVemError(e));
      setStep("address");
    }
  };

  const back = () => {
    lookupNumber.current += 1;
    setError(null);
    setName(typedName);
    setStep("address");
  };

  if (camera.isScanning) return <ScanOverlay onStop={() => void camera.stop()} />;

  if (step === "done") {
    return (
      <section className="page setup">
        <SetupDone
          email={email.trim()}
          isLinked={pairing.isLinked}
          linksWith={pairing.linksWith}
          found={addresses ?? []}
          oldMail={oldMail}
          onAdd={handleFound}
          onOldMail={() => go({ kind: "import" })}
          onMail={() => go({ kind: "mail" })}
        />
      </section>
    );
  }

  return (
    <section className="page setup">
      {/* As on every other page. Not on the very first start: there is no mail to go back to. */}
      {!isWelcome && <BackToMail hasBackKey={false} />}
      {isWelcome ? (
        <>
          <h2>{t("setup.welcome")}</h2>
          {isAtStart && !hasFound && !isPhone && <p>{t("setup.welcomeText")}</p>}
        </>
      ) : (
        <h2>{t("setup.title")}</h2>
      )}
      <div ref={errorRef}>{error && <ErrorBox error={error} next={adviceFor(error)} onClose={() => setError(null)} />}</div>

      {isAtStart && (
        <>
          {isWelcome && isPhone && !hasFound && (
            <>
              <h3>{t("setup.pcTitle")}</h3>
              <ol>
                <li>{t("setup.pcStep1")}</li>
                <li>{t("setup.pcStep2")}</li>
              </ol>
              {camera.isDenied && <CameraDenied />}
              <div className="button-row">
                <button type="button" className="primary" disabled={step === "looking"} onClick={() => void scanCode()}>
                  {t("setup.pcLink")}
                </button>
              </div>
              <h3>{t("setup.noPcTitle")}</h3>
              <p>{t("setup.welcomeText")}</p>
            </>
          )}
          {addresses === null && <p role="status">{t("setup.foundSearching")}</p>}
          {hasFound && (
            <>
              <h3>{isPhone ? t("setup.fromPcTitle") : t("setup.foundTitle")}</h3>
              <p>{isPhone ? t("setup.fromPcText") : t("setup.foundText")}</p>
              <FoundAccounts accounts={addresses} isBusy={step === "looking"} onAdd={handleFound} />
              {step === "looking" && isFromList && <p role="status">{t("setup.looking")}</p>}
              <h3>{t("setup.otherAddress")}</h3>
            </>
          )}
          <AddressForm
            name={name}
            email={email}
            problem={problem}
            isBusy={step === "looking"}
            isLooking={step === "looking" && !isFromList}
            isMain={!hasFound && !(isWelcome && isPhone)}
            onName={(value) => {
              setName(value);
              setTypedName(value);
              if (problem?.field === "name") setProblem(null);
            }}
            onEmail={(value) => {
              setEmail(value);
              if (problem?.field === "email") setProblem(null);
            }}
            onSubmit={handleLookup}
            cancelLabel={hasAdded ? t("setup.toMail") : t("setup.cancel")}
            onCancel={isWelcome ? undefined : leave}
          />
        </>
      )}

      {step === "confirm" && found && (
        <ConfirmHost settings={found} onNo={back} onYes={() => void toCredentials(found)} />
      )}

      {(step === "credentials" || step === "adding" || step === "waiting") && found && (
        <>
          <p>
            <strong>{name.trim()}</strong> &lt;{email.trim()}&gt;
          </p>
          <CredentialsStep
            settings={found}
            route={route}
            isBusy={step !== "credentials"}
            isWaitingForBrowser={step === "waiting"}
            onBack={back}
            onStop={() => void stopSignIn()}
            username={refused?.username ?? null}
            onUsername={(username) => setRefused((now) => now && { ...now, username })}
            onPassword={(password) => {
              const settings = refused ? withUsername(found, refused.login, refused.username.trim()) : found;
              void run("adding", () => addWithPassword(settings, password));
            }}
            onError={(e) => setError(toVemError(e))}
            onOAuth={() =>
              void run("waiting", () =>
                api.addAccountOAuth(name.trim(), email.trim(), found, oauthDonePage(appInfo)),
              )
            }
          />
        </>
      )}
    </section>
  );
}
