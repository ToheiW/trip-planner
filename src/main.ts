import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { createTauriServices } from "./lib/platform/tauriAdapter";

const app = mount(App, {
  target: document.getElementById("app")!,
  props: {
    adapter: createTauriServices(),
  },
});

export default app;
