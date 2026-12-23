import { useEffect, useImperativeHandle, useLayoutEffect, useRef, useState, type ClipboardEvent, type MouseEvent, type ReactNode, type Ref } from "react";
import { api } from "../../api/client";
import { t, type MessageKey } from "../../i18n";
import type { Point } from "./photoPlace";
import { editorText, hasFormatting, swapSignature } from "./richText";
import { usePhotoDrag } from "./usePhotoDrag";

/** What the editor holds: always the plain text, and the HTML only when it has formatting. */
export interface EditorBody {
  text: string;
  html: string | null;
}

/** What the Write screen can ask of the editor. */
export interface RichEditorHandle {
  /** Puts the cursor at the very start of the text (a reply is written above the quoted mail). */
  focusStart: () => void;
  /** Swaps one mailbox's signature for another's; see `swapSignature`. */
  swapSignature: (oldSignature: string, newSignature: string) => void;
  /** Files are held over the window: shows where a photo would land. Null when they left. */
  dragOver: (at: Point | null) => void;
  /** Files were let go: photos over the text go in there; gives back the files that did not. */
  dropFiles: (paths: readonly string[], at: Point | null) => string[];
}

interface RichEditorProps {
  id: string;
  label: string;
  /** Trusted HTML only: a draft cleaned by the core, or plain text through `textToHtml`. */
  initialHtml: string;
  onChange: (body: EditorBody) => void;
  onError: (e: unknown) => void;
  /** Dropped photos the text cannot hold. */
  onAttach: (paths: string[]) => void;
  /** Dropped photos are being read and are not in the text yet. */
  onBusy: (isBusy: boolean) => void;
  /** More buttons at the end of the toolbar. */
  tools?: ReactNode;
  /** What stands between the toolbar and the text: who it goes to, and the subject. */
  children?: ReactNode;
  handleRef?: Ref<RichEditorHandle>;
}

type Toggle = "bold" | "italic" | "underline" | "insertUnorderedList";

const TOGGLES: readonly { command: Toggle; label: MessageKey; className: string }[] = [
  { command: "bold", label: "compose.bold", className: "format-bold" },
  { command: "italic", label: "compose.italic", className: "format-italic" },
  { command: "underline", label: "compose.underline", className: "format-underline" },
  { command: "insertUnorderedList", label: "compose.list", className: "format-list" },
];

/** The old HTML font sizes: 3 is normal, 5 is clearly larger. */
const SIZE_NORMAL = "3";
const SIZE_BIG = "5";

const COLORS: readonly { label: MessageKey; value: string }[] = [
  { label: "compose.colorBlack", value: "#000000" },
  { label: "compose.colorRed", value: "#c00000" },
  { label: "compose.colorBlue", value: "#1f4e9c" },
  { label: "compose.colorGreen", value: "#2e7d32" },
];

/** execCommand is old, but it is the one editing API that WebView2 and Android's WebView share. */
function run(command: string, value?: string): boolean {
  try {
    return typeof document.execCommand === "function" && document.execCommand(command, false, value);
  } catch {
    return false;
  }
}

function isOn(command: string): boolean {
  try {
    return typeof document.queryCommandState === "function" && document.queryCommandState(command);
  } catch {
    return false;
  }
}

function isBig(): boolean {
  try {
    return typeof document.queryCommandValue === "function" && document.queryCommandValue("fontSize") === SIZE_BIG;
  } catch {
    return false;
  }
}

/** Put a node where the cursor is, for when execCommand is not there. */
function insertAtCursor(node: Node): void {
  const sel = document.getSelection();
  if (!sel || sel.rangeCount === 0) return;
  const range = sel.getRangeAt(0);
  range.deleteContents();
  range.insertNode(node);
  range.setStartAfter(node);
  range.collapse(true);
  sel.removeAllRanges();
  sel.addRange(range);
}

