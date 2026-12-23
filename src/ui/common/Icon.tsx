/**
 * Small line icons that sit next to a button's word, never instead of it (docs/screens.md).
 * Drawn here as plain SVG paths: nothing is downloaded, and they follow the text colour.
 */
const PATHS = {
  newMail: "M4 20h4L19 9l-4-4L4 16v4z M13.5 6.5l4 4",
  refresh: "M20 12a8 8 0 1 1-2.3-5.6 M20 4v5h-5",
  contacts: "M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7z M2.5 20c.6-3.4 3.2-5.5 6.5-5.5s5.9 2.1 6.5 5.5 M16 4.5a3.3 3.3 0 0 1 0 6.3 M18 14.8c1.9.7 3.2 2.5 3.5 5.2",
  settings: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M19.4 13.5l1.6 1.2-2 3.4-1.9-.7a7.6 7.6 0 0 1-2.1 1.2L14.7 21h-4l-.3-2.1a7.6 7.6 0 0 1-2.1-1.2l-1.9.7-2-3.4 1.6-1.2a7.7 7.7 0 0 1 0-2.4L4.4 10.3l2-3.4 1.9.7a7.6 7.6 0 0 1 2.1-1.2L10.7 3h4l.3 2.1a7.6 7.6 0 0 1 2.1 1.2l1.9-.7 2 3.4-1.6 1.2a7.7 7.7 0 0 1 0 2.4z",
  help: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z M9.6 9.3a2.5 2.5 0 0 1 4.8 1c0 1.7-2.4 2.2-2.4 3.7 M12 17.2v.1",
  inbox: "M3 13h5l1.5 3h5l1.5-3h5 M5.5 5h13L21 13v6H3v-6z",
  sent: "M21 3L3 10.5l7 2.5 2.5 7z M21 3L10 13",
  trash: "M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13 M10 11v6 M14 11v6",
  drafts: "M5 3h10l4 4v14H5z M14 3v5h5 M8 13h8 M8 17h5",
  junk: "M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6z M9 9l6 6 M15 9l-6 6",
  archive: "M3 4h18v4H3z M5 8v12h14V8 M10 12h4",
  outbox: "M12 3v12 M7 8l5-5 5 5 M4 15v5h16v-5",
  folder: "M3 6h6l2 2h10v11H3z",
  newsletter: "M4 5h13v14H6a2 2 0 0 1-2-2z M17 9h3v8a2 2 0 0 1-2 2 M7 9h7 M7 13h7 M7 17h4",
  all: "M3 13h5l1.5 3h5l1.5-3h5 M5.5 5h13L21 13v6H3v-6z M7 9h10",
  import: "M12 3v12 M7 10l5 5 5-5 M4 17v3h16v-3",
  phone: "M8 2h8a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1z M11 18h2",
  search: "M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13z M15.5 15.5L21 21",
  reply: "M9 6L3 12l6 6 M3 12h11a7 7 0 0 1 7 7",
  replyAll: "M8 6l-6 6 6 6 M13 6l-6 6 6 6 M7 12h8a6 6 0 0 1 6 6",
  forward: "M15 6l6 6-6 6 M21 12H10a7 7 0 0 0-7 7",
  move: "M3 6h6l2 2h10v11H3z M10 13h7 M14 10l3 3-3 3",
  label: "M3 12V4h8l10 10-8 8z M7.5 8.5v.1",
  star: "M12 3l2.8 5.8 6.2.9-4.5 4.4 1.1 6.3L12 17.4l-5.6 3 1.1-6.3L3 9.7l6.2-.9z",
  print: "M7 9V3h10v6 M7 17H4v-7h16v7h-3 M7 14h10v7H7z",
  back: "M15 5l-7 7 7 7",
  close: "M6 6l12 12 M18 6L6 18",
  attach: "M20 11.5l-8.2 8.2a5 5 0 0 1-7.1-7.1l8.9-8.9a3.4 3.4 0 0 1 4.8 4.8l-8.9 8.9a1.7 1.7 0 0 1-2.4-2.4l8.2-8.2",
} as const;

export type IconName = keyof typeof PATHS;

export function Icon({ name, filled = false }: { name: IconName; filled?: boolean }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 24 24"
      width="1.15em"
      height="1.15em"
      aria-hidden="true"
      focusable="false"
      fill={filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={PATHS[name]} />
    </svg>
  );
}
