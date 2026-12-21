import { useT } from "@/lib/i18n-context";
import { SwitchRow } from "./rows";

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
 * The "Armazenamento" page (SPEC-0019 §3.7, SPEC-0025 §3.3): two switch rows,
 * each with its note as the subtitle. Turning Downloads off only stops the
 * scanner looking; the macOS decision stays (the note says where to change it).
 */
export function StorageFieldset({ scanDownloads, scanNodeModules, disabled, onToggle }: Props) {
  const t = useT();
  const values: Record<StorageField, boolean> = { scanDownloads, scanNodeModules };
  return (
    <div className="bb-rows" data-field="storage">
      {ROWS.map(({ field, label, note }) => (
        <SwitchRow
          key={field}
          name={field}
          label={t(label)}
          sub={t(note)}
          checked={values[field]}
          disabled={disabled}
          onChange={(on) => onToggle(field, on)}
        />
      ))}
    </div>
  );
}
