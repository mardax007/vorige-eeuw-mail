import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { api } from "../../api/client";
import { resetMockBackend } from "../../api/mock";
import { createSampleState } from "../../api/mock/data";
import * as scanner from "../../api/scanner";

vi.mock("../../api/scanner", async (original) => {
  const real = await original<typeof import("../../api/scanner")>();
  return { ...real, askCamera: vi.fn(real.askCamera), scanCode: vi.fn(real.scanCode) };
});

const LINK = "Koppelen met mijn computer";
const PASSWORD = "Wachtwoord van uw e-mail";

function emptyApp() {
  return { ...createSampleState(), accounts: [], folders: [], messages: [], foundAccounts: [], importSources: [] };
}

async function start(isPhone = true) {
  const real = api.appInfo;
  vi.spyOn(api, "appInfo").mockImplementation(async () => ({ ...(await real()), isPhone }));
  const user = userEvent.setup();
  render(<App />);
  await screen.findByText("Welkom bij Vorige Eeuw Mail");
  return user;
}

beforeEach(() => {
  resetMockBackend(emptyApp());
  vi.clearAllMocks();
});
afterEach(() => vi.restoreAllMocks());

describe("the first start on a phone", () => {
  it("offers the PC's mailboxes after its code, asks only the password, and links the phone", async () => {
    const pair = vi.spyOn(api, "pairWithCode");
    const user = await start();
    await user.click(screen.getByRole("button", { name: LINK }));
    await user.click(await screen.findByRole("button", { name: "Toevoegen: jan@solcon.nl" }));
    expect(pair).not.toHaveBeenCalled();
    await user.type(await screen.findByLabelText(PASSWORD), "goed{Enter}");
    expect(await screen.findByRole("heading", { name: "jan@solcon.nl is toegevoegd" })).toBeTruthy();
    expect(screen.getByText("De telefoon is gekoppeld. Uw contactpersonen komen er zo op.")).toBeTruthy();
    expect(pair).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("button", { name: "Toevoegen: jan@solcon.nl" })).toBeNull();
    expect(screen.getByRole("button", { name: "Toevoegen: jan@xs4all.nl" })).toBeTruthy();
  });

  it("says which mailbox still links the phone when another one was added first", async () => {
    const user = await start();
    await user.click(screen.getByRole("button", { name: LINK }));
    await user.click(await screen.findByRole("button", { name: "Toevoegen: jan@xs4all.nl" }));
    // A host the lookup does not know is shown first.
    await user.click(await screen.findByRole("button", { name: "Ja, doorgaan" }));
    await user.type(await screen.findByLabelText(PASSWORD), "goed{Enter}");
    expect(await screen.findByText(/nog niet gekoppeld met uw computer. Voeg daarvoor ook jan@solcon.nl toe/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Toevoegen: jan@solcon.nl" }));
    await user.type(await screen.findByLabelText(PASSWORD), "goed{Enter}");
    expect(await screen.findByText("De telefoon is gekoppeld. Uw contactpersonen komen er zo op.")).toBeTruthy();
    expect(screen.queryByText(/nog niet gekoppeld/)).toBeNull();
  });

  it("goes back to the welcome screen after the last mailbox is removed", async () => {
    const sample = createSampleState();
    resetMockBackend({ ...sample, accounts: sample.accounts.slice(0, 1) });
    const real = api.appInfo;
    vi.spyOn(api, "appInfo").mockImplementation(async () => ({ ...(await real()), isPhone: true }));
    const user = userEvent.setup();
    render(<App />);
    await user.click((await screen.findAllByRole("button", { name: /^Instellingen van / }))[0]);
    await user.click(await screen.findByRole("button", { name: "Postvak verwijderen" }));
    await user.click(await screen.findByRole("button", { name: "Ja, verwijderen" }));
    expect(await screen.findByText("Welkom bij Vorige Eeuw Mail")).toBeTruthy();
    expect(screen.getByRole("button", { name: LINK })).toBeTruthy();
  });

  it("goes straight to the password when the PC has one mailbox", async () => {
    vi.spyOn(api, "readPairCode").mockResolvedValue({
      account: "jan@solcon.nl",
      addresses: [{ name: "Jan", email: "jan@solcon.nl" }],
    });
    const user = await start();
    await user.click(screen.getByRole("button", { name: LINK }));
    await user.type(await screen.findByLabelText(PASSWORD), "goed{Enter}");
    expect(await screen.findByText("De telefoon is gekoppeld. Uw contactpersonen komen er zo op.")).toBeTruthy();
  });

  it("keeps the mailbox when linking fails, and says so", async () => {
    vi.spyOn(api, "pairWithCode").mockRejectedValue({ code: "VEM-PAIR-READ-01" });
    const user = await start();
    await user.click(screen.getByRole("button", { name: LINK }));
    await user.click(await screen.findByRole("button", { name: "Toevoegen: jan@solcon.nl" }));
    await user.type(await screen.findByLabelText(PASSWORD), "goed{Enter}");
    expect(await screen.findByRole("heading", { name: "jan@solcon.nl is toegevoegd" })).toBeTruthy();
    expect(screen.getByText("Deze code is geen koppelcode van Vorige Eeuw Mail.")).toBeTruthy();
    expect(screen.queryByText(/De telefoon is gekoppeld/)).toBeNull();
  });

  it("says what is wrong with another code, and how to allow the camera", async () => {
    vi.mocked(scanner.scanCode).mockResolvedValueOnce("https://example.test/");
    const user = await start();
    await user.click(screen.getByRole("button", { name: LINK }));
    expect(await screen.findByText("Deze code is geen koppelcode van Vorige Eeuw Mail.")).toBeTruthy();
    vi.mocked(scanner.askCamera).mockResolvedValueOnce(false);
    await user.click(screen.getByRole("button", { name: LINK }));
    expect(await screen.findByRole("button", { name: "Instellingen openen" })).toBeTruthy();
  });

  it("still works without a PC", async () => {
    await start();
    expect(screen.getByLabelText("Uw naam")).toBeTruthy();
  });

  it("is not offered on the PC itself", async () => {
    await start(false);
    expect(screen.queryByRole("button", { name: LINK })).toBeNull();
  });
});

describe("Telefoon koppelen with another mailbox on the phone", () => {
  it("adds the PC's mailbox first, instead of only refusing the code", async () => {
    resetMockBackend({ ...createSampleState(), foundAccounts: [] });
    const real = api.appInfo;
    vi.spyOn(api, "appInfo").mockImplementation(async () => ({ ...(await real()), isPhone: true }));
    vi.spyOn(api, "pairWithCode").mockRejectedValueOnce({ code: "VEM-PAIR-FIND-01", detail: "jan@solcon.nl" });
    const user = userEvent.setup();
    render(<App />);
    const nav = await screen.findByRole("navigation", { name: "Mappen" });
    await user.click(within(nav).getByRole("button", { name: "Telefoon koppelen" }));
    await user.click(await screen.findByRole("button", { name: "Code scannen" }));
    expect(await screen.findByRole("button", { name: "Toevoegen: jan@solcon.nl" })).toBeTruthy();
  });
});
