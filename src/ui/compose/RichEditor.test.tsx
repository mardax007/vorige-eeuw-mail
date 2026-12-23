import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../api/client";
import { getMockBackend } from "../../api/mock";
import type { Draft } from "../../api/types";
import { AppProvider } from "../state/AppProvider";
import { ComposeView } from "./ComposeView";
import { editorText, hasFormatting, textToHtml } from "./richText";

const draft: Draft = {
  id: null, accountId: "acc-solcon", to: [], cc: [], bcc: [], subject: "", bodyText: "",
  attachments: [], inReplyTo: null, references: [], shrinkPhotos: true,
};

function renderCompose(initial: Draft = draft) {
  render(
    <AppProvider>
      <ComposeView initial={initial} autosaveMs={60_000} onClose={vi.fn()} />
    </AppProvider>,
  );
  return userEvent.setup();
}

async function sendAndGetDraft(user: ReturnType<typeof userEvent.setup>): Promise<Draft> {
  const send = vi.spyOn(api, "sendMessage");
  await user.click(screen.getByRole("button", { name: "Versturen" }));
  await waitFor(() => expect(send).toHaveBeenCalled());
  return send.mock.calls[0][0];
}

afterEach(() => vi.restoreAllMocks());

describe("Write: BCC (decision 33)", () => {
  it("keeps BCC behind a button, explains it, and sends it apart from Aan", async () => {
    const user = renderCompose();
    expect(screen.queryByLabelText("BCC")).toBeNull();
    await user.click(screen.getByRole("button", { name: "BCC toevoegen" }));
    const bcc = screen.getByLabelText("BCC");
    expect(bcc.getAttribute("aria-describedby")).toBe("compose-bcc-hint");
    expect(screen.getByText(/zien niet dat deze mensen/)).toBeTruthy();

    await user.type(bcc, "geen-adres");
    await user.click(screen.getByRole("button", { name: "Versturen" }));
    expect(screen.getByRole("alert").textContent).toBe("Dit adres klopt niet: geen-adres");
    expect(document.activeElement).toBe(bcc);

    await user.clear(bcc);
    await user.type(bcc, "oma@voorbeeld.nl");
    const sent = await sendAndGetDraft(user);
    expect(sent.to).toEqual([]);
    expect(sent.bcc).toEqual([{ name: null, email: "oma@voorbeeld.nl" }]);
  });
});

describe("Write: the text (decision 33)", () => {
  it("checks Dutch spelling in the subject and the text", () => {
    renderCompose();
    for (const field of [screen.getByLabelText("Onderwerp"), screen.getByLabelText("Bericht")]) {
      expect(field.getAttribute("spellcheck")).toBe("true");
      expect(field.getAttribute("lang")).toBe("nl");
    }
  });

  it("sends plain text as long as nothing is formatted", async () => {
    const user = renderCompose({ ...draft, to: [{ name: null, email: "oma@voorbeeld.nl" }] });
    await user.type(screen.getByLabelText("Bericht"), "Lieve oma");
    const sent = await sendAndGetDraft(user);
    expect(sent.bodyText).toBe("Lieve oma");
    expect(sent.bodyHtml).toBeNull();
  });

  it("makes text bold with the Vet button and sends it as formatted text", async () => {
    const user = renderCompose({ ...draft, to: [{ name: null, email: "oma@voorbeeld.nl" }] });
    const editor = screen.getByLabelText("Bericht");
    await user.type(editor, "Hoera");
    let bold = false;
    // jsdom has no editing commands; this one does what the WebView does with "bold".
    Object.assign(document, {
      execCommand: vi.fn((command: string) => {
        if (command !== "bold") return false;
        editor.innerHTML = `<b>${editor.innerHTML}</b>`;
        bold = true;
        return true;
      }),
      queryCommandState: vi.fn((command: string) => command === "bold" && bold),
    });
    try {
      await user.click(screen.getByRole("button", { name: "Vet" }));
      expect(document.execCommand).toHaveBeenCalledWith("bold", false, undefined);
      expect(screen.getByRole("button", { name: "Vet" }).getAttribute("aria-pressed")).toBe("true");
      const sent = await sendAndGetDraft(user);
      expect(sent.bodyHtml).toBe("<b>Hoera</b>");
      expect(sent.bodyText).toBe("Hoera");
    } finally {
      Reflect.deleteProperty(document, "execCommand");
      Reflect.deleteProperty(document, "queryCommandState");
    }
  });

  it("pastes text without its formatting", () => {
    renderCompose();
    const editor = screen.getByLabelText("Bericht");
    editor.focus();
    const range = document.createRange();
    range.selectNodeContents(editor);
    document.getSelection()?.addRange(range);
    fireEvent.paste(editor, { clipboardData: { getData: () => "<b>vet</b> <script>x()</script>" } });
    expect(editor.querySelector("b, script")).toBeNull();
    expect(editor.textContent).toBe("<b>vet</b> <script>x()</script>");
  });

  it("puts a pasted picture in the text, redrawn by the core, and words before a picture of them", async () => {
    const paste = vi.spyOn(api, "pasteTextPhoto");
    renderCompose();
    const editor = screen.getByLabelText("Bericht");
    editor.focus();
    const shot = new File([new Uint8Array([137, 80, 78, 71])], "schermafdruk.png", { type: "image/png" });
    fireEvent.paste(editor, { clipboardData: { getData: () => "", files: [shot] } });
    await waitFor(() => expect(editor.querySelector("img")).not.toBeNull());
    // The core got the picture's own bytes, and what stands in the text is what the core gave back.
    expect(paste).toHaveBeenCalledWith("iVBORw==");
    expect(editor.querySelector("img")?.getAttribute("src")).toMatch(/^data:image\/png;base64,/);

    // A copied table brings words and a picture of them: the words win, no second picture.
    fireEvent.paste(editor, { clipboardData: { getData: () => "appels 3", files: [shot] } });
    expect(editor.textContent).toContain("appels 3");
    expect(editor.querySelectorAll("img")).toHaveLength(1);
    expect(paste).toHaveBeenCalledTimes(1);
  });

  it("says so when a pasted picture cannot go in the text", async () => {
    vi.spyOn(api, "pasteTextPhoto").mockResolvedValue({ dataUrl: null });
    renderCompose();
    const editor = screen.getByLabelText("Bericht");
    const odd = new File([new Uint8Array([1, 2, 3])], "vreemd.tiff", { type: "image/tiff" });
    fireEvent.paste(editor, { clipboardData: { getData: () => "", files: [odd] } });
    expect((await screen.findByRole("alert")).textContent).toBe(
      "Deze foto kan niet in de tekst. Voeg hem toe met Bijlage toevoegen.",
    );
    expect(editor.querySelector("img")).toBeNull();
  });
});

