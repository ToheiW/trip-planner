import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { createTauriServices } from "./lib/platform/tauriAdapter";

function mountApp() {
  const services = createTauriServices();
  const app = mount(App, {
    target: document.getElementById("app")!,
    props: {
      adapter: services,
    },
  });

  if (import.meta.env.VITE_TAURI_BOUNDARY_TESTS === "true") {
    void import("./lib/platform/tauriBoundaryHarness").then(
      ({ installTauriBoundaryHarness }) => {
        installTauriBoundaryHarness(services.vault);
      },
    );
  }

  return app;
}

const app = mountApp();

export default app;
