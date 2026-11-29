import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { createTauriAdapter } from "./lib/platform/tauriAdapter";

function mountApp() {
  const adapter = createTauriAdapter();
  const app = mount(App, {
    target: document.getElementById("app")!,
    props: {
      adapter,
    },
  });

  if (import.meta.env.VITE_TAURI_BOUNDARY_TESTS === "true") {
    void import("./lib/platform/tauriBoundaryHarness").then(
      ({ installTauriBoundaryHarness }) => {
        installTauriBoundaryHarness(adapter);
      },
    );
  }

  return app;
}

const app = mountApp();

export default app;
