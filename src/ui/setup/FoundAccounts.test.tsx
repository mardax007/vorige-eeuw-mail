import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { api } from "../../api/client";
import { resetMockBackend } from "../../api/mock";
import { createSampleState } from "../../api/mock/data";
import type { MockState } from "../../api/mock/state";

afterEach(() => vi.restoreAllMocks());

/** The very first start on a computer that has other mail programs (decision 40). */
function startEmpty(change: Partial<MockState> = {}) {
  resetMockBackend({ ...createSampleState(), accounts: [], folders: [], messages: [], ...change });
  render(<App />);
  return userEvent.setup();
}

const add = (email: string) => screen.findByRole("button", { name: `Toevoegen: ${email}` });
const PASSWORD = "Wachtwoord van uw e-mail";

async function typePassword(user: ReturnType<typeof userEvent.setup>, password: string) {
  await user.type(await screen.findByLabelText(PASSWORD), password);
  await user.click(screen.getByRole("button", { name: "Postvak toevoegen" }));
}

describe("addresses found on this computer", () => {
  it("are listed with their program, above the form, without a server name", async () => {
    startEmpty();
    expect(await screen.findByRole("heading", { name: "Gevonden op deze computer" })).toBeTruthy();
    expect(screen.getByText("uit Outlook")).toBeTruthy();
    expect(screen.getByText("uit Windows Live Mail")).toBeTruthy();
    expect(screen.getByLabelText("Uw e-mailadres")).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/imap|smtp|server/i);
  });

  it("one press and the password are enough when the name is known", async () => {
    const spy = vi.spyOn(api, "addAccount");
    const user = startEmpty({ importSources: [] });
    await user.click(await add("ria.jansen@solcon.nl"));
    await typePassword(user, "goed");
    await waitFor(() => expect(spy).toHaveBeenCalled());
    expect(spy.mock.calls[0].slice(0, 3)).toEqual(["Ria Jansen", "ria.jansen@solcon.nl", "goed"]);
  });

  it("asks only for the name when the other program has none", async () => {
    const lookup = vi.spyOn(api, "lookupSettings");
    const user = startEmpty();
    await user.click(await add("kees@solcon.nl"));
    expect(await screen.findByText("Vul uw naam in.")).toBeTruthy();
    expect((screen.getByLabelText("Uw e-mailadres") as HTMLInputElement).value).toBe("kees@solcon.nl");
    expect(lookup).not.toHaveBeenCalled();
    await user.type(screen.getByLabelText("Uw naam"), "Kees");
    await user.click(screen.getByRole("button", { name: "Verder" }));
    expect(await screen.findByLabelText(PASSWORD)).toBeTruthy();
  });

  it("leaves the form alone when the search fails", async () => {
    vi.spyOn(api, "findMailAccounts").mockRejectedValue({ code: "VEM-APP-CMD-01" });
    startEmpty();
    expect(await screen.findByLabelText("Uw naam")).toBeTruthy();
    await waitFor(() => expect(screen.queryByText(/Even kijken welke/)).toBeNull());
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByText("Gevonden op deze computer")).toBeNull();
  });

  it("says where an unknown host came from before the password goes there", async () => {
    const settings = await api.lookupSettings("ria@eigen-domein.nl");
    vi.spyOn(api, "lookupSettings").mockResolvedValue({ ...settings, source: "pc", smtpHost: "smtp.elders.example" });
    const user = startEmpty();
    await user.click(await add("ria.jansen@solcon.nl"));
    expect(await screen.findByText(/stond in het oude mailprogramma op deze computer/)).toBeTruthy();
    expect(screen.getByText(/mail\.hosting-voorbeeld\.example en smtp\.elders\.example/)).toBeTruthy();
    expect(screen.queryByLabelText(PASSWORD)).toBeNull();
  });
});

