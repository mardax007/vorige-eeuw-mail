import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { api } from "../../api/client";
import { resetMockBackend } from "../../api/mock";
import { ADVANCED_TAPS } from "../help/HelpView";
import { withRights } from "./AgentSection";

async function start(isPhone = false) {
  const real = api.appInfo;
  vi.spyOn(api, "appInfo").mockImplementation(async () => ({ ...(await real()), isPhone }));
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("navigation", { name: "Mappen" });
  return user;
}

async function openSettings(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole("button", { name: "Instellingen" }));
  await screen.findByRole("heading", { name: "Instellingen" });
}

async function switchAdvancedOn() {
  await api.saveSettings({ ...(await api.getSettings()), advanced: true });
}

beforeEach(() => resetMockBackend());
afterEach(() => vi.restoreAllMocks());

describe("Geavanceerd, behind the version in Help (decision 38)", () => {
  it("is hidden at first, shows after seven taps and hides again after seven more", async () => {
    const user = await start();
    await openSettings(user);
    expect(screen.queryByRole("heading", { name: "Geavanceerd" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Help" }));
    const version = await screen.findByRole("button", { name: /^Versie / });
    for (let i = 1; i < ADVANCED_TAPS; i++) await user.click(version);
    expect(screen.queryByText("Geavanceerd staat aan, onder Instellingen.")).toBeNull();
    await user.click(version);
    expect(await screen.findByText("Geavanceerd staat aan, onder Instellingen.")).toBeTruthy();

    await openSettings(user);
    expect(await screen.findByRole("heading", { name: "Geavanceerd" })).toBeTruthy();
    expect((await api.getSettings()).advanced).toBe(true);

    await user.click(screen.getByRole("button", { name: "Help" }));
    const again = await screen.findByRole("button", { name: /^Versie / });
    for (let i = 0; i < ADVANCED_TAPS; i++) await user.click(again);
    expect(await screen.findByText("Geavanceerd staat uit.")).toBeTruthy();
    await openSettings(user);
    expect(screen.queryByRole("heading", { name: "Geavanceerd" })).toBeNull();
  });

  it("hides with its own button", async () => {
    await switchAdvancedOn();
    const user = await start();
    await openSettings(user);
    await user.click(await screen.findByRole("button", { name: "Geavanceerd verbergen" }));
    expect(screen.queryByRole("heading", { name: "Geavanceerd" })).toBeNull();
    expect((await api.getSettings()).advanced).toBe(false);
  });

  it("is never on a phone, even when switched on", async () => {
    await switchAdvancedOn();
    const user = await start(true);
    await openSettings(user);
    expect(screen.queryByRole("heading", { name: "Geavanceerd" })).toBeNull();
  });
});

describe("Toegang voor een AI-agent (decision 38)", () => {
  it("lists only the mailboxes' own addresses, off at first", async () => {
    await switchAdvancedOn();
    const user = await start();
    await openSettings(user);
    const enabled = await screen.findByRole("checkbox", { name: "Agent-toegang" });
    expect((enabled as HTMLInputElement).checked).toBe(false);
    expect(screen.getByRole("checkbox", { name: "ria.jansen@solcon.nl lezen" })).toBeTruthy();
    expect(screen.getByRole("checkbox", { name: "ria.jansen1950@gmail.com lezen" })).toBeTruthy();
    expect(screen.getAllByRole("checkbox", { name: / lezen$/ })).toHaveLength(2);
  });

  it("saves Lezen, Concepten maken and Versturen per address, Versturen bringing Concepten", async () => {
    await switchAdvancedOn();
    const user = await start();
    await openSettings(user);
    await user.click(await screen.findByRole("checkbox", { name: "Agent-toegang" }));

    const send = screen.getByRole("checkbox", { name: "Versturen vanaf ria.jansen@solcon.nl" }) as HTMLInputElement;
    expect(send.disabled).toBe(true);
    await user.click(screen.getByRole("checkbox", { name: "ria.jansen@solcon.nl lezen" }));
    expect((await api.agentState()).settings).toEqual({
      enabled: true,
      addresses: [{ email: "ria.jansen@solcon.nl", drafts: false, send: false }],
    });

    await user.click(screen.getByRole("checkbox", { name: "Versturen vanaf ria.jansen@solcon.nl" }));
    const drafts = screen.getByRole("checkbox", { name: "Concepten maken vanaf ria.jansen@solcon.nl" }) as HTMLInputElement;
    expect(drafts.checked).toBe(true);
    expect(drafts.disabled).toBe(true);
    expect((await api.agentState()).settings.addresses).toEqual([{ email: "ria.jansen@solcon.nl", drafts: true, send: true }]);

    await user.click(screen.getByRole("checkbox", { name: "ria.jansen@solcon.nl lezen" }));
    expect((await api.agentState()).settings.addresses).toEqual([]);
    expect((screen.getByRole("checkbox", { name: "Versturen vanaf ria.jansen@solcon.nl" }) as HTMLInputElement).checked).toBe(false);
  });

  it("offers addresses found in the mail and adds one to its mailbox, after which it can be ticked", async () => {
    await switchAdvancedOn();
    const user = await start();
    await openSettings(user);
    await screen.findByRole("heading", { name: "Gevonden in uw mail" });
    expect(screen.queryByRole("checkbox", { name: "ria@jansen-familie.nl lezen" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "ria@jansen-familie.nl toevoegen aan Ria Jansen" }));
    expect(await screen.findByRole("checkbox", { name: "ria@jansen-familie.nl lezen" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "ria@jansen-familie.nl toevoegen aan Ria Jansen" })).toBeNull();
    const ria = (await api.listAccounts()).find((a) => a.displayName === "Ria Jansen");
    expect(ria?.addresses).toContain("ria@jansen-familie.nl");
  });

  it("shows the agent's last calls, a refused one with its code", async () => {
    await switchAdvancedOn();
    await api.saveAgentSettings({ enabled: true, addresses: [] });
    const user = await start();
    await openSettings(user);
    const heading = await screen.findByRole("heading", { name: "Laatste acties van de agent" });
    const list = heading.nextElementSibling as HTMLElement;
    expect(within(list).getByText(/send_draft · geweigerd \(VEM-AGENT-DENY-01\)/)).toBeTruthy();
    expect(within(list).getByText(/read_message · Voorbeeld/)).toBeTruthy();
  });

  it("copies the settings for Claude", async () => {
    await switchAdvancedOn();
    const user = await start();
    await openSettings(user);
    await user.click(await screen.findByRole("button", { name: "Instellingen voor Claude kopiëren" }));
    expect(await screen.findByText("De instellingen staan klaar om te plakken.")).toBeTruthy();
    // user-event puts its own clipboard in place; what was copied can be read back from it.
    const copied = JSON.parse(await navigator.clipboard.readText());
    expect(copied.mcpServers["vorige-eeuw-mail"].args[0]).toBe("--data");
  });
});

describe("withRights", () => {
  it("adds, changes and removes one address and leaves the others", () => {
    const list = [{ email: "a@x.nl", drafts: true, send: false }];
    expect(withRights(list, "b@x.nl", { read: true, drafts: false, send: true })).toEqual([
      { email: "a@x.nl", drafts: true, send: false },
      { email: "b@x.nl", drafts: true, send: true },
    ]);
    expect(withRights(list, "a@x.nl", { read: false, drafts: true, send: true })).toEqual([]);
  });
});
