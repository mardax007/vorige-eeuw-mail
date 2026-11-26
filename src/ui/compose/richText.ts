import { t } from "../../i18n";

/** Tags that mean the text has formatting or photos; without them the message goes as plain text. */
const FORMATTING = "b,strong,i,em,u,ul,ol,img,font,span[style]";
const BLOCKS = new Set(["DIV", "P", "LI", "UL", "OL"]);

function escapeHtml(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/** Plain text (a signature, a quoted reply) as editor lines, one block per line. */
export function textToHtml(text: string): string {
  if (text === "") return "";
  return text
    .replace(/\r\n/g, "\n")
    .split("\n")
    .map((line) => (line === "" ? "<div><br></div>" : `<div>${escapeHtml(line)}</div>`))
    .join("");
}

/** The editor's text as plain text: lines kept, list items with a dash, photos as a word. */
export function editorText(root: Node): string {
  let out = "";
  const walk = (node: Node) => {
    node.childNodes.forEach((child) => {
      if (child.nodeType === Node.TEXT_NODE) {
        out += child.textContent ?? "";
        return;
      }
      if (!(child instanceof Element)) return;
      const tag = child.tagName;
      if (tag === "BR") {
        out += "\n";
        return;
      }
      if (tag === "IMG") {
        out += t("compose.photoInText");
        return;
      }
      const isBlock = BLOCKS.has(tag);
      if (isBlock && out !== "" && !out.endsWith("\n")) out += "\n";
      if (tag === "LI") out += "- ";
      walk(child);
      if (isBlock && !out.endsWith("\n")) out += "\n";
    });
  };
  walk(root);
  return out.endsWith("\n") ? out.slice(0, -1) : out;
}

/** Whether the editor holds anything beyond plain lines. */
export function hasFormatting(root: Element): boolean {
  return root.querySelector(FORMATTING) !== null;
}

function signatureLines(signature: string): string[] {
  return signature.replace(/\r\n/g, "\n").split("\n");
}

/** The text of one line of the editor; an empty line (a lone <br>) is "". */
function lineText(block: Element): string {
  return (block.textContent ?? "").replace(/\u00a0/g, " ");
}

/**
 * "Van" changed to another mailbox: puts that mailbox's signature where the old one stood. Only
 * when the old one still stands there as it was put (the first place it is found, which lies
 * above a quoted reply), or when nothing has been written yet. Otherwise the text is left alone:
 * what the user wrote is never guessed at. Returns whether the text changed.
 */
export function swapSignature(root: HTMLElement, oldSignature: string, newSignature: string): boolean {
  const oldSig = oldSignature.trim();
  const newSig = newSignature.trim();
  if (oldSig === newSig) return false;
  if (oldSig === "") {
    if (editorText(root).trim() !== "" || hasFormatting(root)) return false;
    root.innerHTML = textToHtml(`\n\n${newSig}`);
    return true;
  }
  const lines = signatureLines(oldSig);
  const blocks = Array.from(root.children);
  const start = blocks.findIndex((_, i) =>
    lines.every((line, j) => {
      const block = blocks[i + j];
      // Only plain lines: a signature the user made bold or put a photo in is theirs now.
      return block !== undefined && block.children.length <= 1 && block.querySelector(FORMATTING) === null && lineText(block) === line;
    }),
  );
  if (start < 0) return false;
  const holder = root.ownerDocument.createElement("div");
  holder.innerHTML = newSig === "" ? "" : textToHtml(newSig);
  const fresh = Array.from(holder.children);
  blocks[start].before(...fresh);
  blocks.slice(start, start + lines.length).forEach((b) => b.remove());
  return true;
}
