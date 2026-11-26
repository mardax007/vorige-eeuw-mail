// The look of the screens: light, dark, or as the device is set (decision 36).
// base.css holds the colours of both; this file only says which one is on.

import type { Theme } from "../api/types";

export type Look = "light" | "dark";

/** Where the last look is kept, so the window opens in it before the settings are read. */
const KEPT_KEY = "vem-look";
const DEVICE_DARK = "(prefers-color-scheme: dark)";

function deviceIsDark(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia(DEVICE_DARK).matches;
}

/** The look a setting comes down to on this device, now. */
export function lookOf(theme: Theme): Look {
  if (theme === "system") return deviceIsDark() ? "dark" : "light";
  return theme;
}

/** The look that is on screen now. */
export function currentLook(): Look {
  return document.documentElement.dataset.theme === "dark" ? "dark" : "light";
}

function show(look: Look): void {
  document.documentElement.dataset.theme = look;
  try {
    window.localStorage.setItem(KEPT_KEY, look);
  } catch {
    // No storage (a private window): the look still shows, it only is not kept for the next start.
  }
}

/** At the very start, before the settings are read: the look the window had last time. */
export function showKeptLook(): void {
  try {
    document.documentElement.dataset.theme = window.localStorage.getItem(KEPT_KEY) === "dark" ? "dark" : "light";
  } catch {
    document.documentElement.dataset.theme = "light";
  }
}

/**
 * Shows the look of a setting and keeps following the device when the setting says so.
 * `onLook` hears every change. Returns a function that stops following.
 */
export function followTheme(theme: Theme, onLook: (look: Look) => void): () => void {
  const apply = () => {
    const look = lookOf(theme);
    show(look);
    onLook(look);
  };
  apply();
  if (theme !== "system" || typeof window.matchMedia !== "function") return () => undefined;
  const device = window.matchMedia(DEVICE_DARK);
  device.addEventListener("change", apply);
  return () => device.removeEventListener("change", apply);
}

/**
 * Whether a mail brings colours of its own. Such a mail is shown on its white sheet in the dark
 * look too, as its sender made it; a mail without any gets the dark look.
 */
export function hasOwnColors(html: string): boolean {
  return /\b(bgcolor|background|color)\s*[:=]/i.test(html);
}
