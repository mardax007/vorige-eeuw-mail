import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { api } from "../../api/client";
import { resetMockBackend } from "../../api/mock";
import { createSampleState } from "../../api/mock/data";

beforeEach(() => {
  resetMockBackend({ ...createSampleState(), accounts: [], folders: [], messages: [], foundAccounts: [], importSources: [] });
});

afterEach(() => vi.restoreAllMocks());

async function fillAddress(name: string, email: string) {
  const user = userEvent.setup();
  render(<App />);
  await user.type(await screen.findByLabelText("Uw naam"), name);
  await user.type(screen.getByLabelText("Uw e-mailadres"), email);
  await user.click(screen.getByRole("button", { name: "Verder" }));
  return user;
}

describe("first run", () => {
  it("welcomes and asks for name and address first", async () => {
    render(<App />);
    expect(await screen.findByText("Welkom bij Vorige Eeuw Mail")).toBeTruthy();
    expect(screen.getByLabelText("Uw naam")).toBeTruthy();
    expect(screen.getByLabelText("Uw e-mailadres")).toBeTruthy();
    expect(screen.queryByLabelText("Wachtwoord van uw e-mail")).toBeNull();
  });
});

describe("password route", () => {
  it("asks for the password after the lookup and shows a refused login per errors.md", async () => {
    const user = await fillAddress("Ria", "ria@solcon.nl");
    await user.type(await screen.findByLabelText("Wachtwoord van uw e-mail"), "fout");
    await user.click(screen.getByRole("button", { name: "Postvak toevoegen" }));
    expect(await screen.findByText("Inloggen bij uw postvak is niet gelukt.")).toBeTruthy();
    expect(document.querySelector("pre.error-reply")?.textContent).toBe(
      "a1 NO [AUTHENTICATIONFAILED] Authentication failed.",
    );
  });

  it("adds the mailbox with a good password and opens the mail screen", async () => {
    const user = await fillAddress("Ria", "ria@solcon.nl");
    await user.type(await screen.findByLabelText("Wachtwoord van uw e-mail"), "goed");
    await user.click(screen.getByRole("button", { name: "Postvak toevoegen" }));
    expect(await screen.findByRole("navigation", { name: "Mappen" })).toBeTruthy();
  });

  it("shows all mail after a next mailbox whose folders are not in yet", async () => {
    resetMockBackend({ ...createSampleState(), foundAccounts: [] });
    const user = userEvent.setup();
    render(<App />);
    await screen.findByRole("navigation", { name: "Mappen" });
    await user.click(screen.getAllByRole("button", { name: /^Verzonden items/ })[0]);
    await user.click(screen.getByRole("button", { name: "Instellingen" }));
    await user.click(await screen.findByRole("button", { name: "Postvak toevoegen" }));
    vi.spyOn(api, "listFolders").mockImplementation(async (id) => (id === null ? createSampleState().folders.map((f) => ({ ...f, unread: 0, total: 0, synced: true })) : []));
    await user.type(await screen.findByLabelText("Uw naam"), "Piet");
    await user.type(screen.getByLabelText("Uw e-mailadres"), "piet@solcon.nl{Enter}");
    await user.type(await screen.findByLabelText("Wachtwoord van uw e-mail"), "goed{Enter}");
    expect(await screen.findByRole("heading", { name: "Alle postvakken" })).toBeTruthy();
  });

  it("asks before a password goes to a guessed host", async () => {
    const user = await fillAddress("Ria", "ria@eigen-domein.nl");
    expect(await screen.findByText(/mail\.hosting-voorbeeld\.example/)).toBeTruthy();
    expect(screen.queryByLabelText("Wachtwoord van uw e-mail")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Ja, doorgaan" }));
    expect(await screen.findByLabelText("Wachtwoord van uw e-mail")).toBeTruthy();
  });
});

describe("the way back", () => {
  async function openSetup() {
    resetMockBackend({ ...createSampleState(), foundAccounts: [], importSources: [] });
    const user = userEvent.setup();
    render(<App />);
    await screen.findByRole("navigation", { name: "Mappen" });
    await user.click(screen.getByRole("button", { name: "Instellingen" }));
    await user.click(await screen.findByRole("button", { name: "Postvak toevoegen" }));
    await screen.findByLabelText("Uw naam");
    return user;
  }
  const backToMail = () => screen.getByRole("button", { name: /Terug naar/ });

  it("is on top of every step, as on every other page", async () => {
    const user = await openSetup();
    expect(backToMail()).toBeTruthy();
    await user.type(screen.getByLabelText("Uw naam"), "Piet");
    await user.type(screen.getByLabelText("Uw e-mailadres"), "piet@solcon.nl{Enter}");
    await screen.findByLabelText("Wachtwoord van uw e-mail");
    await user.click(backToMail());
    expect(await screen.findByRole("navigation", { name: "Mappen" })).toBeTruthy();
  });

  it("works while the settings are looked up, and the late answer changes nothing", async () => {
    const user = await openSetup();
    let answer: (e: Error) => void = () => undefined;
    vi.spyOn(api, "lookupSettings").mockReturnValue(new Promise((_, reject) => { answer = reject; }));
    await user.type(screen.getByLabelText("Uw naam"), "Piet");
    await user.type(screen.getByLabelText("Uw e-mailadres"), "piet@solcon.nl{Enter}");
    await user.click(backToMail());
    answer(new Error("too late"));
    expect(await screen.findByRole("navigation", { name: "Mappen" })).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("stops a browser sign-in that is left", async () => {
    const user = await openSetup();
    vi.spyOn(api, "addAccountOAuth").mockReturnValue(new Promise(() => undefined));
    const stop = vi.spyOn(api, "cancelSignIn");
    await user.type(screen.getByLabelText("Uw naam"), "Piet");
    await user.type(screen.getByLabelText("Uw e-mailadres"), "piet@gmail.com{Enter}");
    await user.click(await screen.findByRole("button", { name: "Inloggen met Google" }));
    await screen.findByRole("button", { name: "Stoppen" });
    await user.click(backToMail());
    await waitFor(() => expect(stop).toHaveBeenCalled());
  });

  it("is not there on the very first start", async () => {
    render(<App />);
    await screen.findByText("Welkom bij Vorige Eeuw Mail");
    expect(screen.queryByRole("button", { name: /Terug naar/ })).toBeNull();
  });
});

describe("Google and Microsoft", () => {
  it("shows Inloggen met Google instead of a password, and waits for the browser", async () => {
    const spy = vi.spyOn(api, "addAccountOAuth");
    const user = await fillAddress("Ria", "ria@gmail.com");
    const button = await screen.findByRole("button", { name: "Inloggen met Google" });
    expect(screen.queryByLabelText("Wachtwoord van uw e-mail")).toBeNull();
    await user.click(button);
    expect(
      await screen.findByText("Log in via het venster van uw internetprogramma. Kom daarna hier terug."),
    ).toBeTruthy();
    expect(spy.mock.calls[0][3]).toBe(
      "U bent ingelogd. U kunt dit venster sluiten en teruggaan naar Vorige Eeuw Mail.",
    );
    expect(await screen.findByRole("navigation", { name: "Mappen" }, { timeout: 3000 })).toBeTruthy();
  });

  it("falls back to an app password when Google sign-in is not available", async () => {
    vi.spyOn(api, "oauthAvailable").mockResolvedValue(false);
    await fillAddress("Ria", "ria@gmail.com");
    expect(await screen.findByText(/U maakt bij Google een app-wachtwoord/)).toBeTruthy();
    const user = userEvent.setup();
    const page = vi.spyOn(api, "openGoogleAppPasswords");
    await user.click(screen.getByRole("button", { name: "App-wachtwoord maken" }));
    expect(page).toHaveBeenCalled();
    // As Google shows it, in groups of four: the spaces are left out.
    const add = vi.spyOn(api, "addAccount");
    await user.type(screen.getByLabelText("App-wachtwoord van Google"), "abcd efgh ijkl mnop");
    await user.click(screen.getByRole("button", { name: "Postvak toevoegen" }));
    expect(JSON.stringify(add.mock.calls[0])).toContain("abcdefghijklmnop");
  });

  it("says plainly that Microsoft mailboxes cannot be opened yet and only offers another address", async () => {
    const spy = vi.spyOn(api, "addAccount");
    const user = await fillAddress("Ria", "ria@outlook.com");
    expect(await screen.findByText(/Dit soort postvak \(Outlook\.com, Hotmail, Live\) kan het programma nog niet openen/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Inloggen met Microsoft" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Postvak toevoegen" })).toBeNull();
    expect(screen.queryByLabelText("Wachtwoord van uw e-mail")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Ander adres" }));
    expect(await screen.findByLabelText("Uw e-mailadres")).toBeTruthy();
    expect(spy).not.toHaveBeenCalled();
  });

  it("stops a waiting browser sign-in with Stoppen and shows no error", async () => {
    const user = await fillAddress("Ria", "ria@gmail.com");
    await user.click(await screen.findByRole("button", { name: "Inloggen met Google" }));
    await user.click(await screen.findByRole("button", { name: "Stoppen" }));
    expect(await screen.findByRole("button", { name: "Inloggen met Google" })).toBeTruthy();
    expect(screen.queryByText("Inloggen met Google of Microsoft is niet afgemaakt.")).toBeNull();
    expect(screen.queryByRole("navigation", { name: "Mappen" })).toBeNull();
  });

  it("can show the password while typing it", async () => {
    const user = await fillAddress("Ria", "ria@solcon.nl");
    const box = (await screen.findByLabelText("Wachtwoord van uw e-mail")) as HTMLInputElement;
    expect(box.type).toBe("password");
    await user.click(screen.getByLabelText("Wachtwoord laten zien"));
    expect(box.type).toBe("text");
  });

  it("shows the sign-in error in the normal error box", async () => {
    vi.spyOn(api, "addAccountOAuth").mockRejectedValue({ code: "VEM-AUTH-LOGIN-01", detail: "timed out" });
    const user = await fillAddress("Ria", "ria@gmail.com");
    await user.click(await screen.findByRole("button", { name: "Inloggen met Google" }));
    expect(await screen.findByText("Inloggen met Google of Microsoft is niet afgemaakt.")).toBeTruthy();
    expect(screen.getByText("Code: VEM-AUTH-LOGIN-01")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Inloggen met Google" })).toBeTruthy();
  });
});

describe("shell texts", () => {
  it("sends the Dutch tray and notification texts once at start", async () => {
    const spy = vi.spyOn(api, "setShellTexts");
    render(<App />);
    await waitFor(() => expect(spy).toHaveBeenCalled());
    expect(spy.mock.calls[0][0]).toEqual({
      open: "Vorige Eeuw Mail openen",
      quit: "Afsluiten",
      newMail: "Nieuwe e-mail",
      newMailMany: "{count} nieuwe e-mails",
      stillRunning: "Vorige Eeuw Mail blijft nieuwe mail ophalen. U vindt het rechtsonder bij de klok.",
      watching: "Vorige Eeuw Mail kijkt of er nieuwe mail is",
      watchingChannel: "Kijken naar nieuwe mail",
      newMailChannel: "Nieuwe mail",
      agentSendingTitle: "De agent verstuurt een bericht",
      agentSending: "\"{subject}\" aan {to}. Terughalen kan nog even in Postvak UIT.",
    });
  });

  it("ignores a failure to hand them over", async () => {
    vi.spyOn(api, "setShellTexts").mockRejectedValue({ code: "VEM-APP-CMD-01" });
    render(<App />);
    expect(await screen.findByText("Welkom bij Vorige Eeuw Mail")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