describe("after a mailbox was added", () => {
  it("offers the other address and the old mail, and never carries the name over", async () => {
    const user = startEmpty();
    await user.click(await add("ria.jansen@solcon.nl"));
    await typePassword(user, "goed");
    expect(await screen.findByRole("heading", { name: "ria.jansen@solcon.nl is toegevoegd" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Toevoegen: ria.jansen@solcon.nl" })).toBeNull();
    expect(screen.getByText(/^Outlook\.pst/)).toBeTruthy();
    await user.click(await add("kees@solcon.nl"));
    expect((await screen.findByLabelText("Uw naam") as HTMLInputElement).value).toBe("");
  });

  it("opens the import from there", async () => {
    const user = startEmpty({ foundAccounts: [{ email: "ria.jansen@solcon.nl", name: "Ria", program: "outlook" }] });
    await user.click(await add("ria.jansen@solcon.nl"));
    await typePassword(user, "goed");
    await screen.findByRole("heading", { name: "Oude mail op deze computer" });
    const main = document.querySelector(".setup-done") as HTMLElement;
    await user.click([...main.querySelectorAll("button")].find((b) => b.textContent === "Oude mail ophalen") as HTMLElement);
    expect(await screen.findByRole("heading", { name: "Oude mail ophalen" })).toBeTruthy();
  });

  it("goes straight to the mail when nothing is left", async () => {
    const user = startEmpty({
      foundAccounts: [{ email: "ria.jansen@solcon.nl", name: "Ria", program: "outlook" }],
      importSources: [],
    });
    await user.click(await add("ria.jansen@solcon.nl"));
    await typePassword(user, "goed");
    expect(await screen.findByRole("navigation", { name: "Mappen" })).toBeTruthy();
  });
});

describe("the user name", () => {
  it("shows only after a refused login", async () => {
    const spy = vi.spyOn(api, "addAccount");
    const user = startEmpty({ importSources: [] });
    await user.click(await add("ria.jansen@solcon.nl"));
    await screen.findByLabelText(PASSWORD);
    expect(screen.queryByLabelText("Gebruikersnaam")).toBeNull();
    await typePassword(user, "fout");
    const box = (await screen.findByLabelText("Gebruikersnaam")) as HTMLInputElement;
    expect(box.value).toBe("ria.jansen@solcon.nl");
    await user.clear(box);
    await user.click(screen.getByRole("button", { name: "Postvak toevoegen" }));
    expect(screen.getByText("Vul de gebruikersnaam in.")).toBeTruthy();
    await user.type(box, "rjansen");
    await user.clear(screen.getByLabelText(PASSWORD));
    await typePassword(user, "goed");
    await waitFor(() => expect(spy).toHaveBeenCalledTimes(2));
    expect(spy.mock.calls[1][3]).toMatchObject({ username: "rjansen" });
  });

  it("tries the address itself when the name from the old program is refused", async () => {
    const settings = await api.lookupSettings("ria.jansen@solcon.nl");
    vi.spyOn(api, "lookupSettings").mockResolvedValue({ ...settings, username: "oud123" });
    const real = api.addAccount;
    const spy = vi.spyOn(api, "addAccount").mockImplementation((n, e, p, s) =>
      s.username === "oud123" ? Promise.reject({ code: "VEM-IMAP-LOGIN-01" }) : real(n, e, p, s),
    );
    const user = startEmpty({ importSources: [] });
    await user.click(await add("ria.jansen@solcon.nl"));
    await typePassword(user, "goed");
    expect(await screen.findByRole("heading", { name: "ria.jansen@solcon.nl is toegevoegd" })).toBeTruthy();
    expect(spy.mock.calls.map((c) => c[3].username)).toEqual(["oud123", "ria.jansen@solcon.nl"]);
  });

  it("changes only the sending name when only sending was refused, and gives fitting advice", async () => {
    const refusal = { code: "VEM-SMTP-LOGIN-01", serverReply: "535 5.7.8 Error: authentication failed" };
    const spy = vi.spyOn(api, "addAccount").mockRejectedValueOnce(refusal);
    const user = startEmpty({ importSources: [] });
    await user.click(await add("ria.jansen@solcon.nl"));
    await typePassword(user, "goed");
    expect(await screen.findByText(/Uw postvak is nog niet toegevoegd/)).toBeTruthy();
    expect(screen.queryByText(/Postvak UIT/)).toBeNull();
    const box = await screen.findByLabelText("Gebruikersnaam");
    await user.clear(box);
    await user.type(box, "rjansen");
    await user.click(screen.getByRole("button", { name: "Postvak toevoegen" }));
    await waitFor(() => expect(spy).toHaveBeenCalledTimes(2));
    expect(spy.mock.calls[1][3]).toMatchObject({ username: "ria.jansen@solcon.nl", smtpUsername: "rjansen" });
  });
});

describe("mix-ups between two addresses", () => {
  it("never gives one person's name to the next address", async () => {
    const user = startEmpty();
    await user.click(await add("ria.jansen@solcon.nl"));
    await user.click(await screen.findByRole("button", { name: "Ander adres" }));
    await user.click(await add("kees@solcon.nl"));
    expect(await screen.findByText("Vul uw naam in.")).toBeTruthy();
    expect((screen.getByLabelText("Uw naam") as HTMLInputElement).value).toBe("");
  });

  it("keeps the address as it was while its settings are looked up", async () => {
    vi.spyOn(api, "lookupSettings").mockReturnValue(new Promise(() => undefined));
    const user = startEmpty({ foundAccounts: [] });
    await user.type(await screen.findByLabelText("Uw naam"), "Jan");
    const box = screen.getByLabelText("Uw e-mailadres") as HTMLInputElement;
    await user.type(box, "jan@solcon.nl{Enter}");
    await screen.findByText("Even zoeken…");
    await user.type(box, "x");
    expect(box.value).toBe("jan@solcon.nl");
  });
});

describe("a slow search", () => {
  it("still names the old mail, and does not offer the added address again", async () => {
    const sources = createSampleState().importSources;
    const found = createSampleState().foundAccounts;
    vi.spyOn(api, "findImportSources").mockImplementation(() => new Promise((r) => setTimeout(() => r(sources), 900)));
    vi.spyOn(api, "findMailAccounts").mockImplementation(() => new Promise((r) => setTimeout(() => r(found), 900)));
    const user = startEmpty();
    await user.type(await screen.findByLabelText("Uw naam"), "Ria");
    await user.type(screen.getByLabelText("Uw e-mailadres"), "ria.jansen@solcon.nl{Enter}");
    await typePassword(user, "goed");
    expect(await screen.findByRole("heading", { name: "Oude mail op deze computer" }, { timeout: 4000 })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Toevoegen: ria.jansen@solcon.nl" })).toBeNull();
    expect(await add("kees@solcon.nl")).toBeTruthy();
  });

  it("leaves a way to the mail when a second address is started and not finished", async () => {
    const user = startEmpty();
    await user.click(await add("ria.jansen@solcon.nl"));
    await typePassword(user, "goed");
    await screen.findByRole("heading", { name: "ria.jansen@solcon.nl is toegevoegd" });
    await user.click(await add("kees@solcon.nl"));
    expect(screen.queryByText("Welkom bij Vorige Eeuw Mail")).toBeNull();
    await user.click(await screen.findByRole("button", { name: "Naar mijn mail" }));
    expect(await screen.findByRole("navigation", { name: "Mappen" })).toBeTruthy();
  });
});
