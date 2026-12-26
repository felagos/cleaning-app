import assert from "node:assert/strict";
import { test } from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { LANGUAGE_NAMES, LANGUAGES } from "../core/language";
import { LanguageSwitch } from "../shared/language-switch/language-switch";

for (const language of LANGUAGES) {
  test(`in ${language}, all the languages are seen in the same order and only the others are links`, () => {
    const html = renderToStaticMarkup(createElement(LanguageSwitch, { language, short: true }));
    const places = LANGUAGES.map((other) => html.indexOf(LANGUAGE_NAMES[other]));
    assert.ok(
      places.every((place, i) => place > (places[i - 1] ?? 0)),
      html,
    );
    assert.match(html, new RegExp(`<span[^>]*aria-current="true"[^>]*><span[^>]*>${LANGUAGE_NAMES[language]}<`));
    const links = [...html.matchAll(/href="\/(\w+)"/g)].map((match) => match[1]);
    assert.deepEqual(
      links,
      LANGUAGES.filter((other) => other !== language),
    );
  });
}
