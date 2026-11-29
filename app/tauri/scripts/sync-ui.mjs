// Copies the Electron app's UI into ui/ so both apps share one frontend.
// index.js runs unchanged: ui/shim/electron-shim.js provides window.require("electron").
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const from = join(root, "..", "windowsNlinux");
const to = join(root, "ui");

mkdirSync(join(to, "public"), { recursive: true });
mkdirSync(join(to, "src"), { recursive: true });
for (const file of ["index.js", "style.css"]) {
  cpSync(join(from, "src", file), join(to, "src", file));
}
cpSync(join(from, "src", "openmoji"), join(to, "src", "openmoji"), { recursive: true });

const html = readFileSync(join(from, "public", "index.html"), "utf8");
const shimTag = '<script src="../shim/electron-shim.js"></script>\n  ';
const marker = '<script src="../src/index.js"></script>';
if (!html.includes(marker)) throw new Error("index.html no longer loads ../src/index.js");
writeFileSync(join(to, "public", "index.html"), html.replace(marker, shimTag + marker));
console.log("UI synced from app/windowsNlinux");
