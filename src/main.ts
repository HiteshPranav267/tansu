import { mount } from "svelte";
import "./styles/base.css";
import App from "./App.svelte";

const app = mount(App, { target: document.getElementById("app")! });

export default app;

// Dev builds only: expose the store so automated UI checks can drive the real
// app instance over the WebView2 debugging port. Stripped from release builds.
if (import.meta.env.DEV) {
  import("./lib/stores/app.svelte").then(({ app }) => ((window as unknown as { __tansu: unknown }).__tansu = app));
}
