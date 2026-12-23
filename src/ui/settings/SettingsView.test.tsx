import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { api } from "../../api/client";
import { resetMockBackend } from "../../api/mock";

async function openSettings(isPhone: boolean, isIphone = false) {
  const real = api.appInfo;
  vi.spyOn(api, "appInfo").mockImplementation(async () => ({ ...(await real()), isPhone, isIphone }));
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("navigation", { name: "Mappen" });
  await user.click(screen.getByRole("button", { name: "Instellingen" }));
  await screen.findByRole("heading", { name: "Instellingen" });
  return user;
}

beforeEach(() => resetMockBackend());
afterEach(() => vi.restoreAllMocks());

describe("Nieuwe mail direct melden", () => {
  it("is there on Android", async () => {
    await openSettings(true);
    expect(screen.getByRole("checkbox", { name: "Nieuwe mail direct melden" })).toBeTruthy();
  });

  it("is not there on an iPhone, which stops apps that are not in front", async () => {
    await openSettings(true, true);
    expect(screen.getByRole("checkbox", { name: "Melding bij nieuwe mail" })).toBeTruthy();
    expect(screen.queryByRole("checkbox", { name: "Nieuwe mail direct melden" })).toBeNull();
  });
});

describe("Weergave (decision 36)", () => {
  /** A device set to dark or light, with a way to change it while the app is open. */
  function fakeDevice(isDark: boolean) {
    const listeners = new Set<() => void>();
    const media = {
      matches: isDark,
      addEventListener: (_: string, run: () => void) => listeners.add(run),
      removeEventListener: (_: string, run: () => void) => listeners.delete(run),
    };
    vi.stubGlobal("matchMedia", () => media);
    return {
      set: (dark: boolean) => {
        media.matches = dark;
        listeners.forEach((run) => run());
      },
    };
  }

  afterEach(() => {
    vi.unstubAllGlobals();
    delete document.documentElement.dataset.theme;
    window.localStorage.clear();
  });

  it("starts light, turns dark and back with one press, and keeps the choice", async () => {
    fakeDevice(true);
    const save = vi.spyOn(api, "saveSettings");
    const user = await openSettings(false);
    const light = screen.getByRole("radio", { name: "Licht" }) as HTMLInputElement;
    const dark = screen.getByRole("radio", { name: "Donker" }) as HTMLInputElement;
    // Light from the start, also on a device that is set to dark: nobody's screen changes unasked.
    expect(light.checked).toBe(true);
    expect(document.documentElement.dataset.theme).toBe("light");

    await user.click(dark);
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(save).toHaveBeenLastCalledWith(expect.objectContaining({ theme: "dark" }));
    expect((await api.getSettings()).theme).toBe("dark");
    // Kept apart for the next start, so the window does not open white first.
    expect(window.localStorage.getItem("vem-look")).toBe("dark");

    await user.click(light);
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(window.localStorage.getItem("vem-look")).toBe("light");
  });

  it("follows the device when asked to, also when the device changes", async () => {
    const device = fakeDevice(true);
    const user = await openSettings(false);
    await user.click(screen.getByRole("radio", { name: "Zoals Windows is ingesteld" }));
    expect(document.documentElement.dataset.theme).toBe("dark");
    device.set(false);
    expect(document.documentElement.dataset.theme).toBe("light");
    device.set(true);
    expect(document.documentElement.dataset.theme).toBe("dark");
    // A fixed choice no longer listens to the device.
    await user.click(screen.getByRole("radio", { name: "Licht" }));
    device.set(true);
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("names the phone instead of Windows on a phone", async () => {
    await openSettings(true);
    expect(screen.getByRole("radio", { name: "Zoals de telefoon is ingesteld" })).toBeTruthy();
    expect(screen.queryByRole("radio", { name: "Zoals Windows is ingesteld" })).toBeNull();
  });
});

describe("Lettergrootte", () => {
  it("makes all text larger and smaller within its limits, and keeps the choice", async () => {
    const save = vi.spyOn(api, "saveSettings");
    const user = await openSettings(false);
    const smaller = screen.getByRole("button", { name: /Kleiner/ }) as HTMLButtonElement;
    const larger = screen.getByRole("button", { name: /Groter/ }) as HTMLButtonElement;
    expect(smaller.disabled).toBe(true);
    expect(screen.getByText("Nu: 18 (gewoon)")).toBeTruthy();
    await user.click(larger);
    expect(await screen.findByText("Nu: 20")).toBeTruthy();
    expect(save).toHaveBeenLastCalledWith(expect.objectContaining({ textSize: 20 }));
    expect(document.documentElement.style.getPropertyValue("--text-size")).toBe("20px");
    for (let i = 0; i < 10; i++) if (!larger.disabled) await user.click(larger);
    expect(await screen.findByText("Nu: 32")).toBeTruthy();
    expect(larger.disabled).toBe(true);
    expect(save).toHaveBeenLastCalledWith(expect.objectContaining({ textSize: 32 }));
    expect((await api.getSettings()).textSize).toBe(32);
    await user.click(smaller);
    expect(await screen.findByText("Nu: 30")).toBeTruthy();
  });
});

describe("Nieuwe mail direct melden (decision 24)", () => {
  it("is offered on a phone, off at first, and saved when switched on", async () => {
    const save = vi.spyOn(api, "saveSettings");
    const user = await openSettings(true);
    const box = screen.getByRole("checkbox", { name: "Nieuwe mail direct melden" });
    expect((box as HTMLInputElement).checked).toBe(false);
    expect(box.getAttribute("aria-describedby")).toBe("set-background-hint");
    expect(screen.queryByRole("checkbox", { name: "Starten met Windows" })).toBeNull();
    await user.click(box);
    expect(save).toHaveBeenLastCalledWith(expect.objectContaining({ backgroundMail: true }));
  });

  it("is not on the PC, which watches from next to the clock", async () => {
    await openSettings(false);
    expect(screen.queryByRole("checkbox", { name: "Nieuwe mail direct melden" })).toBeNull();
    expect(screen.getByRole("checkbox", { name: "Starten met Windows" })).toBeTruthy();
  });
});

describe("Reservekopie (C14)", () => {
  it("makes a backup with progress and says where it went", async () => {
    const user = await openSettings(false);
    await user.click(screen.getByRole("button", { name: "Reservekopie maken" }));
    expect(await screen.findByText(/De reservekopie wordt gemaakt/)).toBeTruthy();
    expect(await screen.findByText(/Klaar\. De reservekopie staat in de map E:\\Vorige Eeuw Mail reservekopie/, {}, { timeout: 4000 })).toBeTruthy();
  });

  it("stops when asked and says nothing was left behind", async () => {
    const user = await openSettings(false);
    await user.click(screen.getByRole("button", { name: "Reservekopie maken" }));
    await user.click(await screen.findByRole("button", { name: "Stoppen" }));
    expect(await screen.findByText(/Gestopt\. Er is niets half op de USB-stick/)).toBeTruthy();
  });

  it("asks once before putting a backup back, naming what is in it", async () => {
    const restore = vi.spyOn(api, "startRestore");
    const user = await openSettings(false);
    await user.click(screen.getByRole("button", { name: "Reservekopie terugzetten" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog.textContent).toMatch(/3210 berichten van ria\.jansen@solcon\.nl, ria\.jansen1950@gmail\.com/);
    await user.click(screen.getByRole("button", { name: "Annuleren" }));
    expect(restore).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Reservekopie terugzetten" }));
    await user.click(await screen.findByRole("button", { name: "Terugzetten" }));
    expect(restore).toHaveBeenCalledWith("E:\\Vorige Eeuw Mail reservekopie 2026-11-01");
    expect(await screen.findByText("Klaar. Het programma start zo opnieuw, met de reservekopie.", {}, { timeout: 4000 })).toBeTruthy();
  });

  it("is not offered on a phone", async () => {
    await openSettings(true);
    expect(screen.queryByRole("button", { name: "Reservekopie maken" })).toBeNull();
  });
});
