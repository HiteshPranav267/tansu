// Added to the page before the app's own code (see src/lib/bridge.ts).
(() => {
  const waiting = new Map();
  let last = 0;
  // MainActivity calls this with the answer to call number `id`.
  window.__reply = (id, text) => {
    waiting.get(id)?.(text);
    waiting.delete(id);
  };
  window.__host = {
    platform: "android",
    call: (cmd, args) =>
      new Promise((done) => {
        waiting.set(++last, done);
        TansuNative.call(last, cmd, args);
      }),
    theme: (name) => TansuNative.theme(name),
    open: (file) => TansuNative.open(file),
    copy: async (text) => TansuNative.copy(text),
  };
})();
