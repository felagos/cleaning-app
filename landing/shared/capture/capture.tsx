import type { Language } from "@/core/language";
import styles from "./capture.module.css";

/** Real captures of the application, with their size. Each one has others, as wide as `smaller` says, for screens that
 * do not enlarge. `shown` is the width that its section gives it on a wide window. */
export const SIZES = {
  ia: { width: 1132, height: 989, smaller: [660, 780], shown: "min(48.3vw, 48.75rem)" },
  sel: { width: 1602, height: 1099, smaller: [928], shown: "58rem" },
  det: { width: 1602, height: 1099, smaller: [928], shown: "58rem" },
  rev: { width: 1602, height: 1099, smaller: [928], shown: "58rem" },
  adv: { width: 1132, height: 1179, smaller: [710, 840], shown: "min(52vw, 52.5rem)" },
  prog: { width: 1248, height: 943, smaller: [928], shown: "58rem" },
} as const;

/** On phones, a whole window cannot be read: only the part that proves what the text says, with its size. It is also a
 * real capture, of a narrow window with the text of the application at 200 %. */
const DETAILS: Record<CaptureName, Record<Language, [width: number, height: number]>> = {
  ia: { es: [678, 629], en: [678, 661] },
  sel: { es: [634, 372], en: [634, 372] },
  det: { es: [634, 427], en: [634, 427] },
  rev: { es: [646, 605], en: [633, 605] },
  adv: { es: [616, 442], en: [616, 442] },
  prog: { es: [678, 926], en: [678, 910] },
};

export type CaptureName = keyof typeof SIZES;

type Props = { name: CaptureName; language: Language; alt: string };

const detailOf = (name: CaptureName, language: Language) => `/img/${name}-${language}-n.webp`;

/** Only the detail, for what places it apart from the whole window. */
export function Detail({ name, language, alt }: Props) {
  const [width, height] = DETAILS[name][language];
  return (
    <img className={styles.capture} src={detailOf(name, language)} width={width} height={height} alt={alt} loading="lazy" />
  );
}

/** The whole window, or its detail on phones. */

export function Capture({ name, language, alt, first = false }: Props & { first?: boolean }) {
  const { width, height, smaller, shown } = SIZES[name];
  const [detailWidth, detailHeight] = DETAILS[name][language];
  const file = `/img/${name}-${language}`;
  const sources = [...smaller.map((w) => `${file}-${w}.webp ${w}w`), `${file}.webp ${width}w`];
  return (
    <picture>
      <source media="(max-width: 43.75em)" srcSet={detailOf(name, language)} width={detailWidth} height={detailHeight} />
      <img
        className={styles.capture}
        src={`${file}.webp`}
        srcSet={sources.join(", ")}
        sizes={`(min-width: 68.01em) ${shown}, 85vw`}
        width={width}
        height={height}
        alt={alt}
        loading={first ? "eager" : "lazy"}
        fetchPriority={first ? "high" : "auto"}
      />
    </picture>
  );
}
