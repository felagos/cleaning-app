import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { preferredLanguage } from "../lib/languages";
import en from "../locales/en.json";
import es from "../locales/es.json";

const root = path.resolve(import.meta.dirname, "..");

function keysOf(node: object, prefix = ""): string[] {
  return Object.entries(node).flatMap(([key, value]) =>
    typeof value === "object" ? keysOf(value, `${prefix}${key}.`) : [prefix + key],
  );
}

const code = ["app", "components"]
  .flatMap((folder) => readdirSync(path.join(root, folder), { recursive: true, encoding: "utf8" }).map((f) => path.join(root, folder, f)))
  .filter((file) => file.endsWith(".tsx"))
  .map((file) => readFileSync(file, "utf8"))
  .join("\n");
const used = new Set([...code.matchAll(/\bt\.(\w+\.\w+)/g)].map((match) => match[1]));

test("both languages have the same texts", () => {
  assert.deepEqual(keysOf(en).sort(), keysOf(es).sort());
});

test("every text is used", () => {
  assert.deepEqual(
    keysOf(es).filter((key) => !used.has(key)),
    [],
  );
});

test("the language is that of the browser, or English", () => {
  assert.equal(preferredLanguage("es-CL,es;q=0.9,en;q=0.8"), "es");
  assert.equal(preferredLanguage("fr-FR,fr;q=0.9,es;q=0.5,en;q=0.7"), "en");
  assert.equal(preferredLanguage("en;q=0.1, es"), "es");
  assert.equal(preferredLanguage("es;q=0, de"), "en");
  assert.equal(preferredLanguage(null), "en");
});
