// Where in the text a photo goes when it is dropped or moved with the mouse.

/** A point on the screen, in the page's own pixels. */
export interface Point {
  x: number;
  y: number;
}

/** The line that shows where the photo will land. */
export interface DropMark {
  left: number;
  top: number;
  height: number;
}

/** The photos the core can put in the text; any other file goes along as an attachment. */
export function isTextPhoto(path: string): boolean {
  return /\.(jpe?g|png|gif)$/i.test(path);
}

function caretAt({ x, y }: Point): Range | null {
  if (typeof document.caretPositionFromPoint === "function") {
    const at = document.caretPositionFromPoint(x, y);
    if (!at) return null;
    const range = document.createRange();
    range.setStart(at.offsetNode, at.offset);
    return range;
  }
  return typeof document.caretRangeFromPoint === "function" ? document.caretRangeFromPoint(x, y) : null;
}

const isLetter = (c: string | undefined) => c !== undefined && /\S/.test(c);

/** A photo never splits a word: a place inside one moves to its nearest end. */
function besideWord(place: Range): Range {
  const { startContainer: node, startOffset: at } = place;
  if (!(node instanceof Text) || !isLetter(node.data[at - 1]) || !isLetter(node.data[at])) return place;
  let start = at;
  while (start > 0 && isLetter(node.data[start - 1])) start -= 1;
  let end = at;
  while (end < node.length && isLetter(node.data[end])) end += 1;
  const range = document.createRange();
  range.setStart(node, at - start <= end - at ? start : end);
  return range;
}

/** The place in the text under a point; null outside the editor. Under the last line it is the end. */
export function placeAt(editor: HTMLElement, at: Point): Range | null {
  const box = editor.getBoundingClientRect();
  if (at.x < box.left || at.x > box.right || at.y < box.top || at.y > box.bottom) return null;
  const range = caretAt(at);
  if (range && editor.contains(range.startContainer)) return besideWord(range);
  const end = document.createRange();
  end.selectNodeContents(editor);
  end.collapse(false);
  return end;
}

/** The mark for a place. An empty line has no box of its own, so its element's box is used. */
export function markFor(place: Range): DropMark {
  const line = typeof place.getClientRects === "function" ? place.getClientRects()[0] : undefined;
  if (line && line.height > 0) return { left: line.left, top: line.top, height: line.height };
  const node = place.startContainer;
  const child = node.childNodes[place.startOffset] ?? node.childNodes[place.startOffset - 1];
  const element = [child, node, node.parentElement].find((n): n is HTMLElement => n instanceof HTMLElement);
  const box = element?.getBoundingClientRect();
  const lineHeight = element ? parseFloat(getComputedStyle(element).lineHeight) || 24 : 24;
  return { left: box?.left ?? 0, top: box?.top ?? 0, height: Math.min(box?.height || lineHeight, lineHeight * 2) };
}
