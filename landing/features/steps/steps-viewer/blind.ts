/** Part of the way between two steps in which nothing moves, at each end: there is time to read. */
const STILL = 0.24;

const within = (value: number) => Math.min(1, Math.max(0, value));

/** How far down the capture of a step is, from 0 to 1, when the scroll has gone through `progress` of the section.
 *  The one of the first step is always down: the others fall in front of it. */
export function lowered(progress: number, step: number, steps: number): number {
  if (step === 0) return 1;
  const way = within((within(progress) * (steps - 1) - (step - 1) - STILL) / (1 - 2 * STILL));
  return way < 0.5 ? 2 * way ** 2 : 1 - 2 * (1 - way) ** 2;
}

/** The step that is read: the last one whose capture is at least half down. */
export function stepAt(progress: number, steps: number): number {
  let step = steps - 1;
  while (lowered(progress, step, steps) < 0.5) step--;
  return step;
}
