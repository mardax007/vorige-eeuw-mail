import { useEffect, useRef, useState, type MouseEvent as ReactMouseEvent, type RefObject } from "react";
import { api } from "../../api/client";
import { isTextPhoto, markFor, placeAt, type DropMark, type Point } from "./photoPlace";

/** A press that moves less than this is a click on the photo, not a move. */
const MOVE_AFTER_PX = 6;

interface PhotoDragOptions {
  editorRef: RefObject<HTMLDivElement | null>;
  /** Puts a photo at a place in the text and gives the place right after it; null when that place
   *  is gone. */
  insert: (dataUrl: string, place: Range) => Range | null;
  /** Takes a photo out of the text, before it is put somewhere else. */
  remove: (photo: HTMLImageElement) => void;
  select: (photo: HTMLImageElement) => void;
  /** Photos the text cannot hold; they go along as attachments. */
  onUnusable: (paths: string[]) => void;
  /** While photos are read: the message is not whole yet, so it must not be sent or closed. */
  onBusy: (isBusy: boolean) => void;
}

interface PhotoDrag {
  mark: DropMark | null;
  /** Files are held over the window; null when they left it. */
  over: (at: Point | null) => void;
  /** Files were let go. Gives back those that do not belong in the text. */
  drop: (paths: readonly string[], at: Point | null) => string[];
  /** For the editor: a photo in the text is moved by dragging it. */
  handleMouseDown: (e: ReactMouseEvent) => void;
}

/**
 * Photos dragged into the text, and moved inside it (Martijn, 23 December 2026). Windows hands
 * dropped files to the window and not to the page, so the page is told where they are; a move
 * inside the text follows the mouse here for the same reason.
 */
export function usePhotoDrag({ editorRef, insert, remove, select, onUnusable, onBusy }: PhotoDragOptions): PhotoDrag {
  const [mark, setMark] = useState<DropMark | null>(null);
  const running = useRef(0);
  const stopMove = useRef<(() => void) | null>(null);
  useEffect(() => () => stopMove.current?.(), []);

  const find = (at: Point | null): Range | null => (at && editorRef.current ? placeAt(editorRef.current, at) : null);
  const over = (at: Point | null) => {
    const place = find(at);
    setMark(place ? markFor(place) : null);
  };

  const insertFiles = async (paths: readonly string[], start: Range) => {
    let place = start;
    const unusable: string[] = [];
    running.current += 1;
    onBusy(true);
    for (const path of paths) {
      // A photo that cannot be read goes with the attachments too: its line there says what is wrong.
      const { dataUrl } = await api.droppedTextPhoto(path).catch(() => ({ dataUrl: null }));
      const next = dataUrl ? insert(dataUrl, place) : null;
      if (next) place = next;
      else unusable.push(path);
    }
    if (unusable.length > 0) onUnusable(unusable);
    running.current -= 1;
    if (running.current === 0) onBusy(false);
  };

  const drop = (paths: readonly string[], at: Point | null): string[] => {
    setMark(null);
    const place = find(at);
    const photos = place ? [...new Set(paths.filter(isTextPhoto))] : [];
    if (place && photos.length > 0) void insertFiles(photos, place);
    return paths.filter((p) => !photos.includes(p));
  };

  const handleMouseDown = (e: ReactMouseEvent) => {
    const photo = e.target;
    if (e.button !== 0 || !(photo instanceof HTMLImageElement)) return;
    e.preventDefault();
    const start: Point = { x: e.clientX, y: e.clientY };
    let isMoving = false;
    const onMove = (m: MouseEvent) => {
      if (!isMoving && Math.hypot(m.clientX - start.x, m.clientY - start.y) < MOVE_AFTER_PX) return;
      isMoving = true;
      over({ x: m.clientX, y: m.clientY });
    };
    const stop = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      stopMove.current = null;
      setMark(null);
    };
    const onUp = (m: MouseEvent) => {
      stop();
      const place = isMoving ? find({ x: m.clientX, y: m.clientY }) : null;
      if (!place) return select(photo);
      const dataUrl = photo.src;
      remove(photo);
      insert(dataUrl, place);
    };
    stopMove.current?.();
    stopMove.current = stop;
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  return { mark, over, drop, handleMouseDown };
}
