// Lets the Electron renderer code (src/index.js) run unchanged inside Tauri.
// ipcRenderer.invoke/send become Tauri commands; ipcRenderer.on becomes a Tauri event.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const ipcRenderer = {
    invoke: (channel, arg) => invoke(channel, { arg: arg === undefined ? null : arg }),
    send: (channel, arg) => {
      invoke(channel, { arg: arg === undefined ? null : arg }).catch((err) =>
        console.error(`${channel} failed:`, err)
      );
    },
    on: (channel, callback) => {
      listen(channel, (event) => callback(null, event.payload));
    },
  };

  window.require = (name) => {
    if (name === "electron") return { ipcRenderer };
    throw new Error(`Module not available in Tauri: ${name}`);
  };

  // App version, shown bottom right opposite the credit (index.js renders .app-version)
  const versionStyle = document.createElement("style");
  versionStyle.textContent =
    ".app-version{position:absolute;right:4px;bottom:4px;font-size:10px;color:#727272}";
  document.head.appendChild(versionStyle);
  window.__TAURI__.app.getVersion().then((version) => {
    window.crabemojiVersionText = `v${version}`;
    document.querySelectorAll(".app-version").forEach((el) => {
      el.textContent = window.crabemojiVersionText;
    });
  });

  // Electron handled these in main.js (before-input-event / setWindowOpenHandler)
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") invoke("hideWindow");
  });
  document.addEventListener("click", (event) => {
    const link = event.target.closest && event.target.closest("a[href]");
    if (!link || !/^https?:/.test(link.href)) return;
    event.preventDefault();
    invoke("openUrl", { url: link.href });
  });

  // Update feed: index.js fetches Geniemoji's RemoteJSON feed; sync-ui.mjs swaps that
  // fetch for this one, which answers in the same shape from GitHub releases tagged
  // crab<version> (crab1.0.0, crab1.1.0, ...). Normal releases and pre-releases both count.
  const RELEASES_URL = "https://api.github.com/repos/AARP41298/Geniemoji/releases?per_page=100";
  const CRAB_TAG = /^crab(\d+)\.(\d+)\.(\d+)$/;

  function parseVersion(text) {
    const parts = /^(\d+)\.(\d+)\.(\d+)/.exec(text);
    return parts ? parts.slice(1).map(Number) : null;
  }

  function isNewer(a, b) {
    for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] > b[i];
    return false;
  }

  const UPDATE_STRINGS = {
    en: {
      text: (version) => `Crabemoji ${version} is available.`,
      link: (url) => `Download update <a href="${url}" target="_blank">here</a>`,
    },
    es: {
      text: (version) => `Crabemoji ${version} está disponible.`,
      link: (url) => `Descarga la actualización <a href="${url}" target="_blank">aquí</a>`,
    },
  };
  let shownUpdate = null;

  function updateStrings(language) {
    return UPDATE_STRINGS[language] || UPDATE_STRINGS.en;
  }

  // index.js draws the banner once; redraw it in the new language when the tray menu changes it
  listen("language-changed", (event) => {
    const banner = document.getElementById("update");
    if (!shownUpdate || !banner) return;
    const strings = updateStrings(event.payload);
    banner.innerHTML = `
      <div id="update">
        ${strings.text(shownUpdate.version)}
        ${strings.link(shownUpdate.url)}
      </div>
    `;
  });

  window.crabemojiUpdateFeed = async function () {
    const [current, language, response] = await Promise.all([
      window.__TAURI__.app.getVersion(),
      invoke("getLanguage", { arg: null }).catch(() => "en"),
      fetch(RELEASES_URL, { headers: { Accept: "application/vnd.github+json" } }),
    ]);
    if (!response.ok) throw new Error(`GitHub releases: HTTP ${response.status}`);
    const installed = parseVersion(current);
    let latest = null;
    for (const release of await response.json()) {
      const match = !release.draft && CRAB_TAG.exec(release.tag_name);
      if (!match) continue;
      const version = match.slice(1).map(Number);
      if (!latest || isNewer(version, latest.version)) latest = { version, release };
    }
    const data = { updateAvailable: "no" };
    if (latest && installed && isNewer(latest.version, installed)) {
      const versionText = latest.version.join(".");
      const strings = updateStrings(language);
      shownUpdate = { version: versionText, url: latest.release.html_url };
      Object.assign(data, {
        updateAvailable: "yes",
        latestVersion: versionText,
        updateText: strings.text(versionText),
        updateLink: strings.link(shownUpdate.url),
        updateURL: shownUpdate.url,
      });
    }
    return { json: () => data };
  };
})();
