# 02: Isolate Canvas DOM geometry adapter and make Group helpers pure

**What to build:** Browser DOM bounding-box queries and drop-target hit-testing are separated behind a small injectable **Canvas** geometry adapter so **Group** helpers remain 100% pure and future headless **Canvas** controller tests can inject fake geometry without touching the DOM.

**Blocked by:** None (can start immediately)

Status: ready-for-agent

- [ ] A small **Canvas** geometry/hit-test adapter interface exposes surface rect measurement (with sensible fallback dimensions when unmeasured), **Group** rendered screen-width measurement, deepest containing drop-target **Group** lookup, and direct-child drop insertion-index calculation.
- [ ] A dedicated thin browser DOM adapter implements those four measurements, and the **Canvas** view routes its surface measurement, **Group** width measurement, and drag drop-targeting through the adapter.
- [ ] The **Group** helpers module contains only pure logic (color styles and descendant checks) with zero raw DOM queries, and the unused legacy **Group** child-ordering helper is removed.
- [ ] All existing **Canvas**, **Group**, and App workflow tests, type checks, and builds pass with unchanged user-facing behavior.
