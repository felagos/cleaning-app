import { LANGUAGES, type Language } from "./language";

/** Where the page is published. With another domain, only this changes. */
export const SITE = "https://cleaning-app-tau-six.vercel.app";

export const addressIn = (language: Language) => `${SITE}/${language}`;

/** The same page in each language, for search engines. The root chooses the one of the visitor. */
export const TRANSLATED_ADDRESSES: Record<string, string> = {
  ...Object.fromEntries(LANGUAGES.map((language) => [language, addressIn(language)])),
  "x-default": `${SITE}/`,
};
