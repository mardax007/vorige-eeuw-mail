import { describe, expect, it } from "vitest";
import { UNKNOWN_ERROR_CODE } from "../api/errors";
import { ERROR_CODES, errorText, interpolate, t } from "./index";
import { nl } from "./nl";
import { nlErrors } from "./nlErrors";

/** The codes the Rust core emits (coordinator's list, docs/errors.md scheme). */
const CORE_CODES = [
  "VEM-LOOKUP-FIND-01",
  "VEM-IMAP-FIND-01", "VEM-IMAP-CONNECT-01", "VEM-IMAP-CONNECT-02", "VEM-IMAP-TLS-01", "VEM-IMAP-TLS-02",
  "VEM-IMAP-LOGIN-01", "VEM-IMAP-LOGIN-02", "VEM-IMAP-CMD-01", "VEM-IMAP-CMD-02",
  "VEM-SMTP-FIND-01", "VEM-SMTP-CONNECT-01", "VEM-SMTP-TLS-01", "VEM-SMTP-TLS-02", "VEM-SMTP-LOGIN-01",
  "VEM-SMTP-CMD-01", "VEM-SMTP-CMD-02", "VEM-SMTP-CMD-03",
  "VEM-AUTH-LOGIN-01", "VEM-AUTH-LOGIN-02",
  "VEM-IMPORT-READ-01", "VEM-IMPORT-READ-02", "VEM-IMPORT-READ-03", "VEM-IMPORT-READ-04", "VEM-IMPORT-READ-05", "VEM-IMPORT-SPACE-01", "VEM-IMPORT-SPACE-02",
  "VEM-STORE-WRITE-01", "VEM-STORE-READ-01", "VEM-STORE-SECRET-01",
  "VEM-UPDATE-CMD-01", "VEM-UPDATE-GET-01", "VEM-PAIR-READ-01", "VEM-PAIR-FIND-01", "VEM-LAN-COPY-01", "VEM-LAN-SPACE-01", "VEM-REPORT-CMD-01",
  "VEM-BACKUP-WRITE-01", "VEM-BACKUP-READ-01",
  "VEM-AGENT-OFF-01", "VEM-AGENT-DENY-01", "VEM-AGENT-FIND-01", "VEM-AGENT-SET-01",
  "VEM-LIST-UNSUB-01", "VEM-LIST-UNSUB-02", "VEM-APP-CMD-01",
];

describe("error catalogue", () => {
  it("has exactly the codes the core emits", () => {
    expect([...ERROR_CODES].sort()).toEqual([...CORE_CODES].sort());
  });

  it("gives every code a sentence and a next step", () => {
    for (const code of ERROR_CODES) {
      const text = nlErrors[code];
      expect(text.sentence.trim(), code).not.toBe("");
      expect(text.next.trim(), code).not.toBe("");
      expect(text.sentence.endsWith("."), code).toBe(true);
    }
  });

  it("follows the VEM-<AREA>-<STAGE>-<NN> scheme", () => {
    for (const code of ERROR_CODES) expect(code).toMatch(/^VEM-[A-Z]+-[A-Z]+-\d{2}$/);
  });

  it("falls back to the general text for an unknown code", () => {
    expect(errorText("VEM-NEW-THING-99")).toEqual(nlErrors[UNKNOWN_ERROR_CODE as keyof typeof nlErrors]);
  });

  it("uses no technical words in sentences", () => {
    for (const code of ERROR_CODES) {
      const { sentence, next } = nlErrors[code];
      expect(`${sentence} ${next}`, code).not.toMatch(/\b(IMAP|SMTP|SSL|TLS|OAuth|port|cache|sync)\b/i);
    }
  });
});

describe("screen texts", () => {
  it("has no empty strings", () => {
    for (const [key, value] of Object.entries(nl)) expect(value.trim(), key).not.toBe("");
  });

  it("uses Outlook's Dutch words", () => {
    expect(t("folder.inbox")).toBe("Postvak IN");
    expect(t("folder.sent")).toBe("Verzonden items");
    expect(t("folder.trash")).toBe("Verwijderde items");
    expect(t("folder.drafts")).toBe("Concepten");
    expect(t("folder.junk")).toBe("Ongewenste e-mail");
    expect(t("folder.outbox")).toBe("Postvak UIT");
    expect(t("nav.newMail")).toBe("Nieuwe e-mail");
    expect(t("error.copyForMartijn")).toBe("Kopiëren voor Martijn");
  });

  it("explains Snelle hulp the right way round: Martijn gives the code, others are scammers", () => {
    const text = t("help.remoteText");
    expect(text).toContain("Hij belt u dan eerst zelf en geeft u een code om in te typen.");
    expect(text).toContain("hang op en typ niets in. Dat is oplichting.");
    expect(text).not.toMatch(/geef hem dan niet/);
  });

  it("uses every placeholder of a screen text only where it is filled", () => {
    expect(t("undo.movedOne", { folder: "Vakantie" })).toBe("Het bericht is verplaatst naar Vakantie.");
    expect(t("folder.waitingCount", { count: 2 })).toBe("2 wachten op versturen");
  });
});

describe("t and interpolate", () => {
  it("fills placeholders", () => {
    expect(t("compose.sending", { seconds: 7 })).toBe("Wordt verstuurd over 7 seconden.");
    expect(interpolate("{a} en {b}", { a: "Jan", b: 2 })).toBe("Jan en 2");
  });

  it("fills the same placeholder twice", () => {
    expect(interpolate("{x}-{x}", { x: "a" })).toBe("a-a");
  });

  it("leaves a placeholder without value as it is", () => {
    expect(interpolate("Hallo {name}", {})).toBe("Hallo {name}");
    expect(interpolate("Hallo {name}")).toBe("Hallo {name}");
  });

  it("does not read inherited properties", () => {
    expect(interpolate("{toString}", {})).toBe("{toString}");
  });
});
