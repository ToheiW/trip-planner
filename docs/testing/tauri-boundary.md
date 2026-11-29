# Tauri Vault boundary tests

These tests drive the packaged frontend in a real Tauri WebView. The boundary-only frontend harness calls the production Tauri Vault adapter; requests then cross Tauri IPC to the registered Rust commands and a temporary SQLite Vault. This is intentionally different from Vitest IPC mocks and Rust command tests.

## Run

Install the repository dependencies, build the boundary-enabled desktop binary, and run the WebDriver suite:

```sh
npm ci
npm run test:tauri-boundary:build
npm run test:tauri-boundary
```

The build uses a release profile because Tauri debug binaries load `build.devUrl`; it also enables the `boundary-tests` and `tauri/custom-protocol` features so the embedded frontend and WebDriver server are present. Neither the WebDriver server nor the temporary-Vault override is compiled into a normal application build.

The runner creates a new directory under the operating system's temporary directory, passes it as `TRIP_PLANNER_BOUNDARY_VAULT_ROOT`, and removes it after the run. Do not set that variable for normal application launches; it is read only by `boundary-tests` builds.

## Desktop requirements

- Node.js 18.20 or newer, npm, Rust 1.90 or newer, and the normal [Tauri desktop prerequisites](https://v2.tauri.app/start/prerequisites/) for the host platform.
- macOS uses the embedded WKWebView driver and needs no external WebDriver binary.
- Windows requires the normal WebView2 runtime.
- Linux requires the normal WebKitGTK development/runtime packages. A graphical session is required; use `xvfb-run npm run test:tauri-boundary` on a headless runner.

The first boundary build is a full optimized Rust build and can take several minutes. The suite itself covers a serialized Trip mutation, the registered Trip snapshot read, and both an expected Vault rejection and an unregistered-command IPC rejection.

`tauri-plugin-wdio-webdriver` 1.5 currently uses the GTK 0.18 Tauri dependency line, so the Rust application dependencies are pinned to the latest compatible stable set (`tauri` 2.12.3 and `tauri-build` 2.7.6). Recheck that pin when upgrading either Tauri or the WebDriver plugin.
