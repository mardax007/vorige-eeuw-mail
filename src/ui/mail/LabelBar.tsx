import { useState } from "react";
import { api } from "../../api/client";
import type { Tag } from "../../api/types";
import { t } from "../../i18n";
import { ConfirmDialog } from "../common/ConfirmDialog";
import { Icon } from "../common/Icon";
import { useApp } from "../state/AppContext";
import { startPlace } from "../state/startPlace";

interface LabelBarProps {
  tag: Tag;
}

/** Above the mail with one label: delete the label. The mail itself stays. */
export function LabelBar({ tag }: LabelBarProps) {
  const { accounts, folders, reload, setLocation, showError } = useApp();
  const [isConfirming, setIsConfirming] = useState(false);
  const [isBusy, setIsBusy] = useState(false);

  const handleDelete = async () => {
    setIsConfirming(false);
    if (isBusy) return;
    setIsBusy(true);
    try {
      await api.deleteTag(tag.id);
      await reload();
      setLocation(startPlace(accounts, folders));
    } catch (e: unknown) {
      showError(e);
    } finally {
      setIsBusy(false);
    }
  };

  return (
    <div className="list-bar">
      <div className="button-row">
        <button type="button" className="danger-outline" disabled={isBusy} onClick={() => setIsConfirming(true)}>
          <Icon name="trash" />
          {isBusy ? t("tag.deleting") : t("tag.delete")}
        </button>
      </div>
      {isConfirming && (
        <ConfirmDialog
          text={t("tag.deleteConfirm", { name: tag.name })}
          confirmLabel={t("tag.delete")}
          onConfirm={() => void handleDelete()}
          onCancel={() => setIsConfirming(false)}
        />
      )}
    </div>
  );
}
