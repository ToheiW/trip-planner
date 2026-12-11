# 05: Live Vault Sync, Edge-Case Hardening & End-to-End Verification

**What to build:** Harden external `vault-changed` live sync, narrow-window and resize synchronization, keyboard accessibility, and cross-tab end-to-end integration tests covering the complete **Map** tab lifecycle across Rust, Vitest, Svelte typechecking, and macOS desktop build verification.

**Blocked by:** 03: Map Location Inspector, Inline Scheduling & Two-Way Navigation, 04: Single-Day Numbered Stops & Travel Leg Routes on the Map

**Status:** ready-for-agent

- [ ] External `vault-changed` refreshes while on the **Map** tab update markers, stop numbers, and routes seamlessly without resetting manual pan/zoom, preserving an open Inspector for updated items and cleanly returning to List mode if the inspected item was deleted or had its **Location** cleared.
- [ ] Narrow-window (`960px` min width), sidebar collapse/expand, panel collapse/expand, and rapid tab/modal transitions keep `MKMapView` rect sync and visibility accurate with zero stale overlays or leaked listeners.
- [ ] Keyboard navigation (Arrow Up/Down + Enter in the left panel list, `⌘1`/`⌘2`/`⌘3`/`⌘.`, `Escape` to exit Inspector, visible focus rings) and `prefers-reduced-motion` behavior meet the design brief across all **Map** controls.
- [ ] Comprehensive end-to-end integration test exercises the full user journey (`Canvas` → `Show on Map` → inspect unscheduled **Card** → inline `Add to Day…` → switch to `Day N` with numbered stops & cached/dashed **Travel Leg** routes → focus a **Travel Leg** → `Jump to Schedule` → `Jump to Canvas` → open/close modal verifying native map hide/restore → external `vault-changed` sync).
- [ ] Full verification suite (`cargo test --workspace`, `npm run check`, `npm test`, and macOS release/debug Tauri build check) passes cleanly with zero regressions.
