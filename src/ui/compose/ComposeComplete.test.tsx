// The parts that make the Write screen complete (decision 35, 23 November 2026): attachment
// sizes and the size warning, Weggooien, the contact picker, the signature that follows "Van",
// the forgotten attachment, dropped files and where the cursor starts.

import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { api } from "../../api/client";
import { getMockBackend } from "../../api/mock";
import type { Draft } from "../../api/types";
import { AppProvider } from "../state/AppProvider";
import { ComposeView } from "./ComposeView";
import { parseAddressList, toggleAddress } from "./address";
import { encodedSize, mentionsAttachment, messageSize, sentSize } from "./attachments";
import { editorText, swapSignature, textToHtml } from "./richText";

const draft: Draft = {
  id: null, accountId: "acc-solcon", to: [{ email: "anneke.devries@voorbeeld.nl" }], cc: [], bcc: [], subject: "Foto's",
  bodyText: "", attachments: [], inReplyTo: null, references: [], shrinkPhotos: true,
};

function renderCompose(initial: Draft = draft, onClose = vi.fn()) {
  render(
    <AppProvider>
      <ComposeView initial={initial} autosaveMs={60_000} onClose={onClose} />
    </AppProvider>,
  );
  return { user: userEvent.setup(), onClose };
}

afterEach(() => vi.restoreAllMocks());