/** A file's bytes as base64, without the "data:…;base64," in front. */
function fileAsBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error ?? new Error("read"));
    reader.onload = () => resolve(String(reader.result).replace(/^data:[^,]*,/, ""));
    reader.readAsDataURL(file);
  });
}

/** Keeps the cursor in the text when a toolbar button is pressed. */
const keepCursor = (e: MouseEvent) => e.preventDefault();

/** The message text and its toolbar (decision 33), with the rest of the sheet in between. */
export function RichEditor({ id, label, initialHtml, onChange, onError, onAttach, onBusy, tools, children, handleRef }: RichEditorProps) {
  const editorRef = useRef<HTMLDivElement>(null);
  const saved = useRef<Range | null>(null);
  const [first] = useState(initialHtml);
  const [active, setActive] = useState<{ toggles: Toggle[]; isBig: boolean }>({ toggles: [], isBig: false });
  const [color, setColor] = useState(COLORS[0].value);
  const [problem, setProblem] = useState<string | null>(null);
  const labelId = `${id}-label`;

  useLayoutEffect(() => {
    if (editorRef.current) editorRef.current.innerHTML = first;
  }, [first]);

  const readState = () => setActive({ toggles: TOGGLES.filter((m) => isOn(m.command)).map((m) => m.command), isBig: isBig() });

  // Remember where the cursor was, so a button, the colour list or the photo dialog can put it back.
  useEffect(() => {
    const onSelection = () => {
      const sel = document.getSelection();
      const el = editorRef.current;
      if (!sel || sel.rangeCount === 0 || !el || !el.contains(sel.anchorNode)) return;
      saved.current = sel.getRangeAt(0).cloneRange();
      readState();
    };
    document.addEventListener("selectionchange", onSelection);
    return () => document.removeEventListener("selectionchange", onSelection);
  }, []);

  const emit = () => {
    const el = editorRef.current;
    if (!el) return;
    onChange({ text: editorText(el), html: hasFormatting(el) ? el.innerHTML : null });
  };

  useImperativeHandle(handleRef, () => ({
    focusStart: () => {
      const el = editorRef.current;
      if (!el) return;
      el.focus();
      const range = document.createRange();
      range.selectNodeContents(el);
      range.collapse(true);
      const sel = document.getSelection();
      sel?.removeAllRanges();
      sel?.addRange(range);
      saved.current = range.cloneRange();
    },
    swapSignature: (oldSignature, newSignature) => {
      const el = editorRef.current;
      if (!el || !swapSignature(el, oldSignature, newSignature)) return;
      // The lines the cursor stood in may be gone.
      saved.current = null;
      emit();
    },
    dragOver: (at) => photoDrag.over(at),
    dropFiles: (paths, at) => {
      setProblem(null);
      return photoDrag.drop(paths, at);
    },
  }));

  const restoreCursor = () => {
    const el = editorRef.current;
    if (!el) return;
    el.focus();
    const sel = document.getSelection();
    if (!sel) return;
    let range = saved.current;
    if (!range) {
      range = document.createRange();
      range.selectNodeContents(el);
      range.collapse(false);
    }
    sel.removeAllRanges();
    sel.addRange(range);
  };

  const apply = (command: string, value?: string) => {
    restoreCursor();
    run(command, value);
    emit();
    readState();
  };

  const insertPhoto = (dataUrl: string) => {
    restoreCursor();
    if (!run("insertImage", dataUrl)) {
      const img = document.createElement("img");
      img.src = dataUrl;
      insertAtCursor(img);
    }
    // The browser tells about the new cursor a moment later; a next photo goes right behind now.
    const sel = document.getSelection();
    if (sel && sel.rangeCount > 0 && editorRef.current?.contains(sel.anchorNode)) saved.current = sel.getRangeAt(0).cloneRange();
    emit();
  };

  const selectPhoto = (photo: HTMLImageElement) => {
    const range = document.createRange();
    range.selectNode(photo);
    saved.current = range;
    restoreCursor();
  };
  const photoDrag = usePhotoDrag({
    editorRef,
    insert: (dataUrl, place) => {
      // The screen may have closed while the photo was read.
      if (!editorRef.current?.contains(place.startContainer)) return null;
      // Someone who went on typing in Aan or Onderwerp meanwhile keeps the cursor there.
      const field = document.activeElement;
      saved.current = place;
      insertPhoto(dataUrl);
      if (field instanceof HTMLInputElement) field.focus();
      return saved.current;
    },
    remove: (photo) => {
      selectPhoto(photo);
      if (!run("delete")) photo.remove();
    },
    select: selectPhoto,
    onUnusable: (paths) => {
      setProblem(t("compose.photoAttached"));
      onAttach(paths);
    },
    onBusy,
  });

  // A pasted picture (a screenshot, a copied photo) goes the way of a dropped photo: the core
  // redraws it smaller, so only a picture the core made itself ends up in the text.
  const pastePhoto = async (file: File) => {
    setProblem(null);
    try {
      const data = await fileAsBase64(file);
      const pasted = await api.pasteTextPhoto(data);
      if (pasted.dataUrl) insertPhoto(pasted.dataUrl);
      else setProblem(t("compose.photoNotUsable"));
    } catch (e: unknown) {
      onError(e);
    }
  };

  // Pasted text comes in as plain text: no outside formatting, scripts or links get in. Where
  // the clipboard holds words and a picture of them (a copied table), the words are taken.
  const handlePaste = (e: ClipboardEvent) => {
    e.preventDefault();
    const text = e.clipboardData.getData("text/plain");
    if (text) {
      if (!run("insertText", text)) insertAtCursor(document.createTextNode(text));
      emit();
      return;
    }
    const picture = Array.from(e.clipboardData.files ?? []).find((f) => f.type.startsWith("image/"));
    if (picture) void pastePhoto(picture);
  };

  return (
    <div className="compose-sheet">
      <div className="format-bar" role="toolbar" aria-label={t("compose.format")} aria-controls={id}>
        {TOGGLES.map((m) => (
          <button
            key={m.command}
            type="button"
            className={m.className}
            aria-pressed={active.toggles.includes(m.command)}
            onMouseDown={keepCursor}
            onClick={() => apply(m.command)}
          >
            {t(m.label)}
          </button>
        ))}
        <button
          type="button"
          className="format-bigger"
          aria-pressed={active.isBig}
          onMouseDown={keepCursor}
          onClick={() => apply("fontSize", active.isBig ? SIZE_NORMAL : SIZE_BIG)}
        >
          {t("compose.bigger")}
        </button>
        <label className="format-color">
          {t("compose.color")}
          <select
            value={color}
            onChange={(e) => {
              setColor(e.target.value);
              apply("foreColor", e.target.value);
            }}
          >
            {COLORS.map((c) => (
              <option key={c.value} value={c.value}>{t(c.label)}</option>
            ))}
          </select>
        </label>
        {tools}
      </div>
      {children}
      <span id={labelId} className="sr-only">{label}</span>
      <div
        id={id}
        ref={editorRef}
        className="rich-editor"
        contentEditable
        suppressContentEditableWarning
        role="textbox"
        aria-multiline="true"
        aria-labelledby={labelId}
        spellCheck
        lang="nl"
        onInput={emit}
        onPaste={handlePaste}
        onMouseDown={photoDrag.handleMouseDown}
        onDragStart={(e) => {
          if (e.target instanceof HTMLImageElement) e.preventDefault();
        }}
        onDrop={(e) => e.preventDefault()}
      />
      {photoDrag.mark && <div className="drop-mark" aria-hidden="true" style={photoDrag.mark} />}
      {problem && <p className="form-problem" role="alert">{problem}</p>}
    </div>
  );
}
