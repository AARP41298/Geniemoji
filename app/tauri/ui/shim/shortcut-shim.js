// Shortcut editor window: lets src/shortcut.js run unchanged inside Tauri.
// It only uses ipcRenderer.invoke/send, which become Tauri commands.
(function () {
  const { invoke } = window.__TAURI__.core;

  const ipcRenderer = {
    invoke: (channel, arg) => invoke(channel, { arg: arg === undefined ? null : arg }),
    send: (channel, arg) => {
      invoke(channel, { arg: arg === undefined ? null : arg }).catch((err) =>
        console.error(`${channel} failed:`, err)
      );
    },
  };

  window.require = (name) => {
    if (name === "electron") return { ipcRenderer };
    throw new Error(`Module not available in Tauri: ${name}`);
  };
})();