describe("attachments: size, smaller photos and the provider's limit", () => {
  it("takes photos from the library with a button of their own on an iPhone, and only there", async () => {
    const { user } = renderCompose();
    await screen.findByRole("button", { name: "Bijlage toevoegen" });
    expect(screen.queryByRole("button", { name: "Foto's toevoegen" })).toBeNull();
    cleanup();

    const real = await api.appInfo();
    vi.spyOn(api, "appInfo").mockResolvedValue({ ...real, isPhone: true, isIphone: true });
    const pick = vi.spyOn(api, "pickAttachments");
    renderCompose();
    await user.click(await screen.findByRole("button", { name: "Foto's toevoegen" }));
    expect(pick).toHaveBeenCalledWith(true);
    expect((await screen.findByRole("list", { name: "Bijlagen" })).textContent).toContain("IMG_0412.jpg");
  });

  it("shows each file's size and offers Foto's kleiner maken only for a large photo", async () => {
    const { user } = renderCompose();
    // Nothing attached: no question about photos.
    expect(screen.queryByLabelText("Foto's kleiner maken")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Bijlage toevoegen" }));
    const list = await screen.findByRole("list", { name: "Bijlagen" });
    await waitFor(() => expect(list.textContent).toContain("4,2 MB, wordt 380,9 kB"));
    const shrink = screen.getByLabelText("Foto's kleiner maken") as HTMLInputElement;
    expect(shrink.checked).toBe(true);
    expect(screen.getByText(/Kleiner gemaakt zijn ze samen 380,9 kB/)).toBeTruthy();
    // Without the tick the file goes as it is.
    await user.click(shrink);
    expect(list.textContent).toContain("4,2 MB");
    expect(list.textContent).not.toContain("wordt");
  });

  it("shows no question about photos for a letter, and a total for several files", async () => {
    renderCompose({ ...draft, attachments: ["C:\\Brieven\\brief.pdf", "C:\\Brieven\\bijsluiter.pdf"] });
    const list = await screen.findByRole("list", { name: "Bijlagen" });
    await waitFor(() => expect(list.textContent).toContain("244,1 kB"));
    expect(screen.getByText("Samen 488,3 kB")).toBeTruthy();
    expect(screen.queryByLabelText("Foto's kleiner maken")).toBeNull();
  });

  it("warns before a message the provider will refuse, and does not send it", async () => {
    const send = vi.spyOn(api, "sendMessage");
    const { user } = renderCompose({ ...draft, attachments: ["C:\\Films\\Bruiloft.mp4"] });
    const warning = await screen.findByText(/Uw e-mailprovider verstuurt berichten tot 25 MB\. Haal een bijlage weg\./);
    expect(warning.textContent).toContain("Dit bericht is ongeveer 4");
    await user.click(screen.getByRole("button", { name: "Versturen" }));
    await waitFor(() => expect(document.activeElement).toBe(warning));
    expect(send).not.toHaveBeenCalled();
    // Without the film it goes.
    await user.click(screen.getByRole("button", { name: "Bruiloft.mp4 weghalen" }));
    expect(screen.queryByText(/Uw e-mailprovider verstuurt/)).toBeNull();
    await user.click(screen.getByRole("button", { name: "Versturen" }));
    await waitFor(() => expect(send).toHaveBeenCalledTimes(1));
  });

  it("points at Foto's kleiner maken when that would make the message fit", async () => {
    const photos = Array.from({ length: 6 }, (_, i) => `C:\\Foto's\\dag${i}.jpg`);
    const { user } = renderCompose({ ...draft, attachments: photos, shrinkPhotos: false });
    expect(await screen.findByText(/Zet een vinkje bij Foto's kleiner maken, of haal een bijlage weg\./)).toBeTruthy();
    await user.click(screen.getByLabelText("Foto's kleiner maken"));
    expect(screen.queryByText(/Uw e-mailprovider verstuurt/)).toBeNull();
  });

  it("does not warn when the provider names no limit", async () => {
    vi.spyOn(api, "sendSizeLimit").mockResolvedValue(null);
    renderCompose({ ...draft, attachments: ["C:\\Films\\Bruiloft.mp4"] });
    const list = await screen.findByRole("list", { name: "Bijlagen" });
    await waitFor(() => expect(list.textContent).toContain("29,6 MB"));
    expect(screen.queryByText(/Uw e-mailprovider verstuurt/)).toBeNull();
  });

  it("says which file is gone and does not send until it is taken out", async () => {
    const send = vi.spyOn(api, "sendMessage");
    const { user } = renderCompose({ ...draft, attachments: ["C:\\Temp\\kwijt.pdf"] });
    expect(await screen.findByText(/Dit bestand is niet te vinden of kan niet worden gelezen/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Versturen" }));
    expect(await screen.findByText(/Het bericht kan zo niet weg: kwijt\.pdf is niet te vinden/)).toBeTruthy();
    expect(send).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "kwijt.pdf weghalen" }));
    await user.click(screen.getByRole("button", { name: "Versturen" }));
    await waitFor(() => expect(send).toHaveBeenCalledTimes(1));
  });

  it("attaches files dropped on the window, each once", async () => {
    renderCompose();
    // Dropped again and again until the screen listens; the same file never goes along twice.
    const list = await waitFor(() => {
      getMockBackend().events.emit("files:dropped", { paths: ["C:\\Scans\\polis.pdf", "C:\\Scans\\polis.pdf"] });
      return screen.getByRole("list", { name: "Bijlagen" });
    });
    getMockBackend().events.emit("files:dropped", { paths: ["C:\\Scans\\polis.pdf"] });
    await waitFor(() => expect(list.textContent).toContain("244,1 kB"));
    expect(within(list).getAllByRole("listitem")).toHaveLength(1);
  });

  it("counts what a message weighs when it leaves", () => {
    expect(encodedSize(3)).toBe(6);
    expect(encodedSize(57 * 100)).toBe(7600 + 200);
    const photo = { path: "a.jpg", name: "a.jpg", size: 4_000_000, shrunkSize: 400_000, missing: false };
    expect(sentSize(photo, true)).toBe(400_000);
    expect(sentSize(photo, false)).toBe(4_000_000);
    const small = messageSize([photo], true, { text: "Hoi", html: null });
    const big = messageSize([photo], false, { text: "Hoi", html: null });
    expect(small).toBeGreaterThan(400_000 * 1.33);
    expect(small).toBeLessThan(400_000 * 1.45);
    expect(big).toBeGreaterThan(4_000_000 * 1.33);
  });
});

describe("the forgotten attachment", () => {
  it("asks once when the text speaks of an attachment and there is none", async () => {
    const send = vi.spyOn(api, "sendMessage");
    const { user } = renderCompose({ ...draft, bodyText: "Hoi Anneke,\n\nIn de bijlage vind je de foto's." });
    await user.click(screen.getByRole("button", { name: "Versturen" }));
    expect(await screen.findByText(/U schrijft over een bijlage, maar er zit geen bijlage bij dit bericht/)).toBeTruthy();
    expect(send).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Ja, versturen" }));
    await waitFor(() => expect(send).toHaveBeenCalledTimes(1));
  });

  it("does not ask when a file goes along, or when only the quoted mail speaks of one", async () => {
    expect(mentionsAttachment("Zie bijlage")).toBe(true);
    expect(mentionsAttachment("De foto's zijn bijgevoegd.")).toBe(true);
    expect(mentionsAttachment("Tot morgen!\n\nOp maandag schreef Kees:\n> Zie de bijlage")).toBe(false);
    expect(mentionsAttachment("Kijk eens\n\n---------- Doorgestuurd bericht ----------\nZie bijlage")).toBe(false);
    expect(mentionsAttachment("De bijlagetjes en bijlagenlijst")).toBe(false);

    const send = vi.spyOn(api, "sendMessage");
    const { user } = renderCompose({ ...draft, bodyText: "Zie bijlage", attachments: ["C:\\Brieven\\brief.pdf"] });
    await user.click(screen.getByRole("button", { name: "Versturen" }));
    await waitFor(() => expect(send).toHaveBeenCalledTimes(1));
  });
});

describe("Weggooien", () => {
  it("throws a message away and brings it back with Ongedaan maken", async () => {
    const user = userEvent.setup();
    render(<App />);
    await screen.findByRole("navigation", { name: "Mappen" });
    await user.click(screen.getByRole("button", { name: "Nieuwe e-mail" }));
    await user.type(await screen.findByLabelText("Onderwerp"), "Weg ermee");
    await user.click(screen.getByRole("button", { name: "Weggooien" }));
    expect(await screen.findByText("Het bericht is weggegooid.")).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Nieuwe e-mail" })).toBeNull();
    expect(Object.keys(getMockBackend().snapshot().drafts)).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Ongedaan maken" }));
    const subject = (await screen.findByLabelText("Onderwerp")) as HTMLInputElement;
    expect(subject.value).toBe("Weg ermee");
    // Back in Concepten too, so closing the window now loses nothing.
    expect(Object.values(getMockBackend().snapshot().drafts).map((d) => d.subject)).toEqual(["Weg ermee"]);
  });

  it("removes a message that was saved in Concepten already", async () => {
    const id = await api.saveDraft({ ...draft, subject: "Oud concept" });
    const { user, onClose } = renderCompose({ ...draft, id, subject: "Oud concept" });
    await user.click(screen.getByRole("button", { name: "Weggooien" }));
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
    expect(Object.keys(getMockBackend().snapshot().drafts)).toHaveLength(0);
  });

  it("just closes an empty new message, with nothing to undo", async () => {
    const save = vi.spyOn(api, "saveDraft");
    const { user, onClose } = renderCompose({ ...draft, to: [], subject: "" });
    await user.click(screen.getByRole("button", { name: "Weggooien" }));
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
    expect(save).not.toHaveBeenCalled();
  });
});

describe("choosing people from Contactpersonen", () => {
  it("adds a person with one press and takes them out with a second", async () => {
    const { user } = renderCompose({ ...draft, to: [] });
    const to = screen.getByLabelText("Aan") as HTMLInputElement;
    await user.click(screen.getByRole("button", { name: "Kiezen uit Contactpersonen voor Aan" }));
    const picker = within(await screen.findByRole("group", { name: "Kiezen uit Contactpersonen: Aan" }));
    await user.click(await picker.findByRole("button", { name: /Sanne Bakker/ }));
    expect(parseAddressList(to.value).addresses).toEqual([{ name: "Sanne Bakker", email: "sanne.bakker@voorbeeld.nl" }]);
    expect(picker.getByRole("button", { name: /Sanne Bakker/ }).getAttribute("aria-pressed")).toBe("true");
    await user.click(picker.getByRole("button", { name: /Bep Mulder/ }));
    expect(parseAddressList(to.value).addresses).toHaveLength(2);
    await user.click(picker.getByRole("button", { name: /Sanne Bakker/ }));
    expect(parseAddressList(to.value).addresses).toEqual([{ name: "Bep Mulder", email: "bep.mulder@voorbeeld.nl" }]);

    // The search box narrows the list; Klaar closes it.
    await user.type(picker.getByLabelText("Zoek een naam of adres"), "wim");
    await waitFor(() => expect(picker.getAllByRole("listitem")).toHaveLength(1));
    await user.click(picker.getByRole("button", { name: "Klaar" }));
    expect(screen.queryByRole("group", { name: "Kiezen uit Contactpersonen: Aan" })).toBeNull();
  });

  it("keeps what was half typed when a person is added", () => {
    const sanne = { name: "Sanne Bakker", email: "sanne.bakker@voorbeeld.nl" };
    expect(toggleAddress("", sanne)).toBe("Sanne Bakker <sanne.bakker@voorbeeld.nl>, ");
    expect(toggleAddress("kees@voorbeeld.nl, ", sanne)).toBe("kees@voorbeeld.nl, Sanne Bakker <sanne.bakker@voorbeeld.nl>, ");
    expect(toggleAddress("kees@voorbeeld.nl, SANNE.bakker@voorbeeld.nl", sanne)).toBe("kees@voorbeeld.nl, ");
    expect(toggleAddress("Sanne Bakker <sanne.bakker@voorbeeld.nl>, ", sanne)).toBe("");
  });

  it("walks the suggestions with the arrow keys and picks with Enter", async () => {
    const { user } = renderCompose({ ...draft, to: [] });
    const to = screen.getByLabelText("Aan") as HTMLInputElement;
    await user.type(to, "kees");
    const list = await screen.findByRole("list", { name: "Voorstellen uit Contactpersonen" });
    const buttons = within(list).getAllByRole("button");
    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(buttons[0]);
    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(buttons[1]);
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(document.activeElement).toBe(to);
    await user.keyboard("{ArrowDown}{ArrowDown}{Enter}");
    expect(to.value).toContain("kees@werk-voorbeeld.nl");
  });
});

describe("the signature follows Van", () => {
  const ria = "Hartelijke groet,\nRia";

  function editorWith(text: string): HTMLElement {
    const el = document.createElement("div");
    el.innerHTML = textToHtml(text);
    return el;
  }

  it("swaps an untouched signature for the other mailbox's", () => {
    const el = editorWith(`Hoi Kees,\n\n${ria}\n\nOp maandag schreef Kees:\n> Hartelijke groet,\n> Ria`);
    expect(swapSignature(el, ria, "Groeten,\nRia Jansen\nTennisclub Smash")).toBe(true);
    expect(editorText(el)).toBe("Hoi Kees,\n\nGroeten,\nRia Jansen\nTennisclub Smash\n\nOp maandag schreef Kees:\n> Hartelijke groet,\n> Ria");
    // To a mailbox without a signature: the old one goes.
    expect(swapSignature(el, "Groeten,\nRia Jansen\nTennisclub Smash", "")).toBe(true);
    expect(editorText(el)).toBe("Hoi Kees,\n\n\nOp maandag schreef Kees:\n> Hartelijke groet,\n> Ria");
  });

  it("puts a signature in a text that is still empty, and leaves written text alone", () => {
    const empty = editorWith("");
    expect(swapSignature(empty, "", ria)).toBe(true);
    expect(editorText(empty)).toBe(`\n\n${ria}`);
    const written = editorWith("Hoi Kees,\n\nGroetjes van mij");
    expect(swapSignature(written, "", ria)).toBe(false);
    expect(swapSignature(written, ria, "Iets anders")).toBe(false);
    expect(editorText(written)).toBe("Hoi Kees,\n\nGroetjes van mij");
  });

  it("changes the signature in the text when another mailbox is chosen", async () => {
    const { user } = renderCompose({ ...draft, bodyText: `\n\n${ria}` });
    const send = vi.spyOn(api, "sendMessage");
    const from = (await screen.findByLabelText("Van")) as HTMLSelectElement;
    const other = Array.from(from.options).find((o) => !o.value.startsWith("acc-solcon"));
    await user.selectOptions(from, other!.value);
    expect(screen.getByLabelText("Bericht").textContent).not.toContain("Hartelijke groet");
    await user.selectOptions(from, "acc-solcon");
    // Nothing was written, so the first mailbox's signature comes back.
    expect(screen.getByLabelText("Bericht").textContent).toContain("Hartelijke groet,");
    await user.click(screen.getByRole("button", { name: "Versturen" }));
    await waitFor(() => expect(send).toHaveBeenCalledTimes(1));
    expect(send.mock.calls[0][0].bodyText).toBe(`\n\n${ria}`);
  });
});

describe("where the cursor starts", () => {
  it("starts at Aan for a new message and in the text for a reply", async () => {
    const { unmount } = render(
      <AppProvider>
        <ComposeView initial={{ ...draft, to: [] }} autosaveMs={60_000} onClose={vi.fn()} />
      </AppProvider>,
    );
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText("Aan")));
    unmount();
    renderCompose({ ...draft, inReplyTo: "<a@b>", bodyText: "\n\nOp maandag schreef Anneke:\n> Hoi" });
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText("Bericht")));
  });
});
