import { createContext, type ReactNode, useContext, useMemo } from "react";
import { createTranslator, type Locale, type Translate } from "@/lib/i18n";

type Value = { locale: Locale; t: Translate };

const LocaleContext = createContext<Value | null>(null);

type Props = {
  locale: Locale;
  /** Tests inject a translator (e.g. one that returns `⟦key⟧`). */
  translate?: Translate;
  children: ReactNode;
};

/**
 * The only way the locale reaches components (SPEC-0009 §3.6). SPEC-0013
 * changes `locale` on `settings:changed` (FR-61).
 */
export function LocaleProvider({ locale, translate, children }: Props) {
  const value = useMemo(
    () => ({ locale, t: translate ?? createTranslator(locale) }),
    [locale, translate],
  );
  return <LocaleContext.Provider value={value}>{children}</LocaleContext.Provider>;
}

function useLocaleContext(): Value {
  const value = useContext(LocaleContext);
  if (!value) throw new Error("useT/useLocale used outside <LocaleProvider>");
  return value;
}

export function useT(): Translate {
  return useLocaleContext().t;
}

export function useLocale(): Locale {
  return useLocaleContext().locale;
}
