/** The installer is of no use there. */
export function isPhone(browser: string): boolean {
  return /Android|iPhone|iPad|iPod|Mobile/i.test(browser);
}

/** Safari on an iPad says that it is a Mac, and no Mac has a touch screen. Only the browser itself knows it. */
export function isDisguisedTablet(browser: string, touchPoints: number): boolean {
  return /Macintosh/.test(browser) && touchPoints > 1;
}
