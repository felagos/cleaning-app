import assert from "node:assert/strict";
import { test } from "node:test";
import type { ApplicationTexts } from "../core/application";
import { preferredLanguage } from "../core/language";
import { isDisguisedTablet } from "../core/device";
import { openPage } from "../core/page";
import type { Application } from "../core/ports";

// Neither the files of the application nor a request are needed.
const application: Application = {
  version: "1.2.3",
  textsIn: (language) => ({ name: `name in ${language}` }) as ApplicationTexts,
};

test("the language is that of the browser, or English", () => {
  assert.equal(preferredLanguage("es-CL,es;q=0.9,en;q=0.8"), "es");
  assert.equal(preferredLanguage("fr-FR,fr;q=0.9,es;q=0.5,en;q=0.7"), "en");
  assert.equal(preferredLanguage("en;q=0.1, es"), "es");
  assert.equal(preferredLanguage("es;q=0, de"), "en");
  assert.equal(preferredLanguage(null), "en");
});

test("the page has the texts and the installer of the application", () => {
  const page = openPage("es", application, { browser: "Windows NT 10.0" });
  assert.equal(page.application.name, "name in es");
  assert.match(page.release.download, /\/v1\.2\.3\/windows-cleaner-1\.2\.3-x64-setup\.exe$/);
});

test("a phone is recognized by its browser", () => {
  const onPhone = (browser: string) => openPage("en", application, { browser }).onPhone;
  assert.ok(onPhone("Mozilla/5.0 (iPhone; CPU iPhone OS 19_0)"));
  assert.ok(onPhone("Mozilla/5.0 (Linux; Android 15) Mobile"));
  assert.ok(!onPhone("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"));
  assert.ok(!onPhone(""));
});

test("an iPad that says it is a Mac is recognized by its touch screen", () => {
  const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/19.0 Safari/605.1.15";
  assert.ok(isDisguisedTablet(mac, 5));
  assert.ok(!isDisguisedTablet(mac, 0));
  // A PC with a touch screen can install it.
  assert.ok(!isDisguisedTablet("Mozilla/5.0 (Windows NT 10.0; Win64; x64)", 10));
});
