import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../../App";
import { api } from "../../../api/client";
import { resetMockBackend } from "../../../api/mock";

async function renderApp() {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("navigation", { name: "Mappen" });
  return user;
}

async function openList(user: ReturnType<typeof userEvent.setup>, name: string) {
  await user.click(await screen.findByRole("button", { name: /^Nieuwsbrieven/ }));
  await user.click(await screen.findByRole("button", { name: new RegExp(name) }));
  return screen.findByRole("group", { name: "Waar komt deze nieuwsbrief?" });
}

beforeEach(() => resetMockBackend());
afterEach(() => vi.restoreAllMocks());

describe("Nieuwsbrieven (decision 39)", () => {
  it("lists the mailbox's newsletters and sets one apart from Postvak IN", async () => {
    const user = await renderApp();
    await user.click((await screen.findAllByRole("button", { name: /^Postvak IN/ }))[0]);
    expect(await screen.findByRole("button", { name: /Deze week in de aanbieding/ })).toBeTruthy();

    await user.click(screen.getByRole("button", { name: /^Nieuwsbrieven/ }));
    expect(await screen.findByRole("heading", { name: "Nieuwsbrieven" })).toBeTruthy();
    expect(screen.getByRole("button", { name: /Kerkblad De Brug/ })).toBeTruthy();
    expect(screen.getByRole("button", { name: /Nieuwsbrief Tennisclub Smash/ })).toBeTruthy();

    const where = await openList(user, "Webwinkel Voorbeeld");
    expect(await screen.findByRole("button", { name: /Alleen dit weekend/ })).toBeTruthy();
    expect(within(where).getByRole("radio", { name: /In Postvak IN/ })).toHaveProperty("checked", true);
    await user.click(within(where).getByRole("radio", { name: /Apart, onder Nieuwsbrieven/ }));
    await waitFor(() => expect(within(where).getByRole("radio", { name: /Apart, onder Nieuwsbrieven/ })).toHaveProperty("checked", true));
    // Its two unread messages now count under Nieuwsbrieven, not in Postvak IN.
    expect(await screen.findByRole("button", { name: /^Nieuwsbrieven.*2 ongelezen/ })).toBeTruthy();

    await user.click(screen.getAllByRole("button", { name: /^Postvak IN/ })[0]);
    await screen.findByRole("button", { name: /Koffie donderdag\?/ });
    expect(screen.queryByRole("button", { name: /Deze week in de aanbieding/ })).toBeNull();
  });

  it("deletes all mail of a list, with new mail too, and undo turns both back", async () => {
    const user = await renderApp();
    await openList(user, "Webwinkel Voorbeeld");
    await user.click(screen.getByRole("button", { name: "Alles verwijderen" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText("Alle 3 berichten van Webwinkel Voorbeeld naar Verwijderde items zetten?")).toBeTruthy();
    await user.click(within(dialog).getByRole("checkbox", { name: /Ook nieuwe mail/ }));
    await user.click(within(dialog).getByRole("button", { name: "Ja, verwijderen" }));

    expect(await screen.findByText("3 berichten zijn naar Verwijderde items gezet.")).toBeTruthy();
    expect(await screen.findByText(/Nieuwe mail van deze nieuwsbrief gaat meteen naar Verwijderde items/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Alleen dit weekend/ })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Ongedaan maken" }));
    expect(await screen.findByRole("button", { name: /Alleen dit weekend/ })).toBeTruthy();
    await waitFor(() => expect(screen.queryByText(/gaat meteen naar Verwijderde items/)).toBeNull());
  });

  it("mutes a list: out of Postvak IN, not counted, and can be turned back", async () => {
    const user = await renderApp();
    await openList(user, "Webwinkel Voorbeeld");
    await user.click(screen.getByRole("button", { name: "Stil zetten" }));
    expect(await screen.findByText(/Stil: geen melding bij nieuwe mail/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Nieuwsbrieven.*ongelezen/ })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Niet meer stil" }));
    await waitFor(() => expect(screen.queryByText(/Stil: geen melding/)).toBeNull());
  });

  it("unsubscribes by mail from the line above an open newsletter", async () => {
    const user = await renderApp();
    await user.click((await screen.findAllByRole("button", { name: /^Postvak IN/ }))[0]);
    await user.click(await screen.findByRole("button", { name: /Nieuwsbrief november/ }));
    expect(await screen.findByText(/Nieuwsbrief: Nieuwsbrief Tennisclub Smash/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Afmelden" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText(/stuurt het programma een kort bericht aan de afzender/)).toBeTruthy();
    await user.click(within(dialog).getByRole("button", { name: "Ja, afmelden" }));
    expect(await screen.findByText(/Het afmeldbericht staat in Postvak UIT/)).toBeTruthy();
    await waitFor(() => expect(screen.queryByRole("button", { name: "Afmelden" })).toBeNull());
  });

  it("says first that the sender's page opens in the browser, and only then opens it", async () => {
    const open = vi.spyOn(api, "openUnsubscribePage");
    const user = await renderApp();
    await openList(user, "Kerkblad De Brug");
    await user.click(screen.getByRole("button", { name: "Afmelden" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText("De afmeldpagina van Kerkblad De Brug gaat open in uw browser. Volg daar de stappen.")).toBeTruthy();
    expect(open).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Pagina openen" }));
    expect(await screen.findByText("De afmeldpagina staat open in uw browser.")).toBeTruthy();
    expect(open).toHaveBeenCalledWith("l-kerk");
  });

  it("keeps the server's Nieuwsbrieven folder out of Meer mappen", async () => {
    const user = await renderApp();
    const where = await openList(user, "Kerkblad De Brug");
    await user.click(within(where).getByRole("radio", { name: /Apart, ook op de server/ }));
    await waitFor(() => expect(within(where).getByRole("radio", { name: /ook op de server/ })).toHaveProperty("checked", true));
    const more = screen.getAllByRole("button", { name: /Meer mappen/ })[0];
    await user.click(more);
    const pane = screen.getByRole("navigation", { name: "Mappen" });
    expect(within(pane).getAllByRole("button", { name: /^Nieuwsbrieven/ })).toHaveLength(1);
  });
});
