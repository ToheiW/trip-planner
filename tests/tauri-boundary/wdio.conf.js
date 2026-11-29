import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";

const vaultRoot = mkdtempSync(resolve(tmpdir(), "trip-planner-tauri-boundary-"));
process.env.TRIP_PLANNER_BOUNDARY_VAULT_ROOT = vaultRoot;

export const config = {
  runner: "local",
  specs: ["./vault.spec.js"],
  maxInstances: 1,
  capabilities: [
    {
      browserName: "tauri",
      "wdio:tauriServiceOptions": { windowLabel: "main" },
    },
  ],
  services: [
    [
      "tauri",
      {
        appBinaryPath: resolve("src-tauri/target/release/trip-planner"),
        driverProvider: "embedded",
        embeddedPort: 4445,
      },
    ],
  ],
  framework: "mocha",
  reporters: ["spec"],
  logLevel: "warn",
  connectionRetryTimeout: 30_000,
  connectionRetryCount: 0,
  mochaOpts: {
    ui: "bdd",
    timeout: 30_000,
  },
  vaultRoot,
  onComplete() {
    rmSync(vaultRoot, { recursive: true, force: true });
  },
};
