// Added to the page before the app's own code (see src/lib/bridge.ts).
(() => {
  const ask = (...what) => webkit.messageHandlers.tansu.postMessage(what);
  window.__host = {
    platform: "ios",
    call: (cmd, args) => ask("call", cmd, args),
    theme: (name) => void ask("theme", name, ""),
    open: (file) => void ask("open", file, ""),
    copy: (text) => ask("copy", text, ""),
  };
})();
