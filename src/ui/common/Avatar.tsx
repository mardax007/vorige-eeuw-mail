/** Soft colours with dark letters: the letters keep 7:1 on every one of them. */
const TINTS = [
  { bg: "#dbe7f5", fg: "#14365a" },
  { bg: "#dcefe3", fg: "#14432a" },
  { bg: "#f6e3cf", fg: "#5a3108" },
  { bg: "#ece0f3", fg: "#3e1d57" },
  { bg: "#f6dcdc", fg: "#5c1616" },
  { bg: "#d9eef0", fg: "#0f4148" },
];

function initials(name: string, email: string): string {
  const words = name.replace(/[^\p{L}\p{N} ]/gu, " ").trim().split(/\s+/).filter(Boolean);
  if (words.length === 0) return (email[0] ?? "?").toUpperCase();
  const first = words[0][0];
  const last = words.length > 1 ? words[words.length - 1][0] : "";
  return (first + last).toUpperCase();
}

function tint(key: string) {
  let h = 0;
  for (const ch of key.toLowerCase()) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return TINTS[h % TINTS.length];
}

/** A round badge with the sender's initials, so a known name is found at a glance. Decoration only. */
export function Avatar({ name, email }: { name: string; email: string }) {
  const c = tint(email || name);
  return (
    <span className="avatar" aria-hidden="true" style={{ background: c.bg, color: c.fg }}>
      {initials(name, email)}
    </span>
  );
}
