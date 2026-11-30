// Builds the agent helper vem-mcp (decision 38, docs/agent-access.md) and puts it in
// src-tauri/agent/, whose contents the installer puts next to the app (bundle.resources in
// tauri.conf.json). Without this the folder is empty and the installer has no helper. The app's "Instellingen voor Claude kopiëren" points
// Claude at it there.
//
//   node scripts/agent-helper.mjs            debug build, for tauri dev
//   node scripts/agent-helper.mjs --release  release build, for tauri build
//
// On Windows run it through scripts\vcenv.cmd, as every cargo command (CLAUDE.md, Environment);
// tauri dev and tauri build already run inside it.

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const release = process.argv.includes("--release");
const profile = release ? "release" : "debug";
const exe = process.platform === "win32" ? "vem-mcp.exe" : "vem-mcp";

execFileSync("cargo", ["build", "-p", "vem-mcp", ...(release ? ["--release"] : [])], { cwd: ROOT, stdio: "inherit", shell: process.platform === "win32" });

const target = process.env.CARGO_TARGET_DIR ?? join(ROOT, "target");
const out = join(ROOT, "src-tauri", "agent");
mkdirSync(out, { recursive: true });
// Always named vem-mcp.exe: the installer is Windows only, and the resource name is fixed.
copyFileSync(join(target, profile, exe), join(out, "vem-mcp.exe"));
console.log(`agent helper (${profile}) copied to src-tauri/agent/vem-mcp.exe`);
