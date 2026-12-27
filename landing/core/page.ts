import type { ApplicationTexts } from "./application";
import { isPhone } from "./device";
import type { Language } from "./language";
import type { Application, Visitor } from "./ports";
import { type Release, releaseOf } from "./release";

/** All that the sections need to draw themselves. */
export type Page = {
  language: Language;
  /** The installer is of no use there. */
  onPhone: boolean;
  application: ApplicationTexts;
  release: Release;
};

export function openPage(language: Language, application: Application, visitor: Visitor): Page {
  return {
    language,
    onPhone: isPhone(visitor.browser),
    application: application.textsIn(language),
    release: releaseOf(application.version),
  };
}
