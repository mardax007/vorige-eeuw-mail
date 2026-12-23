import { useCallback, useEffect, useRef, useState } from "react";
import { api, onFileDrag } from "../../api/client";
import { toVemError } from "../../api/errors";
import type { Account, AttachmentFile, Draft, VemError } from "../../api/types";
import { t } from "../../i18n";
import { ConfirmDialog } from "../common/ConfirmDialog";
import { ErrorBox } from "../common/ErrorBox";
import { Icon } from "../common/Icon";
import { useBackStep } from "../common/useBackStep";
import { formatBytes } from "../format";
import { mailAccounts } from "../folders";
import { useApp } from "../state/AppContext";
import { AddressField } from "./AddressField";
import { AttachButtons, AttachmentList } from "./AttachmentList";
import type { Point } from "./photoPlace";
import { RichEditor, type RichEditorHandle } from "./RichEditor";
import { formatAddressList, parseAddressList } from "./address";
import { mentionsAttachment, messageSize, shrinkable } from "./attachments";
import { textToHtml } from "./richText";
import { AUTOSAVE_MS, useAutosave } from "./useAutosave";

/** More recipients than this asks once before sending (docs/screens.md). */
export const MANY_RECIPIENTS = 10;

interface ComposeViewProps {
  initial: Draft;
  autosaveMs?: number;
  onClose: () => void;
}

interface Fields {
  accountId: string;
  /** One of the mailbox's other addresses (decision 32); null for its main address. */
  fromAddress: string | null;
  to: string;
  cc: string;
  bcc: string;
  subject: string;
  body: string;
  /** The text with formatting or photos (decision 33); null for plain text. */
  bodyHtml: string | null;
  attachments: string[];
  shrinkPhotos: boolean;
}

type AddressFieldName = "to" | "cc" | "bcc";

interface FieldProblem {
  field: AddressFieldName;
  text: string;
}

function fieldsOf(d: Draft): Fields {
  return {
    accountId: d.accountId,
    fromAddress: d.fromAddress ?? null,
    to: formatAddressList(d.to),
    cc: formatAddressList(d.cc),
    bcc: formatAddressList(d.bcc),
    subject: d.subject,
    body: d.bodyText,
    bodyHtml: d.bodyHtml ?? null,
    attachments: d.attachments,
    shrinkPhotos: d.shrinkPhotos,
  };
}

interface Sender {
  value: string;
  label: string;
  accountId: string;
  fromAddress: string | null;
}

function senderValue(accountId: string, fromAddress: string | null): string {
  return fromAddress ? `${accountId} ${fromAddress}` : accountId;
}

/** "Van": every mailbox with its main address, then its other addresses (decision 32). */
function senderChoices(mail: readonly Account[]): Sender[] {
  return mail.flatMap((a) => [
    { value: senderValue(a.id, null), label: `${a.displayName} <${a.email}>`, accountId: a.id, fromAddress: null },
    ...a.addresses.map((address) => ({
      value: senderValue(a.id, address),
      label: `${a.displayName} <${address}>`,
      accountId: a.id,
      fromAddress: address,
    })),
  ]);
}

/** What is wrong with the addresses before sending, and in which field; null when all is well. */
export function addressProblem(fields: Pick<Fields, AddressFieldName>): FieldProblem | null {
  const names: AddressFieldName[] = ["to", "cc", "bcc"];
  for (const field of names) {
    const invalid = parseAddressList(fields[field]).invalid;
    if (invalid.length > 0) return { field, text: t("compose.badAddress", { address: invalid[0] }) };
  }
  // Only BCC is fine too: a newsletter to the family with every address hidden.
  const hasReceiver = names.some((field) => field !== "cc" && parseAddressList(fields[field]).addresses.length > 0);
  if (!hasReceiver) return { field: "to", text: t("compose.needTo") };
  return null;
}

/**
 * What is known about the files that go along: size, what shrinking saves, whether each is still
 * there. Asked once per file; a large photo takes a moment, and its row shows the name meanwhile.
 */
