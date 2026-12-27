// Takes the place of the polyfills of Next.js, in `next.config.ts`. Of those, Chrome 111 and Safari 16.4, the oldest
// that it supports, only lack this one.
if (!("canParse" in URL)) {
  URL.canParse = (url, base) => {
    try {
      return Boolean(new URL(url, base));
    } catch {
      return false;
    }
  };
}
