// The app's language: the one the user chose, or the system's.
import { computed, localeSettings } from "nsh";
import { type LocaleTag, t as translate, type TranslationKey, type Translations } from "nsh/i18n";
import { kept } from "./kept";

export type Language = "zh-Hans" | "zh-Hant" | "en";
export type LanguageChoice = "system" | Language;

const languageNames: Record<Language, string> = { "zh-Hans": "简体中文", "zh-Hant": "繁體中文", en: "English" };

export const languages = ["system", "zh-Hans", "zh-Hant", "en"] as const satisfies readonly LanguageChoice[];
export const chosenLanguage = kept<LanguageChoice>("language", languages);

/** The first of the system's languages the app has; English when it has none. */
function ofSystem(tags: readonly string[]): Language {
  for (const tag of tags) {
    const [language, ...rest] = tag.toLowerCase().split(/[-_]/);
    if (language === "en") return "en";
    if (language !== "zh") continue;
    if (rest.includes("hans")) return "zh-Hans";
    return rest.some((part) => ["hant", "tw", "hk", "mo"].includes(part)) ? "zh-Hant" : "zh-Hans";
  }
  return "en";
}

export const language = computed<Language>(() => {
  const chosen = chosenLanguage();
  return chosen === "system" ? ofSystem(localeSettings().languages) : chosen;
});

/** What a choice is called: each language by its own name. */
export const nameOfLanguage = (choice: LanguageChoice) => (choice === "system" ? t("settings.follow_system") : languageNames[choice]);

/**
 * The text of `key` in the app's language. The language is named in each call, not set with
 * `setLocale`, which would hide the system's own languages from "follow system".
 */
export const t = <K extends TranslationKey>(key: K, options?: Omit<Translations[K], "locale">): string =>
  (translate as (key: string, options: { locale: LocaleTag }) => string)(key, { ...options, locale: language() });
