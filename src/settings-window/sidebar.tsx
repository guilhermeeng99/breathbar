import { type KeyboardEvent, type Ref, useRef } from "react";
import { Bell, HardDrive, Info, PanelTop, RefreshCw, Settings } from "@/components/ui/icons";
import { useT } from "@/lib/i18n-context";
import { useAppVersion } from "./use-app-version";

/** The Settings pages, in sidebar order (SPEC-0025 §3.3). */
export const PAGES = [
  { id: "general", title: "settings.page.general", Icon: Settings },
  { id: "menubar", title: "settings.page.menuBar", Icon: PanelTop },
  { id: "notifications", title: "settings.notifications.legend", Icon: Bell },
  { id: "storage", title: "settings.storage.title", Icon: HardDrive },
  { id: "updates", title: "update.legend", Icon: RefreshCw },
  { id: "about", title: "about.legend", Icon: Info },
] as const;

export type PageId = (typeof PAGES)[number]["id"];

export function isPageId(v: unknown): v is PageId {
  return PAGES.some((p) => p.id === v);
}

type Props = {
  page: PageId;
  onSelect: (page: PageId) => void;
  /** The selected page's button, for the window's initial focus. */
  selectedRef: Ref<HTMLButtonElement>;
};

/**
 * The Settings sidebar (SPEC-0025 §3.3): the app name and version, then one
 * button per page with its coloured icon tile. The selected page has
 * `aria-current="page"`; Up and Down select the previous or next page and move
 * focus with it, as in a macOS sidebar.
 */
export function Sidebar({ page, onSelect, selectedRef }: Props) {
  const t = useT();
  const version = useAppVersion();
  const list = useRef<HTMLUListElement>(null);

  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const buttons = [...(list.current?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
    const at = buttons.findIndex((b) => b === document.activeElement);
    const from = at >= 0 ? at : PAGES.findIndex((p) => p.id === page);
    const to = Math.min(PAGES.length - 1, Math.max(0, from + (event.key === "ArrowDown" ? 1 : -1)));
    const next = PAGES[to];
    if (!next) return;
    onSelect(next.id);
    buttons[to]?.focus();
  };

  return (
    <nav className="settings-sidebar" aria-label={t("settings.window.title")}>
      <div className="settings-brand">
        <p className="settings-brand-name">Breathbar</p>
        {version !== null && <p className="settings-brand-version">{t("about.version", { version })}</p>}
      </div>
      <ul ref={list} className="settings-nav" onKeyDown={onKeyDown}>
        {PAGES.map(({ id, title, Icon }) => {
          const selected = id === page;
          return (
            <li key={id}>
              <button
                type="button"
                className="settings-nav-item bb-hit"
                aria-current={selected ? "page" : undefined}
                ref={selected ? selectedRef : undefined}
                onClick={() => onSelect(id)}
              >
                <span className={`settings-tile settings-tile--${id}`}>
                  <Icon aria-hidden="true" />
                </span>
                {t(title)}
              </button>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
