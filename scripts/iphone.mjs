// Builds the iPhone app on this Windows PC and puts it on the iPhone on the cable (docs/iphone.md).
//
//   node scripts/iphone.mjs [version]             build: target/iphone/vorige-eeuw-mail.ipa
//   node scripts/iphone.mjs [version] --install   build, then sign it and put it on the iPhone
//   node scripts/iphone.mjs --install-only        the last build again, for the weekly renewal

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const DISTRO = process.env.VEM_WSL_DISTRO ?? "Ubuntu-22.04";
/** Build-time settings the app may carry; passed on by name, never printed (docs/release.md). */
const SETTINGS = ["VEM_SUPPORT_ADDRESS", "VEM_GOOGLE_CLIENT_ID", "VEM_GOOGLE_CLIENT_SECRET", "VEM_MICROSOFT_CLIENT_ID", "VEM_LOG_REQUESTS_URL"];

function inWsl(script, ...args) {
  const drive = ROOT[0].toLowerCase();
  const path = `/mnt/${drive}${ROOT.slice(2).replaceAll("\\", "/")}/scripts/${script}`;
  const passed = SETTINGS.filter((name) => process.env[name]);
  const WSLENV = [process.env.WSLENV, ...passed].filter(Boolean).join(":");
  execFileSync("wsl.exe", ["-d", DISTRO, "--", "bash", path, ...args], { stdio: "inherit", env: { ...process.env, WSLENV } });
}

const args = process.argv.slice(2);
const version = args.find((a) => /^\d+\.\d+\.\d+$/.test(a)) ?? JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8")).version;

try {
  if (!args.includes("--install-only")) {
    execFileSync("npm run build", { cwd: ROOT, stdio: "inherit", shell: true });
    inWsl("iphone.sh", version);
  }
  if (args.some((a) => a.startsWith("--install"))) inWsl("iphone-install.sh");
} catch (e) {
  // The step itself already said what went wrong.
  process.exit(e.status || 1);
}
