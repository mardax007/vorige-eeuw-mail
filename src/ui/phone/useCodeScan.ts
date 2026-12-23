import { useEffect, useRef, useState } from "react";
import { askCamera, scanCode, stopScan } from "../../api/scanner";
import { useBackStep } from "../common/useBackStep";

interface CodeScan {
  isScanning: boolean;
  /** The user said no to the camera; CameraDenied says how to change that. */
  isDenied: boolean;
  /** Reads one code. Null when stopped, refused or failed (the failure went to `onError`). */
  scan: () => Promise<string | null>;
  stop: () => Promise<void>;
}

/**
 * The phone's camera for the PC's code. It shows behind the page, so while `isScanning` the page
 * shows only ScanOverlay.
 */
export function useCodeScan(onError: (e: unknown) => void): CodeScan {
  const [state, setState] = useState<"idle" | "scanning" | "denied">("idle");
  const isScanning = state === "scanning";
  const hasLeft = useRef(false);

  useEffect(() => {
    hasLeft.current = false;
    return () => {
      hasLeft.current = true;
    };
  }, []);

  useEffect(() => {
    if (!isScanning) return;
    document.documentElement.classList.add("scanning");
    return () => {
      document.documentElement.classList.remove("scanning");
      // Leaving the page while scanning switches the camera off; a failure here has no screen left.
      void stopScan().catch(() => undefined);
    };
  }, [isScanning]);

  const scan = async () => {
    try {
      const isAllowed = await askCamera();
      // Left while Android or iOS asked: nobody is there to stop the camera again.
      if (hasLeft.current) return null;
      if (!isAllowed) {
        setState("denied");
        return null;
      }
      setState("scanning");
      const text = await scanCode();
      setState("idle");
      return text;
    } catch (e: unknown) {
      setState("idle");
      onError(e);
      return null;
    }
  };

  const stop = async () => {
    try {
      await stopScan();
    } catch (e: unknown) {
      onError(e);
    }
    setState("idle");
  };
  useBackStep(isScanning, () => void stop(), 2);

  return { isScanning, isDenied: state === "denied", scan, stop };
}
