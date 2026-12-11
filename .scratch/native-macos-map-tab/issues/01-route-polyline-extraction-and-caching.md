# 01: Route Polyline Extraction & SQLite Caching

**What to build:** Extend the SQLite `route_cache` and macOS `MKDirections` bridge so Driving and Walking **Travel Legs** capture, cache, and hydrate real road/footpath polyline geometry alongside distance and duration, while keeping Transit legs and legacy v7 cached rows backward-compatible and never caching transient errors.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] SQLite migration `0008` adds a nullable `polyline` (`TEXT`) column to `route_cache`, upgrading existing v7 databases cleanly with all prior rows preserved (`polyline = NULL`).
- [ ] `MapProvider` route resolution supports requesting polyline geometry: on macOS, Driving and Walking queries extract `MKRoute.polyline` coordinates via `MKDirections` (`calculateDirectionsWithCompletionHandler:`) and return them with distance and duration, while Transit continues using `calculateETAWithCompletionHandler:` with `polyline = NULL`; non-macOS/test `StubMapProvider` supports deterministic polyline responses for tests.
- [ ] `VaultService` persists non-null polylines into `route_cache` on successful Driving/Walking lookups, returns cached polylines immediately on cache hits, upgrades legacy v7 Driving/Walking rows (`polyline = NULL`) when a polyline is requested (falling back gracefully to cached distance/duration without overwriting if offline/unavailable), and never caches transient errors.
- [ ] Tauri IPC commands, frontend `MapOperations` adapter, deterministic `stubServices`, `RouteEstimate` types, and `VaultState` expose cached and lazily resolved polylines through the existing bounded-concurrency route queue without breaking existing **Canvas** or **Schedule** distance behavior.
- [ ] Rust core tests (v7-to-v8 migration, polyline persistence, legacy-row upgrade, Transit null polyline, no-error-caching with fake `MapProvider`) and frontend Vitest tests (`VaultState` polyline hydration and queue resolution) pass cleanly.
