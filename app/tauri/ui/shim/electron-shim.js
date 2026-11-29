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
})();
