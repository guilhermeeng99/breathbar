import { useT } from "@/lib/i18n-context";

/** The two storage opt-ins (SPEC-0019 §3.7). */
export type StorageField = "scanDownloads" | "scanNodeModules";

type Props = {
  scanDownloads: boolean;
  scanNodeModules: boolean;
  disabled: boolean;
  onToggle: (field: StorageField, value: boolean) => void;
};

const ROWS: readonly { field: StorageField; label: string; note: string }[] = [
  {
    field: "scanDownloads",
    label: "settings.storage.downloads",
    note: "settings.storage.downloadsNote",
  },
  {
    field: "scanNodeModules",
    label: "settings.storage.nodeModules",
    note: "settings.storage.nodeModulesNote",
  },
];

/**
 * "Armazenamento" (SPEC-0019 §3.7): two checkboxes, each with its note. Turning
 * Downloads off only stops the scanner looking; the macOS decision stays
 * (the note says where to change it).
 */
export function StorageFieldset({ scanDownloads, scanNodeModules, disabled, onToggle }: Props) {
  const t = useT();
  const values: Record<StorageField, boolean> = { scanDownloads, scanNodeModules };
  return (
    <fieldset className="settings-group" data-field="storage">
      <legend className="settings-legend">{t("settings.storage.title")}</legend>
      {ROWS.map(({ field, label, note }) => {
        const noteId = `settings-${field}-note`;
        return (
          <div key={field}>
            <label className="settings-option bb-hit">
              <input
                type="checkbox"
                name={field}
                checked={values[field]}
                disabled={disabled}
                aria-describedby={noteId}
                onChange={(event) => onToggle(field, event.currentTarget.checked)}
              />
              <span>{t(label)}</span>
            </label>
            <p id={noteId} className="settings-note">
              {t(note)}
            </p>
          </div>
        );
      })}
    </fieldset>
  );
}
