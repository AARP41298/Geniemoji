// About window: credit links open in the default browser, Escape closes the window.
// (Electron did this in main.js with setWindowOpenHandler / will-navigate.)
(function () {
  const { invoke } = window.__TAURI__.core;

  document.addEventListener("click", (event) => {
    const link = event.target.closest && event.target.closest("a[href]");
    if (!link) return;
    event.preventDefault();
    if (/^https?:/.test(link.href)) invoke("openUrl", { url: link.href });
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") invoke("closeAbout");
  });
})();
