import assert from "node:assert/strict";
import { test } from "node:test";
import robots from "../app/robots";
import sitemap from "../app/sitemap";
import { LANGUAGES } from "../core/language";
import { SITE } from "../core/site";
import { filesIn } from "./files";

test("search engines find the page in every language, and each one names the others", () => {
  assert.equal(robots().sitemap, `${SITE}/sitemap.xml`);
  const pages = sitemap();
  assert.deepEqual(pages.map((page) => page.url), LANGUAGES.map((language) => `${SITE}/${language}`));
  for (const page of pages) {
    assert.deepEqual(Object.keys(page.alternates?.languages ?? {}), [...LANGUAGES, "x-default"]);
  }
});

test("there is an image to share in every language", () => {
  for (const language of LANGUAGES) assert.ok(filesIn("public/img").includes(`public/img/share-${language}.png`));
});
