import { useCallback, useEffect, useRef, useState } from "react";
import { api, onEvent } from "../../api/client";
import { toVemError } from "../../api/errors";
import type { LastCopy } from "../../api/types";
import { readableDate } from "../format";
import { t } from "../../i18n";
import { useApp } from "../state/AppContext";
import { AppCode } from "./AppCode";
import { qrImageSrc } from "./qrImage";
import { CameraDenied, ScanOverlay } from "./ScanScreens";
import { useCodeScan } from "./useCodeScan";

/** While a code is on screen, how often to look whether the phone has been linked. */
export const PAIR_CHECK_MS = 3000;

/** "Telefoon koppelen": the PC shows a code, the phone scans it. */
export function PhoneView() {
  const { appInfo } = useApp();
  return appInfo?.isPhone ? <PhoneScan /> : <PcCode />;
}

/**
 * On the PC, once a phone is linked: mail kept only on this PC goes to the phone by itself
 * (decision 26), and when it last did.
 */
function PcCopyLine() {
  // undefined while asking, null when the phone never had the mail yet.
  const [last, setLast] = useState<LastCopy | null | undefined>(undefined);
  useEffect(() => {
    let alive = true;
    const look = () =>
      api
        .phoneLastCopy()
        .then((found) => {
          if (alive) setLast(found);
        })
        // Only a remark: without it the page still works.
        .catch(() => undefined);
    void look();
    const listening = onEvent("lan:sent", () => void look());
    return () => {
      alive = false;
      void listening.then((stop) => stop());
    };
  }, []);
  const when = last ? readableDate(new Date(last.at * 1000).toISOString()) : "";
  return (
    <>
      <p>{t("phone.pcCopy")}</p>
      {when && <p className="calm-line">{t("phone.lastCopy", { date: when })}</p>}
      {last === null && <p className="calm-line">{t("phone.noCopyYet")}</p>}
    </>
  );
}

/** On the PC: a code to scan, and "Koppeling verbreken" once a phone is linked. */
function PcCode() {
  const { showError } = useApp();
  const [qrSvg, setQrSvg] = useState<string | null>(null);
  const [isPaired, setIsPaired] = useState(false);
  const [isUnpaired, setIsUnpaired] = useState(false);
  // The app's own code is open until a phone is linked; one code on screen at a time, so nobody
  // scans the wrong one. Null until it is known whether a phone is linked.
  const [isAppCodeOpen, setIsAppCodeOpen] = useState<boolean | null>(null);
  // Goes up on every question and on every change: an older answer can no longer flip the screen.
  const request = useRef(0);
  // A failing look every few seconds is said once, not every time.
  const isPollErrorShown = useRef(false);

  const checkPaired = useCallback(
    async (isPoll = false) => {
      const token = ++request.current;
      try {
        const paired = await api.phonePaired();
        if (token !== request.current) return;
        isPollErrorShown.current = false;
        setIsPaired(paired);
        setIsAppCodeOpen((open) => open ?? !paired);
      } catch (e: unknown) {
        if (token !== request.current) return;
        if (isPoll && isPollErrorShown.current) return;
        if (isPoll) isPollErrorShown.current = true;
        showError(e);
      }
    },
    [showError],
  );

  useEffect(() => {
    void checkPaired();
  }, [checkPaired]);

  // The phone links on its own after scanning; look now and then while the code is shown.
  useEffect(() => {
    if (!qrSvg || isPaired) return;
    const timer = setInterval(() => void checkPaired(true), PAIR_CHECK_MS);
    return () => clearInterval(timer);
  }, [qrSvg, isPaired, checkPaired]);

  const makeCode = async () => {
    request.current += 1;
    isPollErrorShown.current = false;
    try {
      setIsUnpaired(false);
      setQrSvg((await api.pairPhone()).qrSvg);
      setIsAppCodeOpen(false);
    } catch (e: unknown) {
      showError(e);
      return;
    }
    await checkPaired();
  };

  const showAppCode = () => {
    setQrSvg(null);
    setIsAppCodeOpen(true);
  };

  const unpair = async () => {
    request.current += 1;
    try {
      await api.unpairPhone();
      setQrSvg(null);
      setIsUnpaired(true);
    } catch (e: unknown) {
      showError(e);
    }
    await checkPaired();
  };

  return (
    <section className="page phone">
      <h2>{t("phone.title")}</h2>
      <AppCode isOpen={isAppCodeOpen === true} onOpen={showAppCode} />
      {/* Once the phone has scanned it, the code has done its work: say so instead. */}
      {isPaired && (
        <p className="calm-line" role="status">
          {t("phone.pcLinked")}
        </p>
      )}
      <p>{t("phone.text")}</p>
      {isPaired && <PcCopyLine />}
      {qrSvg && !isPaired && <img className="qr" src={qrImageSrc(qrSvg)} alt={t("phone.qrAlt")} />}
      <div className="button-row">
        <button type="button" className="primary" onClick={makeCode}>{t("phone.make")}</button>
        {isPaired && <button type="button" onClick={unpair}>{t("phone.unpair")}</button>}
      </div>
      {isUnpaired && <p role="status">{t("phone.unpaired")}</p>}
    </section>
  );
}

type LinkPhase = "idle" | "linking" | "linked";

/** The mailbox of the code is not on this phone yet. */
const NOT_HERE = "VEM-PAIR-FIND-01";

/** On the phone: "Code scannen" reads the PC's code with the camera. */
function PhoneScan() {
  const { showError, go } = useApp();
  const [phase, setPhase] = useState<LinkPhase>("idle");
  const [isPaired, setIsPaired] = useState(false);
  const [isUnpaired, setIsUnpaired] = useState(false);
  const camera = useCodeScan(showError);

  useEffect(() => {
    let alive = true;
    api
      .phonePaired()
      .then((paired) => {
        if (alive) setIsPaired(paired);
      })
      .catch(showError);
    return () => {
      alive = false;
    };
  }, [showError]);

  const scan = async () => {
    setIsUnpaired(false);
    const text = await camera.scan();
    if (text === null) return setPhase("idle");
    setPhase("linking");
    try {
      await api.pairWithCode(text);
      setIsPaired(true);
      setPhase("linked");
    } catch (e: unknown) {
      setPhase("idle");
      // Add that mailbox first; the phone is linked right after.
      if (toVemError(e).code === NOT_HERE) go({ kind: "setup", from: "phone", pairText: text });
      else showError(e);
    }
  };

  const unpair = async () => {
    try {
      await api.unpairPhone();
      setIsPaired(false);
      setIsUnpaired(true);
      setPhase("idle");
    } catch (e: unknown) {
      showError(e);
    }
  };

  if (camera.isScanning) return <ScanOverlay onStop={() => void camera.stop()} />;

  return (
    <section className="page phone">
      <h2>{t("phone.title")}</h2>
      {isPaired && phase !== "linked" && <p>{t("phone.isLinked")}</p>}
      <p>{t("phone.scanText")}</p>
      {camera.isDenied && <CameraDenied />}
      {phase === "linking" && <p role="status">{t("phone.linking")}</p>}
      {phase === "linked" && <p role="status">{t("phone.linked")}</p>}
      <div className="button-row">
        <button type="button" className="primary" disabled={phase === "linking"} onClick={() => void scan()}>
          {t("phone.scan")}
        </button>
        {isPaired && (
          <button type="button" onClick={() => void unpair()}>
            {t("phone.unpair")}
          </button>
        )}
      </div>
      {isUnpaired && <p role="status">{t("phone.unpairedPhone")}</p>}
    </section>
  );
}
