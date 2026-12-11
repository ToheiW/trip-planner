# 05: End-to-end integration tests, visual craft check, and full workspace verification

**What to build:** Add cross-surface end-to-end integration tests exercising **Locations**, **Canvas** relative distances, **Schedule** **Travel Legs**, **Itinerary** export, and `trip-planner-mcp` together, verify full workspace build/test/typecheck hygiene, and complete the high-bar final review pass across the entire diff.

**Blocked by:** 02: Trip travel settings and Canvas Card locations & relative distances, 03: Schedule board Travel Legs, per-leg overrides, daily summaries, and tray locations, 04: MCP server Locations, search_locations, and Itinerary export

**Status:** resolved

- [x] Frontend end-to-end integration tests cover creating a **Trip** with travel defaults, attaching **Locations** via search & coordinate paste, comparing relative distances across **Canvas** **Cards** while switching travel modes and units, scheduling located **Cards** + standalone entries, overriding a **Travel Leg** mode, detaching a located **Card** while preserving its **Location**, and verifying daily travel rollups across tab switches.
- [x] Rust MCP end-to-end lifecycle tests cover `search_locations`, creating located **Cards** and standalone **Schedule Entries**, overriding a **Travel Leg** mode, inspecting `get_trip` **Travel Legs**, and exporting an HTML **Itinerary** containing Apple Maps links and **Travel Legs**.
- [x] High-rigor final code review checks schema invariants, macOS Objective-C memory safety/threading, rate-limit protection, accessibility/keyboard navigation, live-refresh safety, and domain vocabulary alignment against `GLOSSARY.md` and `ADR-0007`, with all findings resolved.
- [x] Full workspace checks pass with zero errors and zero warnings: `cargo check --workspace --all-targets`, `cargo test --workspace`, `npm test`, `npm run check`, and `npm run build`.

## Verification

- Reviewed by Gemini 4 Neon (High); all 13 findings (4 blockers, 5 important, 4 polish) fixed and re-verified with PASS verdict.
- `cargo check --workspace --all-targets`: 0 errors, 0 warnings
- `cargo test --workspace`: 128 passed, 0 failed
- `npm test`: 12/12 files, 145/145 tests passed
- `npm run check`: 0 errors, 0 warnings
- `npm run build`: succeeded cleanly
