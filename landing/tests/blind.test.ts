import assert from "node:assert/strict";
import { test } from "node:test";
import { lowered, stepAt } from "../features/steps/steps-viewer/blind";

const STEPS = 3;
const all = (progress: number) => [0, 1, 2].map((step) => lowered(progress, step, STEPS));

test("each step has its place in the scroll, with its capture whole and time to read it", () => {
  for (const near of [-0.1, 0, 0.1]) {
    assert.deepEqual(all(0 + near), [1, 0, 0]);
    assert.deepEqual(all(0.5 + near), [1, 1, 0]);
    assert.deepEqual(all(1 + near), [1, 1, 1]);
  }
});

test("the captures come down one after another, and never go back up on the way", () => {
  let before = all(0);
  for (let i = 1; i <= 100; i++) {
    const now = all(i / 100);
    now.forEach((down, step) => assert.ok(down >= (before[step] ?? 0)));
    assert.ok(now[2] === 0 || now[1] === 1);
    before = now;
  }
});

test("the step changes when its capture is half down", () => {
  assert.deepEqual(
    [0, 0.24, 0.26, 0.5, 0.74, 0.76, 1].map((p) => stepAt(p, STEPS)),
    [0, 0, 1, 1, 1, 2, 2],
  );
});
