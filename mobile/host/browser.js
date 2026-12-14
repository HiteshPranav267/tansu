// The phone app in a desktop browser, for testing (src-tauri/examples/phone.rs).
window.__host = {
  platform: "browser",
  call: (cmd, args) =>
    fetch("/call/" + cmd, { method: "POST", body: args, headers: { "x-tansu": "1" } }).then((r) => r.text()),
};