function useAttachmentFiles(paths: readonly string[]): Readonly<Record<string, AttachmentFile>> {
  const [files, setFiles] = useState<Record<string, AttachmentFile>>({});
  const asked = useRef(new Set<string>());
  useEffect(() => {
    const fresh = paths.filter((p) => !asked.current.has(p));
    if (fresh.length === 0) return;
    fresh.forEach((p) => asked.current.add(p));
    api
      .attachmentInfo(fresh)
      .then((list) => setFiles((known) => ({ ...known, ...Object.fromEntries(list.map((f) => [f.path, f])) })))
      // The sizes are an extra: without them the files still go along, and a file that cannot be
      // read is said by the send itself.
      .catch(() => fresh.forEach((p) => asked.current.delete(p)));
  }, [paths]);
  return files;
}

/** The largest message the mailbox's provider takes; null while unknown or when it names none. */
function useSendLimit(accountId: string, isNeeded: boolean): number | null {
  const [limits, setLimits] = useState<Record<string, number | null>>({});
  const asked = useRef(new Set<string>());
  useEffect(() => {
    if (!isNeeded || accountId === "" || asked.current.has(accountId)) return;
    asked.current.add(accountId);
    api
      .sendSizeLimit(accountId)
      .then((limit) => setLimits((known) => ({ ...known, [accountId]: limit })))
      // No answer means no warning beforehand; a message that is too big is still refused and said.
      .catch(() => asked.current.delete(accountId));
  }, [accountId, isNeeded]);
  return limits[accountId] ?? null;
}

type SendQuestion = "noAttachment" | "many";

function recipientCountOf(fields: Pick<Fields, AddressFieldName>): number {
  return (["to", "cc", "bcc"] as const).reduce((n, field) => n + parseAddressList(fields[field]).addresses.length, 0);
}

