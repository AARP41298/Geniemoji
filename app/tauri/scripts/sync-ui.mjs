// Copies the Electron app's UI into ui/ so both apps share one frontend.
// index.js runs as-is except for branding: ui/shim/electron-shim.js provides
// window.require("electron"). The copies are renamed from Geniemoji to Crabemoji.
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const from = join(root, "..", "windowsNlinux");
const to = join(root, "ui");

// Replace each [from, to] pair, failing loudly if the source text moved
function rebrand(text, file, pairs) {
  for (const [find, replacement] of pairs) {
    if (!text.includes(find)) throw new Error(`${file}: "${find}" not found; update sync-ui.mjs`);
    text = text.split(find).join(replacement);
  }
  return text;
}

mkdirSync(join(to, "public"), { recursive: true });
mkdirSync(join(to, "src"), { recursive: true });
cpSync(join(from, "src", "style.css"), join(to, "src", "style.css"));
cpSync(join(from, "src", "openmoji"), join(to, "src", "openmoji"), { recursive: true });
cpSync(join(root, "src-tauri", "icons", "crab-tray.svg"), join(to, "public", "crab.svg"));

const indexJs = readFileSync(join(from, "src", "index.js"), "utf8");
writeFileSync(
  join(to, "src", "index.js"),
  rebrand(indexJs, "index.js", [
    ["to summon Geniemoji", "to summon Crabemoji"],
    ["para abrir Geniemoji", "para abrir Crabemoji"],
    // The banner would track Geniemoji's feed; ui/shim/electron-shim.js checks crab<version> releases instead
    [
      'fetch("https://virejdasani.github.io/RemoteJSON/Geniemoji/index.html")',
      "window.crabemojiUpdateFeed()",
    ],
    // Version bottom right, opposite the credit (start screen and "no match"); see electron-shim.js
    [
      '<div id="credit">\n        ${strings.credit}\n      </div>',
      '<div id="credit">\n        ${strings.credit}\n      </div>\n      <div class="app-version">${window.crabemojiVersionText || ""}</div>',
    ],
    // The shim supplies the link sentence already translated (English/Spanish)
    [
      'Download update <!-- (${data.latestVersion}) --> <a href="${data.updateURL}" target="_blank">here</a>',
      "${data.updateLink}",
    ],
  ])
);

const html = readFileSync(join(from, "public", "index.html"), "utf8");
const shimTag = '<script src="../shim/electron-shim.js"></script>\n  ';
const marker = '<script src="../src/index.js"></script>';
if (!html.includes(marker)) throw new Error("index.html no longer loads ../src/index.js");
writeFileSync(
  join(to, "public", "index.html"),
  rebrand(html.replace(marker, shimTag + marker), "index.html", [
    ["<title>Geniemoji 🧞‍♂️</title>", "<title>Crabemoji 🦀</title>"],
    ["to summon Geniemoji", "to summon Crabemoji"],
  ])
);

// Text-shortcut editor (tray > Shortcuts): shortcut.js runs as-is on ui/shim/shortcut-shim.js
const shortcutJs = readFileSync(join(from, "src", "shortcut.js"), "utf8");
writeFileSync(
  join(to, "src", "shortcut.js"),
  rebrand(shortcutJs, "shortcut.js", [
    ["Type this in Geniemoji search", "Type this in Crabemoji search"],
    ["búsqueda de Geniemoji", "búsqueda de Crabemoji"],
  ])
);
const shortcutHtml = readFileSync(join(from, "public", "shortcut.html"), "utf8");
const shortcutMarker = '<script src="../src/shortcut.js"></script>';
if (!shortcutHtml.includes(shortcutMarker)) throw new Error("shortcut.html no longer loads ../src/shortcut.js");
writeFileSync(
  join(to, "public", "shortcut.html"),
  rebrand(
    shortcutHtml.replace(
      shortcutMarker,
      '<script src="../shim/shortcut-shim.js"></script>\n  ' + shortcutMarker
    ),
    "shortcut.html",
    [
      ["<title>Geniemoji Shortcut</title>", "<title>Crabemoji Shortcut</title>"],
      ["Type this in Geniemoji search", "Type this in Crabemoji search"],
    ]
  )
);

// About page: same credits, but "Built with" lists this app's stack instead of Electron's
const TAURI_BUILT_WITH = [
  ["https://tauri.app/", "Tauri", "MIT / Apache-2.0"],
  ["https://github.com/microsoft/windows-rs", "windows-rs", "MIT / Apache-2.0"],
  ["https://serde.rs/", "Serde", "MIT / Apache-2.0"],
  ["https://github.com/unicode-rs/unicode-normalization", "unicode-normalization", "MIT / Apache-2.0"],
  ["https://getbootstrap.com/docs/3.3/", "Bootstrap 3", "MIT"],
]
  .map(([href, name, license]) => `      <li><a href="${href}">${name}</a><span class="note">${license}</span></li>`)
  .join("\n");
const about = readFileSync(join(from, "public", "about.html"), "utf8");
const builtWith = /(<h2 data-i18n="builtWith">[^<]*<\/h2>\s*<ul>)[\s\S]*?(\s*<\/ul>)/;
const firstScript = "<script>";
if (!builtWith.test(about) || !about.includes(firstScript)) {
  throw new Error("about.html layout changed; update sync-ui.mjs");
}
writeFileSync(
  join(to, "public", "about.html"),
  rebrand(
    about
      .replace(builtWith, `$1\n${TAURI_BUILT_WITH}$2`)
      .replace(firstScript, `<script src="../shim/about-shim.js"></script>\n  ${firstScript}`),
    "about.html",
    [
      ["<title>About Geniemoji</title>", "<title>About Crabemoji</title>"],
      // The OpenMoji crab the tray uses, instead of the system font's 🦀
      [
        '<div class="logo">🧞‍♂️</div>',
        '<div class="logo"><img src="crab.svg" alt="🦀" width="44" height="44"></div>',
      ],
      ["<h1>Geniemoji</h1>", "<h1>Crabemoji</h1>"],
      ['title: "Acerca de Geniemoji"', 'title: "Acerca de Crabemoji"'],
    ]
  )
);
console.log("UI synced from app/windowsNlinux");