describe("Write: photos dragged into the text", () => {
  const AT = { x: 10, y: 10 };

  /** jsdom has no layout: every point over the text is right behind the word "Lieve". */
  function placeBehindFirstWord(editor: HTMLElement) {
    vi.spyOn(editor, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 500, 300));
    Object.assign(document, {
      caretRangeFromPoint: () => {
        const text = document.createTreeWalker(editor, NodeFilter.SHOW_TEXT).nextNode() as Text;
        const range = document.createRange();
        range.setStart(text, Math.min(5, text.length));
        return range;
      },
    });
  }
  afterEach(() => Reflect.deleteProperty(document, "caretRangeFromPoint"));

  async function openWith(text: string) {
    const user = renderCompose({ ...draft, to: [{ name: null, email: "oma@voorbeeld.nl" }], bodyText: text });
    const editor = screen.getByLabelText("Bericht");
    placeBehindFirstWord(editor);
    // The screen listens a moment after it opens.
    await waitFor(() => {
      getMockBackend().events.emit("files:over", { at: AT });
      expect(document.querySelector(".drop-mark")).not.toBeNull();
    });
    return { user, editor };
  }

  it("puts a photo where it is let go, between the words, and any other file with the attachments", async () => {
    const { user, editor } = await openWith("Lieve oma");
    getMockBackend().events.emit("files:dropped", { paths: ["C:\\Foto\\kat.jpg", "C:\\Scans\\polis.pdf"], at: AT });
    await waitFor(() => expect(editor.querySelector("img")).not.toBeNull());
    expect(document.querySelector(".drop-mark")).toBeNull();
    const list = await screen.findByRole("list", { name: "Bijlagen" });
    expect(list.textContent).toContain("polis.pdf");
    expect(list.textContent).not.toContain("kat.jpg");
    const sent = await sendAndGetDraft(user);
    expect(sent.bodyHtml).toMatch(/Lieve<img[^>]*> oma/);
  });

  it("keeps the order of several photos", async () => {
    const { editor } = await openWith("Lieve oma");
    const urls = ["data:image/png;base64,AAAA", "data:image/png;base64,BBBB"];
    vi.spyOn(api, "droppedTextPhoto").mockImplementation(async (path) => ({ dataUrl: urls[path === "1.jpg" ? 0 : 1] }));
    getMockBackend().events.emit("files:dropped", { paths: ["1.jpg", "2.jpg"], at: AT });
    await waitFor(() => expect(editor.querySelectorAll("img")).toHaveLength(2));
    expect(Array.from(editor.querySelectorAll("img"), (i) => i.getAttribute("src"))).toEqual(urls);
  });

  it("attaches a photo let go outside the text, and one the text cannot hold", async () => {
    const { editor } = await openWith("Lieve oma");
    getMockBackend().events.emit("files:dropped", { paths: ["naast.jpg"], at: { x: 900, y: 900 } });
    getMockBackend().events.emit("files:dropped", { paths: ["kapot.jpg"], at: AT });
    expect(await screen.findByText("Deze foto kan niet in de tekst. Hij staat nu bij de bijlagen.")).toBeTruthy();
    const list = screen.getByRole("list", { name: "Bijlagen" });
    expect(list.textContent).toContain("naast.jpg");
    expect(list.textContent).toContain("kapot.jpg");
    expect(editor.querySelector("img")).toBeNull();
  });

  it("does not let the message go while a photo is still on its way, and leaves the cursor in Onderwerp", async () => {
    const { user, editor } = await openWith("Lieve oma");
    let arrive: (photo: { dataUrl: string }) => void = () => undefined;
    vi.spyOn(api, "droppedTextPhoto").mockReturnValue(new Promise((resolve) => (arrive = resolve)));
    getMockBackend().events.emit("files:dropped", { paths: ["groot.jpg"], at: AT });
    const button = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;
    await waitFor(() => expect(button("Versturen").disabled).toBe(true));
    expect(button("Sluiten").disabled).toBe(true);
    expect(screen.getByText("De foto wordt in de tekst gezet…")).toBeTruthy();
    await user.click(screen.getByLabelText("Onderwerp"));
    arrive({ dataUrl: "data:image/png;base64,AAAA" });
    await waitFor(() => expect(button("Versturen").disabled).toBe(false));
    expect(editor.querySelector("img")).not.toBeNull();
    expect(document.activeElement).toBe(screen.getByLabelText("Onderwerp"));
  });

  it("attaches a photo that cannot be read, so it is never lost without a word", async () => {
    await openWith("Lieve oma");
    vi.spyOn(api, "droppedTextPhoto").mockRejectedValue({ code: "VEM-STORE-READ-01" });
    getMockBackend().events.emit("files:dropped", { paths: ["weg.jpg"], at: AT });
    expect((await screen.findByRole("list", { name: "Bijlagen" })).textContent).toContain("weg.jpg");
  });

  it("moves a photo that is in the text already", async () => {
    const { editor } = await openWith("Lieve oma");
    const img = document.createElement("img");
    img.src = "data:image/png;base64,AAAA";
    editor.append(img);
    fireEvent.mouseDown(img, { button: 0, clientX: 100, clientY: 100 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: 10 });
    expect(document.querySelector(".drop-mark")).not.toBeNull();
    fireEvent.mouseUp(window, { clientX: 10, clientY: 10 });
    expect(editor.querySelectorAll("img")).toHaveLength(1);
    expect(editor.innerHTML).toMatch(/Lieve<img[^>]*> oma/);
    // A plain click only selects it, so Delete takes it out.
    const moved = editor.querySelector("img") as HTMLImageElement;
    fireEvent.mouseDown(moved, { button: 0, clientX: 10, clientY: 10 });
    fireEvent.mouseUp(window, { clientX: 11, clientY: 10 });
    expect(document.getSelection()?.getRangeAt(0).cloneContents().querySelector("img")).not.toBeNull();
    expect(editor.innerHTML).toMatch(/Lieve<img[^>]*> oma/);
  });
});

describe("richText", () => {
  it("turns a signature and a quoted reply into lines and back", () => {
    const text = "\nGroet, Ria\n\nOp 1 mei schreef Jan:\n> Kom je <zaterdag>?";
    const div = document.createElement("div");
    div.innerHTML = textToHtml(text);
    expect(div.querySelectorAll("div")).toHaveLength(5);
    expect(div.innerHTML).toContain("&gt; Kom je &lt;zaterdag&gt;?");
    expect(editorText(div)).toBe(text);
    expect(hasFormatting(div)).toBe(false);
  });

  it("writes a list with dashes and knows it is formatted", () => {
    const div = document.createElement("div");
    div.innerHTML = "Boodschappen:<ul><li>brood</li><li>kaas</li></ul>Tot straks";
    expect(editorText(div)).toBe("Boodschappen:\n- brood\n- kaas\nTot straks");
    expect(hasFormatting(div)).toBe(true);
  });
});
