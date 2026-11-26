// What the files of a message weigh, and whether the provider will take the message.

import type { AttachmentFile } from "../../api/types";
import { t } from "../../i18n";

/** Room for the headers and the part boundaries of a message. */
const HEADERS_ROOM = 4096;

/** The bytes a file takes inside a message: base64, in lines of 76 characters. */
export function encodedSize(bytes: number): number {
  const chars = Math.ceil(bytes / 3) * 4;
  return chars + Math.ceil(chars / 76) * 2;
}

/** The size a file is sent with: smaller for a large photo when "Foto's kleiner maken" is on. */
export function sentSize(file: AttachmentFile, shrinkPhotos: boolean): number {
  return shrinkPhotos && file.shrunkSize !== null ? file.shrunkSize : file.size;
}

/** The files that "Foto's kleiner maken" makes smaller. */
export function shrinkable(files: readonly AttachmentFile[]): AttachmentFile[] {
  return files.filter((f) => f.shrunkSize !== null);
}

export interface MessageText {
  text: string;
  /** The formatted text; photos in it are data: URLs, already base64. */
  html: string | null;
}

/**
 * About how many bytes the message is when it leaves, which is what a provider's limit counts.
 * A little on the high side: a warning that comes slightly early beats a refused message.
 */
export function messageSize(files: readonly AttachmentFile[], shrinkPhotos: boolean, body: MessageText): number {
  const attached = files.reduce((sum, f) => sum + encodedSize(sentSize(f, shrinkPhotos)), 0);
  const text = new TextEncoder().encode(body.text).length;
  const html = body.html ? new TextEncoder().encode(body.html).length : 0;
  return Math.ceil(attached + text * 1.2 + html * 1.1) + HEADERS_ROOM;
}

/** Whether the writer's own words speak of an attachment (not the quoted or forwarded mail). */
export function mentionsAttachment(body: string): boolean {
  const forwarded = body.indexOf(t("compose.forwardHeader"));
  const own = (forwarded >= 0 ? body.slice(0, forwarded) : body)
    .split(/\r?\n/)
    .filter((line) => !line.trimStart().startsWith(">"))
    .join("\n");
  return /\b(bijlagen?|bijgevoegd|bijgesloten|meegestuurd|meegezonden|attachment|attached)\b/i.test(own);
}
