import { useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { ChevronDown, ChevronRight, EyeOff } from "@/components/ui/icons";
import { useOpenTarget } from "@/hooks/use-open-target";
import { type AccessItem, accessRowModel } from "@/lib/access";
import { useT } from "@/lib/i18n-context";
import { type AccessDto, allowDownloads, openSystemSettings, relaunchBreathbar } from "@/lib/ipc";

const openFda = () => openSystemSettings("fullDiskAccess");
const openFilesAndFolders = () => openSystemSettings("filesAndFolders");

type ItemProps = {
  item: AccessItem;
  onAllow: () => void;
  onFiles: () => void;
};

function Item({ item, onAllow, onFiles }: ItemProps) {
  const t = useT();
  const uid = useId();
  return (
    <li className="access-item">
      <span className="access-path" data-user-data>
        {item.displayPath}
      </span>{" "}
      <span className="access-reason">{t(item.reasonKey)}</span>
      {item.action === "allowDownloads" && (
        <>
          {item.noteKey && (
            <p id={`${uid}-note`} className="access-note">
              {t(item.noteKey)}
            </p>
          )}
          <span id={`${uid}-label`} hidden>
            {t("access.allowDownloadsLabel")}
          </span>
          <Button
            variant="secondary"
            className="access-item-button"
            aria-describedby={`${uid}-label ${uid}-note`}
            onClick={onAllow}
          >
            {t("access.allowDownloads")}
          </Button>
        </>
      )}
      {item.action === "filesAndFolders" && (
        <Button variant="secondary" className="access-item-button" onClick={onFiles}>
          {t("access.openSettings")}
        </Button>
      )}
    </li>
  );
}

/**
 * "Lugares que não consigo ver (N)" (SPEC-0019 §3.6, UX §3.4): one collapsed
 * line, opt-in only, never expands by itself. Props only (no store), so
 * SPEC-0020 can mount it anywhere. Local state resets with the home view on
 * `panel:hidden` (SPEC-0009's `viewEpoch`).
 */
export function AccessRow({ access }: { access: AccessDto }) {
  const t = useT();
  const uid = useId();
  const [open, setOpen] = useState(false);
  const [listOpen, setListOpen] = useState(false);
  const fda = useOpenTarget(openFda);
  const files = useOpenTarget(openFilesAndFolders);
  const relaunch = useOpenTarget(relaunchBreathbar);
  const allow = useOpenTarget(allowDownloads);
  const model = accessRowModel(access);
  if (model.hidden) return null;
  const openFailed = fda.failed || files.failed || relaunch.failed;
  // "Permitir" saves a setting; it opens nothing.
  const failure = allow.failed ? t("settings.error.save") : openFailed ? t("storage.openFailed") : "";
  const Chevron = open ? ChevronDown : ChevronRight;

  return (
    <div className="access">
      <button
        type="button"
        className="access-toggle bb-hit"
        aria-expanded={open}
        aria-controls={`${uid}-body`}
        onClick={() => setOpen((o) => !o)}
      >
        <EyeOff className="access-icon bb-icon" aria-hidden="true" />
        <span className="access-title">{t("access.title", { count: model.count })}</span>
        <Chevron className="access-chevron bb-icon" aria-hidden="true" />
      </button>
      {open && (
        <div id={`${uid}-body`} className="access-body text-secondary">
          {model.paragraphs.map((key) => (
            <p key={key} className="access-text">
              {t(key)}
            </p>
          ))}
          {model.steps.length > 0 && (
            <ol className="access-steps">
              {model.steps.map((key) => (
                <li key={key}>{t(key)}</li>
              ))}
            </ol>
          )}
          {model.buttons.length > 0 && (
            <div className="access-actions">
              {model.buttons.map((b) => (
                <Button
                  key={b.action}
                  variant={b.variant}
                  onClick={b.action === "relaunch" ? relaunch.trigger : fda.trigger}
                >
                  {t(b.label)}
                </Button>
              ))}
            </div>
          )}
          <Button
            variant="link"
            aria-expanded={listOpen}
            aria-controls={`${uid}-list`}
            onClick={() => setListOpen((o) => !o)}
          >
            {t("access.list")}
          </Button>
          {listOpen && (
            <ul id={`${uid}-list`} className="access-list">
              {model.items.map((item) => (
                <Item key={item.key} item={item} onAllow={allow.trigger} onFiles={files.trigger} />
              ))}
              {model.more > 0 && <li className="access-item">{t("access.more", { count: model.more })}</li>}
            </ul>
          )}
        </div>
      )}
      <p role="status" aria-live="polite" className="storage-status text-secondary">
        {failure}
      </p>
    </div>
  );
}