/** "Nieuwe e-mail": write, attach, send. The text is kept in Concepten all along. */
export function ComposeView({ initial, autosaveMs = AUTOSAVE_MS, onClose }: ComposeViewProps) {
  const { accounts, appInfo, startSend, go, compose, showError, showUndo } = useApp();
  const [fields, setFields] = useState<Fields>(() => fieldsOf(initial));
  // A ref as well as state: a save right after another must reuse the id the first one got.
  const draftId = useRef<string | null>(initial.id ?? null);
  const [version, setVersion] = useState(0);
  const [isBccShown, setIsBccShown] = useState(initial.bcc.length > 0);
  const [problem, setProblem] = useState<FieldProblem | null>(null);
  const [error, setError] = useState<VemError | null>(null);
  const [isSavedNoteShown, setIsSavedNoteShown] = useState(false);
  const [isCloseRefused, setIsCloseRefused] = useState(false);
  const [question, setQuestion] = useState<SendQuestion | null>(null);
  const [isAttachProblemShown, setIsAttachProblemShown] = useState(false);
  const [isSending, setIsSending] = useState(false);
  // Dropped photos on their way into the text: sending or closing now would leave them behind.
  const [isPlacing, setIsPlacing] = useState(false);
  const isSendingRef = useRef(false);
  const isClosing = useRef(false);
  // The last save error, for when the screen is gone before it can show it.
  const lastSaveError = useRef<VemError | null>(null);
  const toRef = useRef<HTMLInputElement>(null);
  const ccRef = useRef<HTMLInputElement>(null);
  const bccRef = useRef<HTMLInputElement>(null);
  const editorRef = useRef<RichEditorHandle>(null);
  const attachProblemRef = useRef<HTMLParagraphElement>(null);
  const [initialHtml] = useState(() => initial.bodyHtml ?? textToHtml(initial.bodyText));
  const mail = mailAccounts(accounts);
  const senders = senderChoices(mail);
  const files = useAttachmentFiles(fields.attachments);
  const sendLimit = useSendLimit(fields.accountId, fields.attachments.length > 0 || fields.bodyHtml !== null);
  const isPhone = appInfo?.isPhone ?? false;

  // The cursor starts where the writing starts: at Aan for a new message, in the text for a
  // reply. Not on a phone, where that would raise the keyboard over half the screen at once.
  useEffect(() => {
    if (isPhone) return;
    if (initial.to.length === 0) toRef.current?.focus();
    else editorRef.current?.focusStart();
    // Once, when the screen opens: a later change of the fields must not move the cursor.
  }, []);

  const update = (patch: Partial<Fields>) => {
    setFields((f) => ({ ...f, ...patch }));
    setVersion((v) => v + 1);
    // A problem under a field goes away as soon as that field is changed.
    setProblem((p) => (p && p.field in patch ? null : p));
  };

  // Files dropped on the window (Windows): a photo over the text goes in there, the rest goes
  // along as attachments.
  const addPaths = useCallback((paths: readonly string[]) => {
    if (paths.length === 0) return;
    setFields((f) => {
      const fresh = paths.filter((p, i) => !f.attachments.includes(p) && paths.indexOf(p) === i);
      return fresh.length === 0 ? f : { ...f, attachments: [...f.attachments, ...fresh] };
    });
    setVersion((v) => v + 1);
  }, []);
  useEffect(() => {
    let isOver = false;
    let stop: (() => void) | undefined;
    const handlers = {
      onOver: (at: Point | null) => editorRef.current?.dragOver(at),
      onDrop: (paths: string[], at: Point | null) => addPaths(editorRef.current?.dropFiles(paths, at) ?? paths),
    };
    void onFileDrag(handlers).then((unlisten) => {
      if (isOver) unlisten();
      else stop = unlisten;
    });
    return () => {
      isOver = true;
      stop?.();
    };
  }, [addPaths]);

  // What stops the message from going because of its files: one that is gone, or more than the
  // provider takes (docs/phases/2b-send.md, task 4).
  const known = fields.attachments.flatMap((p) => (files[p] ? [files[p]] : []));
  const missing = known.find((f) => f.missing);
  const size = messageSize(known, fields.shrinkPhotos, { text: fields.body, html: fields.bodyHtml });
  const isTooBig = sendLimit !== null && size > sendLimit;
  const canShrinkMore = !fields.shrinkPhotos && shrinkable(known).length > 0;
  const tooBigText = isTooBig
    ? t(canShrinkMore ? "compose.tooBigShrink" : "compose.tooBig", { size: formatBytes(size), limit: formatBytes(sendLimit) })
    : null;
  const attachProblem = isAttachProblemShown && missing ? t("compose.missingStops", { name: missing.name }) : tooBigText;

  const buildDraft = useCallback(
    (id: string | null): Draft => ({
      ...initial,
      id,
      accountId: fields.accountId,
      fromAddress: fields.fromAddress,
      to: parseAddressList(fields.to).addresses,
      cc: parseAddressList(fields.cc).addresses,
      bcc: parseAddressList(fields.bcc).addresses,
      subject: fields.subject,
      bodyText: fields.body,
      bodyHtml: fields.bodyHtml,
      attachments: fields.attachments,
      shrinkPhotos: fields.shrinkPhotos,
    }),
    [fields, initial],
  );

  const hasContent =
    fields.to.trim() !== "" || fields.cc.trim() !== "" || fields.bcc.trim() !== "" || fields.subject.trim() !== "" ||
    fields.body.trim() !== initial.bodyText.trim() || fields.bodyHtml !== (initial.bodyHtml ?? null) ||
    fields.attachments.length > 0;

  const save = useCallback(async (): Promise<boolean> => {
    try {
      draftId.current = await api.saveDraft(buildDraft(draftId.current));
      setIsSavedNoteShown(true);
      setIsCloseRefused(false);
      return true;
    } catch (e: unknown) {
      const err = toVemError(e);
      lastSaveError.current = err;
      setError(err);
      return false;
    }
  }, [buildDraft]);

  // Left through the menu and the last save failed: the app says so, since this screen is gone.
  const onLastSaveFailed = useCallback(() => {
    if (lastSaveError.current) showError(lastSaveError.current);
  }, [showError]);

  const autosave = useAutosave({ version, hasContent, intervalMs: autosaveMs, save, onLastSaveFailed });

  const handleClose = async () => {
    if (isClosing.current) return;
    isClosing.current = true;
    // Close only when the text is safe in Concepten; otherwise the error stays, with the text.
    if (await autosave.flush()) {
      onClose();
      return;
    }
    isClosing.current = false;
    setIsCloseRefused(true);
  };
  // Android's back key is Sluiten: the text is kept in Concepten first, never thrown away.
  useBackStep(true, () => {
    if (!isSending && !isPlacing) void handleClose();
  }, 1);

  const addAttachments = async (photos: boolean) => {
    try {
      addPaths(await api.pickAttachments(photos));
    } catch (e: unknown) {
      setError(toVemError(e));
    }
  };

  // Weggooien: the message leaves Concepten and the screen closes. The bar at the bottom brings
  // it back, as with Verwijderen (docs/screens.md, "Mistakes"): no "are you sure?".
  const handleDiscard = async () => {
    if (isClosing.current || isSendingRef.current) return;
    isClosing.current = true;
    autosave.stop();
    // A save that is still running must end first, or it would put the message back.
    await autosave.flush();
    const thrown = buildDraft(null);
    try {
      if (draftId.current) await api.deleteDraft(draftId.current);
    } catch (e: unknown) {
      autosave.resume();
      isClosing.current = false;
      setError(toVemError(e));
      return;
    }
    if (hasContent || draftId.current) {
      showUndo(t("undo.discarded"), async () => {
        const id = await api.saveDraft(thrown);
        compose({ ...thrown, id });
      });
    }
    onClose();
  };

  const send = async () => {
    setQuestion(null);
    if (isSendingRef.current) return;
    isSendingRef.current = true;
    setIsSending(true);
    const release = () => {
      isSendingRef.current = false;
      setIsSending(false);
    };
    // Let a running save finish first and stop saving after it, or a copy stays behind in Concepten.
    if (!(await autosave.flush())) {
      release();
      return;
    }
    autosave.stop();
    try {
      const item = await api.sendMessage(buildDraft(draftId.current));
      startSend(item);
      go({ kind: "mail" });
    } catch (e: unknown) {
      autosave.resume();
      setError(toVemError(e));
      release();
    }
  };

  /** Versturen. `answered` holds the questions the user already said yes to. */
  const handleSend = (answered: readonly SendQuestion[] = []) => {
    if (isSendingRef.current) return;
    setQuestion(null);
    const found = addressProblem(fields);
    setProblem(found);
    if (found) {
      ({ to: toRef, cc: ccRef, bcc: bccRef })[found.field].current?.focus();
      return;
    }
    if (missing || isTooBig) {
      setIsAttachProblemShown(true);
      requestAnimationFrame(() => attachProblemRef.current?.focus());
      return;
    }
    // The text speaks of an attachment and there is none: the most common slip of all.
    const hasNothingAttached = fields.attachments.length === 0 && !(fields.bodyHtml ?? "").includes("<img");
    if (!answered.includes("noAttachment") && hasNothingAttached && mentionsAttachment(fields.body)) {
      return setQuestion("noAttachment");
    }
    if (!answered.includes("many") && recipientCountOf(fields) > MANY_RECIPIENTS) return setQuestion("many");
    void send();
  };

  const handleFrom = (picked: Sender) => {
    const before = mail.find((a) => a.id === fields.accountId)?.signature ?? "";
    const after = mail.find((a) => a.id === picked.accountId)?.signature ?? "";
    update({ accountId: picked.accountId, fromAddress: picked.fromAddress });
    // Each mailbox has its own signature (C6): the text gets the one of the mailbox it goes from.
    if (picked.accountId !== fields.accountId) editorRef.current?.swapSignature(before, after);
  };

  const recipientCount = recipientCountOf(fields);
  const problemFor = (field: AddressFieldName) => (problem?.field === field ? problem.text : null);
  const title = initial.inReplyTo ? t("compose.titleReply") : t("compose.title");

  return (
    <section className="compose" aria-label={title}>
      <h2 className="sr-only">{title}</h2>
      {error && <ErrorBox error={error} onClose={() => setError(null)} />}
      {isCloseRefused && <p className="form-problem" role="alert">{t("compose.notSavedStays")}</p>}
      <RichEditor
        id="compose-body"
        label={t("compose.body")}
        initialHtml={initialHtml}
        onChange={({ text, html }) => update({ body: text, bodyHtml: html })}
        onError={(e) => setError(toVemError(e))}
        onAttach={addPaths}
        onBusy={setIsPlacing}
        handleRef={editorRef}
        tools={
          <AttachButtons
            onAdd={() => void addAttachments(false)}
            onAddPhotos={appInfo?.isIphone ? () => void addAttachments(true) : undefined}
          />
        }
      >
        <div className="compose-head">
          <div className="compose-send">
            <button type="button" className="primary send-button" disabled={isSending || isPlacing} onClick={() => handleSend()}>
              <Icon name="sent" />
              {t("compose.send")}
            </button>
            <button type="button" disabled={isSending || isPlacing} onClick={handleClose}>{t("compose.close")}</button>
          </div>
          <div className="compose-fields">
            {senders.length > 1 && (
              <div className="compose-row">
                <label className="field-word" htmlFor="compose-from">{t("compose.from")}</label>
                <select
                  id="compose-from"
                  value={senderValue(fields.accountId, fields.fromAddress)}
                  onChange={(e) => {
                    const picked = senders.find((s) => s.value === e.target.value);
                    if (picked) handleFrom(picked);
                  }}
                >
                  {senders.map((s) => (
                    <option key={s.value} value={s.value}>{s.label}</option>
                  ))}
                </select>
              </div>
            )}
            <AddressField
              id="compose-to"
              label={t("compose.to")}
              value={fields.to}
              problem={problemFor("to")}
              inputRef={toRef}
              onChange={(to) => update({ to })}
            />
            <AddressField
              id="compose-cc"
              label={t("compose.cc")}
              value={fields.cc}
              problem={problemFor("cc")}
              inputRef={ccRef}
              onChange={(cc) => update({ cc })}
              extra={
                !isBccShown && (
                  <button type="button" className="quiet" onClick={() => setIsBccShown(true)}>{t("compose.addBcc")}</button>
                )
              }
            />
            {isBccShown && (
              <AddressField
                id="compose-bcc"
                label={t("compose.bcc")}
                hint={t("compose.bccHint")}
                value={fields.bcc}
                problem={problemFor("bcc")}
                inputRef={bccRef}
                onChange={(bcc) => update({ bcc })}
              />
            )}
            <div className="compose-row">
              <label className="field-word" htmlFor="compose-subject">{t("compose.subject")}</label>
              <input
                id="compose-subject"
                type="text"
                spellCheck
                lang="nl"
                value={fields.subject}
                onChange={(e) => update({ subject: e.target.value })}
              />
            </div>
          </div>
        </div>
        <AttachmentList
          paths={fields.attachments}
          files={files}
          shrinkPhotos={fields.shrinkPhotos}
          problem={attachProblem}
          problemRef={attachProblemRef}
          onRemove={(index) => update({ attachments: fields.attachments.filter((_, j) => j !== index) })}
          onShrinkChange={(shrinkPhotos) => update({ shrinkPhotos })}
        />
      </RichEditor>
      {/* At the end of the sheet, away from Versturen and Sluiten, so it is not pressed by mistake. */}
      <div className="compose-end">
        {!appInfo?.isPhone && <p className="hint">{t("compose.photoHint")}</p>}
        <p className="save-note" role="status">
          {isPlacing ? t("compose.photoPlacing") : isSavedNoteShown ? t("compose.saved") : ""}
        </p>
        <button type="button" className="quiet" disabled={isSending || isPlacing} onClick={() => void handleDiscard()}>
          <Icon name="trash" />
          {t("compose.discard")}
        </button>
      </div>
      {question && (
        <ConfirmDialog
          text={question === "many" ? t("compose.manyConfirm", { count: recipientCount }) : t("compose.noAttachmentConfirm")}
          confirmLabel={t("compose.manyYes")}
          onConfirm={() => handleSend(question === "many" ? ["noAttachment", "many"] : ["noAttachment"])}
          onCancel={() => setQuestion(null)}
        />
      )}
    </section>
  );
}
