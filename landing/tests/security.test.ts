import assert from "node:assert/strict";
import { test } from "node:test";
import config from "../next.config";

test("every address is sent with the security headers", async () => {
  const rules = (await config.headers?.()) ?? [];
  const everywhere = rules.find((rule) => rule.source === "/:path*");
  const sent = Object.fromEntries((everywhere?.headers ?? []).map(({ key, value }) => [key, value]));
  assert.match(sent["Content-Security-Policy"] ?? "", /frame-ancestors 'none'/);
  assert.equal(sent["X-Content-Type-Options"], "nosniff");
  assert.equal(sent["Referrer-Policy"], "same-origin");
});
