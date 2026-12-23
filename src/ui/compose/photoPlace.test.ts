import { afterEach, describe, expect, it, vi } from "vitest";
import { isTextPhoto, placeAt } from "./photoPlace";

/** An editor of 100 by 100 in which every point is at `offset` in its words. */
function editorWith(text: string, offset: number): HTMLElement {
  const editor = document.createElement("div");
  editor.textContent = text;
  document.body.append(editor);
  vi.spyOn(editor, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 100, 100));
  Object.assign(document, {
    caretRangeFromPoint: () => {
      const range = document.createRange();
      range.setStart(editor.firstChild ?? editor, offset);
      return range;
    },
  });
  return editor;
}

afterEach(() => {
  Reflect.deleteProperty(document, "caretRangeFromPoint");
  document.body.innerHTML = "";
});

describe("placeAt", () => {
  it.each([
    [1, 0],
    [4, 5],
    [5, 5],
    [6, 6],
    [10, 10],
  ])("puts offset %i of 'Lieve oma!' at %i, never inside a word", (offset, expected) => {
    expect(placeAt(editorWith("Lieve oma!", offset), { x: 5, y: 5 })?.startOffset).toBe(expected);
  });

  it("is nowhere outside the text, and at the end where the browser knows no place", () => {
    const editor = editorWith("Lieve oma!", 0);
    expect(placeAt(editor, { x: 101, y: 5 })).toBeNull();
    Reflect.deleteProperty(document, "caretRangeFromPoint");
    expect(placeAt(editor, { x: 5, y: 5 })?.startOffset).toBe(editor.childNodes.length);
  });
});

describe("isTextPhoto", () => {
  it("knows the photos the text can hold", () => {
    expect(["a.JPG", "b.jpeg", "c.png", "d.gif"].every(isTextPhoto)).toBe(true);
    expect(["a.pdf", "b.heic", "jpg"].some(isTextPhoto)).toBe(false);
  });
});
