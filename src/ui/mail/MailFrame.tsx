import { t } from "../../i18n";
import { hasOwnColors, type Look } from "../theme";

/**
 * Content-Security-Policy for the mail frame. Nothing loads except pictures inside the message,
 * and pictures from the internet only after "Afbeeldingen tonen".
 */
export function mailCsp(allowRemoteImages: boolean): string {
  const img = allowRemoteImages ? "img-src data: cid: https:" : "img-src data: cid:";
  return `default-src 'none'; ${img}; style-src 'unsafe-inline'`;
}

function escapeAttr(value: string): string {
  return value.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
}

/**
 * Whether a mail is shown in the dark look: only in the dark look, and only a mail that brings
 * no colours of its own (decision 36). A newsletter keeps the white sheet its sender made it for.
 */
export function showsDark(html: string, look: Look): boolean {
  return look === "dark" && !hasOwnColors(html);
}

/** The whole document for the frame: the CSP comes first, before any of the mail. */
export function buildSrcdoc(html: string, allowRemoteImages: boolean, textSize: number, isDark = false): string {
  const csp = escapeAttr(mailCsp(allowRemoteImages));
  // The frame cannot read the app's CSS variables; these are base.css's --ink, --surface and
  // --accent, of the light look or of the dark one.
  const colors = isDark ? "color:#eef1f4;background:#1d2126" : "color:#1a1d21;background:#fff";
  const link = isDark ? "#8fc1f2" : "#1f4e79";
  const style =
    `:root{color-scheme:${isDark ? "dark" : "light"}}` +
    `body{font-family:"Segoe UI Variable Text","Segoe UI",Roboto,"Noto Sans",system-ui,sans-serif;` +
    `font-size:${textSize}px;line-height:1.6;${colors};margin:16px 20px;` +
    `overflow-wrap:anywhere}img{max-width:100%;height:auto}a[href]{color:${link}}` +
    // Afdrukken: on paper the dark look's light letters would not show.
    (isDark ? "@media print{body{color:#1a1d21;background:#fff}a[href]{color:#1f4e79}}" : "");
  return (
    `<!doctype html><html><head><meta charset="utf-8">` +
    `<meta http-equiv="Content-Security-Policy" content="${csp}">` +
    `<style>${style}</style></head><body>${html}</body></html>`
  );
}

/** The only sandbox permission: links may ask for a new window, which the shell catches. */
export const MAIL_SANDBOX = "allow-popups";

/**
 * On a phone. Android's WebView opens no new windows, so a link aimed at one does nothing there.
 * Instead a tapped link may lead the app's own window away, which the shell's navigation handler
 * refuses while it opens the link outside (the same handler as on Windows). Only a tap counts:
 * the frame still runs no scripts, so it cannot navigate by itself.
 */
export const PHONE_MAIL_SANDBOX = "allow-popups allow-top-navigation-by-user-activation";

/** The core gives every link target="_blank"; on a phone it becomes target="_top". */
export function linksToTop(html: string): string {
  return html.replace(/target="_blank"/g, 'target="_top"');
}

interface MailFrameProps {
  html: string;
  allowRemoteImages: boolean;
  textSize: number;
  /** The Android app (AppInfo.isPhone), where links go through the app's own window. */
  isPhoneApp?: boolean;
  /** The look of the screens; a mail without colours of its own follows it. */
  look?: Look;
}

/**
 * HTML mail, only ever inside a sandboxed frame. The sandbox allows popups and nothing else: no scripts,
 * no same origin (so the mail cannot reach the app or the Rust core), and popups stay sandboxed too.
 * The core gives every link target="_blank", so a click becomes a new-window request; the shell denies it
 * and opens http(s) links in the system browser, or our own Write screen for mailto.
 */
export function MailFrame({ html, allowRemoteImages, textSize, isPhoneApp = false, look = "light" }: MailFrameProps) {
  const isDark = showsDark(html, look);
  return (
    <iframe
      className={isDark ? "mail-frame dark" : "mail-frame"}
      title={t("read.frameTitle")}
      sandbox={isPhoneApp ? PHONE_MAIL_SANDBOX : MAIL_SANDBOX}
      referrerPolicy="no-referrer"
      srcDoc={buildSrcdoc(isPhoneApp ? linksToTop(html) : html, allowRemoteImages, textSize, isDark)}
    />
  );
}
