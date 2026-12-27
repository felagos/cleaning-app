import assert from "node:assert/strict";
import { test } from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import type { ApplicationTexts } from "../core/application";
import { LANGUAGES } from "../core/language";
import { openPage } from "../core/page";
import type { Application } from "../core/ports";
import { Header } from "../features/header/header";
import { Download } from "../shared/download/download";

const application: Application = { version: "1.2.3", textsIn: () => ({}) as ApplicationTexts };

for (const language of LANGUAGES) {
  const seenBy = (browser: string) =>
    renderToStaticMarkup(createElement(Download, { page: openPage(language, application, { browser }) }));

  test(`in ${language}, a phone sends the address first and still finds the installer`, () => {
    const phone = seenBy("Mozilla/5.0 (Linux; Android 15) Mobile");
    assert.match(phone, /<button.*<a href="[^"]*-setup\.exe"/);
    assert.doesNotMatch(seenBy("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"), /<button/);
  });

  test(`in ${language}, the button of the header downloads the installer, except on a phone`, () => {
    const header = (browser: string) =>
      renderToStaticMarkup(createElement(Header, { page: openPage(language, application, { browser }) }));
    assert.match(header("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"), /-setup\.exe"/);
    assert.match(header("Mozilla/5.0 (iPad; CPU OS 19_0)"), /href="#download"/);
  });
}
