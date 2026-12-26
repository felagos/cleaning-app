export const LANGUAGES = ["es", "en"] as const;

export type Language = (typeof LANGUAGES)[number];

/** The same texts in every language. If one is missing, the types do not match. */
export type Translations<T> = Record<Language, T>;

/** How each language calls itself. */
export const LANGUAGE_NAMES: Record<Language, string> = { es: "Español", en: "English" };

/** How social networks and messaging name each language. */
export const LOCALES: Record<Language, string> = { es: "es_ES", en: "en_US" };

export function isLanguage(text: string): text is Language {
  return (LANGUAGES as readonly string[]).includes(text);
}

export function otherThan(language: Language): Language {
  return language === "es" ? "en" : "es";
}

/** The one the browser prefers among those of the page. As in the application, English for the rest. */
export function preferredLanguage(acceptLanguage: string | null): Language {
  const accepted = (acceptLanguage ?? "")
    .split(",")
    .map((entry) => {
      const [tag = "", ...parameters] = entry.trim().split(";");
      const quality = parameters.map((p) => p.trim()).find((p) => p.startsWith("q="));
      return { language: tag.toLowerCase().split("-")[0], quality: quality ? Number(quality.slice(2)) : 1 };
    })
    .filter((a) => a.quality > 0)
    .sort((a, b) => b.quality - a.quality);
  return accepted.map((a) => a.language).find(isLanguage) ?? "en";
}
