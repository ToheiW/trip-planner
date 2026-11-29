import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { createTauriAdapter } from "./lib/platform/tauriAdapter";

const app = mount(App, {
  target: document.getElementById("app")!,
  props: {
    adapter: createTauriAdapter(),
  },
});

export default app;
