import assert from "node:assert/strict";
import path from "node:path/posix";
import { test } from "node:test";
import { LANGUAGES } from "../core/language";
import { filesIn, read } from "./files";

const folders = ["app", "features", "shared"].flatMap(filesIn).filter((f) => f.endsWith("/es.json")).map(path.dirname);

for (const folder of folders) {
  const keys = (language: string) => Object.keys(JSON.parse(read(`${folder}/${language}.json`))).sort();

  test(`${folder} has the same texts in every language, and uses them all`, () => {
    for (const language of LANGUAGES) assert.deepEqual(keys(language), keys("es"), language);
    const code = filesIn(folder).filter((f) => path.dirname(f) === folder && f.endsWith(".tsx")).map(read).join("\n");
    const used = new Set([...code.matchAll(/(?:\bt|texts\[page\.language\])\.(\w+)/g)].map((match) => match[1]));
    assert.deepEqual(keys("es").filter((key) => !used.has(key)), []);
  });
}
