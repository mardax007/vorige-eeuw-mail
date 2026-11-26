import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { buildSrcdoc, linksToTop, MailFrame, mailCsp, showsDark } from "./MailFrame";

describe("MailFrame", () => {
  it("renders an iframe whose sandbox allows only popups, with a CSP in the srcdoc", () => {
    render(<MailFrame html="<p>Hallo <script>alert(1)</script></p>" allowRemoteImages={false} textSize={18} />);
    const frame = document.querySelector("iframe");
    expect(frame).not.toBeNull();
    const sandbox = frame?.getAttribute("sandbox") ?? "missing";
    expect(sandbox).toBe("allow-popups");
    expect(sandbox).not.toContain("allow-scripts");
    expect(sandbox).not.toContain("allow-same-origin");
    expect(sandbox).not.toContain("allow-popups-to-escape-sandbox");
    expect(sandbox).not.toContain("allow-top-navigation");
    const srcdoc = frame?.getAttribute("srcdoc") ?? "";
    expect(srcdoc).toContain('http-equiv="Content-Security-Policy"');
    expect(srcdoc).toContain("default-src 'none'");
    expect(srcdoc).not.toContain("https:");
  });

  it("puts the CSP before the mail content", () => {
    const doc = buildSrcdoc("<meta http-equiv=\"refresh\" content=\"0\"><p>x</p>", false, 18);
    expect(doc.indexOf("Content-Security-Policy")).toBeLessThan(doc.indexOf("<p>x</p>"));
    expect(doc.indexOf("Content-Security-Policy")).toBeLessThan(doc.indexOf("refresh"));
  });

  it("allows https images only after Afbeeldingen tonen", () => {
    expect(mailCsp(false)).toBe("default-src 'none'; img-src data: cid:; style-src 'unsafe-inline'");
    expect(mailCsp(true)).toBe("default-src 'none'; img-src data: cid: https:; style-src 'unsafe-inline'");
  });

  it("on a phone lets a tapped link lead the app window, where the shell catches it", () => {
    const html = '<a href="https://ing.nl" target="_blank" rel="noopener noreferrer">ING</a><p>target=&quot;_blank&quot;</p>';
    render(<MailFrame html={html} allowRemoteImages={false} textSize={18} isPhoneApp />);
    const frame = document.querySelector("iframe");
    const sandbox = frame?.getAttribute("sandbox") ?? "";
    expect(sandbox).toBe("allow-popups allow-top-navigation-by-user-activation");
    expect(sandbox).not.toContain("allow-scripts");
    expect(sandbox).not.toContain("allow-same-origin");
    const srcdoc = frame?.getAttribute("srcdoc") ?? "";
    expect(srcdoc).toContain('target="_top"');
    expect(srcdoc).not.toContain('target="_blank"');
    expect(srcdoc).toContain("target=&quot;_blank&quot;");
    expect(linksToTop('<a target="_blank">')).toBe('<a target="_top">');
  });

  it("shows a mail without colours of its own in the dark look, and any other on its white sheet", () => {
    // A plain letter: dark, with light letters and a light link colour.
    const { unmount } = render(<MailFrame html="<p>Hoi <b>Ria</b></p>" allowRemoteImages={false} textSize={18} look="dark" />);
    const plain = document.querySelector("iframe");
    expect(plain?.className).toBe("mail-frame dark");
    expect(plain?.getAttribute("srcdoc")).toContain("color:#eef1f4;background:#1d2126");
    expect(plain?.getAttribute("srcdoc")).toContain("color-scheme:dark");
    unmount();
    // A newsletter with its own colours keeps the sheet its sender made it for.
    const news = '<table bgcolor="#ffffff"><tr><td style="color: #123f84">Nieuwsbrief</td></tr></table>';
    render(<MailFrame html={news} allowRemoteImages={false} textSize={18} look="dark" />);
    const sheet = document.querySelector("iframe");
    expect(sheet?.className).toBe("mail-frame");
    expect(sheet?.getAttribute("srcdoc")).toContain("color:#1a1d21;background:#fff");
    expect(showsDark(news, "dark")).toBe(false);
    expect(showsDark('<font color="red">x</font>', "dark")).toBe(false);
    expect(showsDark('<p style="background-color:#eee">x</p>', "dark")).toBe(false);
    expect(showsDark("<p>Hoi</p>", "dark")).toBe(true);
    // The light look never changes a mail.
    expect(showsDark("<p>Hoi</p>", "light")).toBe(false);
    expect(buildSrcdoc("<p>x</p>", false, 18)).toContain("color:#1a1d21;background:#fff");
  });
});
