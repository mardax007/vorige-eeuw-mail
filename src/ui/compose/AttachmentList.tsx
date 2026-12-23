import type { Ref } from "react";
import type { AttachmentFile } from "../../api/types";
import { t } from "../../i18n";
import { Icon } from "../common/Icon";
import { fileName, formatBytes } from "../format";
import { sentSize, shrinkable } from "./attachments";

interface AttachmentListProps {
  paths: readonly string[];
  /** What is known about each file, by path; a file still being looked at is not in it yet. */
  files: Readonly<Record<string, AttachmentFile>>;
  shrinkPhotos: boolean;
  /** What stops the message from going (too big, a file that is gone); shown under the list. */
  problem: string | null;
  problemRef?: Ref<HTMLParagraphElement>;
  onRemove: (index: number) => void;
  onShrinkChange: (on: boolean) => void;
}

interface AttachButtonsProps {
  onAdd: () => void;
  /** An iPhone keeps photos apart from files, so there they have a button of their own. */
  onAddPhotos?: () => void;
}

export function AttachButtons({ onAdd, onAddPhotos }: AttachButtonsProps) {
  return (
    <>
      <button type="button" className="format-attach" onClick={onAdd}>
        <Icon name="attach" />
        {t("compose.attach")}
      </button>
      {onAddPhotos && (
        <button type="button" onClick={onAddPhotos}>
          <Icon name="attach" />
          {t("compose.attachPhotos")}
        </button>
      )}
    </>
  );
}

/** The files that go along: each with its size, and "Foto's kleiner maken" when it would help. */
export function AttachmentList({ paths, files, shrinkPhotos, problem, problemRef, onRemove, onShrinkChange }: AttachmentListProps) {
  const known = paths.flatMap((p) => (files[p] ? [files[p]] : []));
  const photos = shrinkable(known);
  const total = known.reduce((sum, f) => sum + sentSize(f, shrinkPhotos), 0);
  const isAllKnown = known.length === paths.length;

  if (paths.length === 0 && !problem) return null;
  return (
    <div className="compose-attachments">
      {paths.length > 0 && (
        <ul aria-label={t("read.attachments")}>
          {paths.map((path, i) => {
            const file = files[path];
            const name = file?.name ?? fileName(path);
            const isShrunk = shrinkPhotos && file?.shrunkSize != null;
            return (
              <li key={`${path}-${i}`} className="attachment-row">
                <span className="attachment-name">{name}</span>
                {file && !file.missing && (
                  <span className="attachment-size">
                    {isShrunk
                      ? t("compose.attachShrunk", { size: formatBytes(file.size), small: formatBytes(sentSize(file, true)) })
                      : formatBytes(file.size)}
                  </span>
                )}
                <button
                  type="button"
                  aria-label={t("compose.removeAttachmentNamed", { name })}
                  onClick={() => onRemove(i)}
                >
                  {t("compose.removeAttachment")}
                </button>
                {file?.missing && (
                  <p className="form-problem attachment-missing" role="alert">
                    {t("compose.attachMissing")}
                  </p>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {paths.length > 1 && isAllKnown && (
        <p className="attachment-total">{t("compose.attachTotal", { size: formatBytes(total) })}</p>
      )}
      {photos.length > 0 && (
        <div className="shrink-choice">
          <label className="check-row">
            <input
              type="checkbox"
              checked={shrinkPhotos}
              aria-describedby="compose-shrink-hint"
              onChange={(e) => onShrinkChange(e.target.checked)}
            />
            {t("compose.shrinkPhotos")}
          </label>
          <p id="compose-shrink-hint" className="hint">
            {t("compose.shrinkHint", {
              from: formatBytes(photos.reduce((sum, f) => sum + f.size, 0)),
              to: formatBytes(photos.reduce((sum, f) => sum + sentSize(f, true), 0)),
            })}
          </p>
        </div>
      )}
      {problem && (
        <p ref={problemRef} className="form-problem" role="alert" tabIndex={-1}>
          {problem}
        </p>
      )}
    </div>
  );
}
