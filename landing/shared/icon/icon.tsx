import styles from "./icon.module.css";

/** Illustrations of the page: 100 x 100, geometric shapes and the inks of the application icon. */
const icons = {
  ai: (
    <>
      <g className={styles.face}>
        <path d="M14 20h72v46H48L30 84V66H14z" fill="#F1F2FF" stroke="#23265F" strokeWidth="4" strokeLinejoin="round"/>
        <circle className={styles.eye} cx="38" cy="42" r="6" fill="#23265F"/>
        <circle className={styles.eye} cx="62" cy="42" r="6" fill="#23265F"/>
        <path d="M40 54q10 7 20 0" fill="none" stroke="#23265F" strokeWidth="4" strokeLinecap="round"/>
      </g>
    </>
  ),
  files: (
    <>
      <path className={styles.paper} d="M30 28L36 8l16 12 14-10 6 18z" fill="#F1F2FF" stroke="#23265F" strokeWidth="4" strokeLinejoin="round"/>
      <path d="M22 30h56l-6 58H28z" fill="#3A3F9E" stroke="#23265F" strokeWidth="4" strokeLinejoin="round"/>
      <path d="M40 42l2 34M60 42l-2 34" stroke="#F1F2FF" strokeWidth="4"/>
      <path d="M14 30h72" stroke="#23265F" strokeWidth="6" strokeLinecap="round"/>
    </>
  ),
  maps: (
    <>
      <path d="M10 28l26-10 28 10 26-10v54L64 82 36 72 10 82z" fill="#F1F2FF" stroke="#23265F" strokeWidth="4" strokeLinejoin="round"/>
      <path d="M36 18v54M64 28v54" stroke="#23265F" strokeWidth="3"/>
      <path d="M52 60c-14-16-14-34 0-34s14 18 0 34z" fill="#F2762E" stroke="#23265F" strokeWidth="4"/>
      <circle cx="52" cy="39" r="4" fill="#F1F2FF"/>
    </>
  ),
  programs: (
    <>
      <g className={styles.pane}>
        <rect x="10" y="12" width="66" height="58" rx="4" fill="#F1F2FF" stroke="#23265F" strokeWidth="4"/>
        <path d="M12 14h62v16H12z" fill="#3A3F9E"/>
        <path d="M10 30h66" stroke="#23265F" strokeWidth="4"/>
        <path d="M22 42h20M22 54h14" stroke="#3A3F9E" strokeWidth="6" strokeLinecap="round"/>
      </g>
      <rect x="50" y="50" width="40" height="38" rx="3" fill="#F2762E" stroke="#23265F" strokeWidth="4"/>
      <path d="M50 62h40M70 50v12" stroke="#23265F" strokeWidth="4"/>
    </>
  ),
  recall: (
    <>
      <path d="M12 32h20l8-12h22l8 12h18v48H12z" fill="#F2762E" stroke="#23265F" strokeWidth="4" strokeLinejoin="round"/>
      <circle cx="50" cy="55" r="18" fill="#F1F2FF" stroke="#23265F" strokeWidth="4"/>
      <circle cx="50" cy="55" r="8" fill="#23265F"/>
      <rect x="74" y="38" width="8" height="6" fill="#F1F2FF"/>
    </>
  ),
  registry: (
    <>
      <rect x="16" y="10" width="68" height="80" rx="4" fill="#F1F2FF" stroke="#23265F" strokeWidth="4"/>
      <path d="M28 28h44M28 44h44M28 76h44" stroke="#3A3F9E" strokeWidth="6" strokeLinecap="round"/>
      <rect className={styles.entry} x="24" y="52" width="52" height="16" rx="3" fill="#F2762E" stroke="#23265F" strokeWidth="4"/>
    </>
  ),
  services: (
    <>
      <g className={styles.gear}>
        <path d="M34.9 22.0L35.0 11.7L49.0 11.7L49.1 22.0L53.9 24.0L61.3 16.8L71.2 26.7L64.0 34.1L66.0 38.9L76.3 39.0L76.3 53.0L66.0 53.1L64.0 57.9L71.2 65.3L61.3 75.2L53.9 68.0L49.1 70.0L49.0 80.3L35.0 80.3L34.9 70.0L30.1 68.0L22.7 75.2L12.8 65.3L20.0 57.9L18.0 53.1L7.7 53.0L7.7 39.0L18.0 38.9L20.0 34.1L12.8 26.7L22.7 16.8L30.1 24.0z" fill="#3A3F9E" stroke="#23265F" strokeWidth="4" strokeLinejoin="round"/>
        <circle cx="42" cy="46" r="11" fill="#F1F2FF" stroke="#23265F" strokeWidth="4"/>
      </g>
      <g className={styles.power}>
        <circle cx="74" cy="72" r="20" fill="#F2762E" stroke="#23265F" strokeWidth="4"/>
        <path d="M66.5 67a10 10 0 1 0 15 0M74 60v11" fill="none" stroke="#F1F2FF" strokeWidth="5" strokeLinecap="round"/>
      </g>
    </>
  ),
  telemetry: (
    <>
      <rect x="10" y="30" width="66" height="48" rx="4" fill="#F1F2FF" stroke="#23265F" strokeWidth="4"/>
      <path d="M12 33l31 25 31-25" fill="none" stroke="#23265F" strokeWidth="4"/>
      <path className={styles.arrow} d="M62 24h26M78 12l12 12-12 12" fill="none" stroke="#F2762E" strokeWidth="8" strokeLinecap="round" strokeLinejoin="round"/>
    </>
  ),
  voice: (
    <>
      <rect x="36" y="10" width="28" height="48" rx="14" fill="#F2762E" stroke="#23265F" strokeWidth="4"/>
      <path d="M24 44c0 34 52 34 52 0M50 70v16M34 88h32" fill="none" stroke="#23265F" strokeWidth="5" strokeLinecap="round"/>
      <path d="M42 26h16M42 36h16" stroke="#23265F" strokeWidth="3"/>
    </>
  ),
  "web-search": (
    <>
      <circle cx="42" cy="42" r="28" fill="#F1F2FF" stroke="#23265F" strokeWidth="5"/>
      <path d="M14 42h56M42 14c-16 18-16 38 0 56M42 14c16 18 16 38 0 56" fill="none" stroke="#3A3F9E" strokeWidth="3"/>
      <path d="M63 63l24 24" stroke="#23265F" strokeWidth="11" strokeLinecap="round"/>
    </>
  ),
};

export type IconName = keyof typeof icons;

export function Icon({ name }: { name: IconName }) {
  return (
    <svg className={styles.icon} viewBox="0 0 100 100" aria-hidden="true">
      {icons[name]}
    </svg>
  );
}
